//! One bounded recovery for an interrupted, metadata-only large text turn.
//! The original route/permit stays owned by Prepared. Never ask the scheduler
//! to pick another account, rebuild history or repeat a tool on this path.
use super::{
    bootstrap,
    contract::{ExecutionPolicy, ServiceError, TransportFailureKind, WireApi},
    deadline::{self, Deadline},
    events::{retry_after_headers, SseFrame},
    lifecycle::{stopping_error, RequestTracker},
    mapping::{self, Prepared},
    server::AppState,
    upstream::ByteStream,
};
use serde_json::Value;
use std::sync::Arc;
use tokio::time::Instant;

const MAX_CAPTURE: usize = 32 * 1024 * 1024;

pub(super) struct Candidate {
    request: reqwest::Request,
    captured: Instant,
    created: bool,
}

fn only_text(body: &Value) -> bool {
    let Some(fields) = body.as_object() else {
        return false;
    };
    if body["stream"] != true
        || !fields.iter().all(|(key, v)| match key.as_str() {
            "model" | "instructions" | "service_tier" | "prompt_cache_key" => v.is_string(),
            "stream" | "input" => true,
            "store" | "background" => v == false,
            "tools" | "include" => v.as_array().is_some_and(Vec::is_empty),
            "tool_choice" => v == "none",
            "reasoning" | "text" => {
                v.is_object()
                    && bootstrap::pre_execution(&serde_json::json!({"response":{(key): v}}))
            }
            _ => false,
        })
    {
        return false;
    }
    if body["input"].is_string() {
        return true;
    }
    body["input"].as_array().is_some_and(|input| {
        !input.is_empty()
            && input.iter().all(|item| {
                item.as_object().is_some_and(|obj| {
                    obj.keys()
                        .all(|k| matches!(k.as_str(), "role" | "type" | "content"))
                }) && item.get("type").is_none_or(|ty| ty == "message")
                    && matches!(item["role"].as_str(), Some("user" | "system" | "developer"))
                    && (item["content"].is_string()
                        || item["content"].as_array().is_some_and(|parts| {
                            !parts.is_empty()
                                && parts.iter().all(|p| {
                                    p["type"] == "input_text"
                                        && p["text"].is_string()
                                        && p.as_object().is_some_and(|o| o.len() == 2)
                                })
                        }))
            })
    })
}

pub(super) fn clean_created(event: &Value) -> bool {
    let response = &event["response"];
    event["type"] == "response.created"
        && event.as_object().is_some_and(|o| {
            o.keys()
                .all(|k| matches!(k.as_str(), "type" | "response" | "sequence_number"))
        })
        && response["id"]
            .as_str()
            .is_some_and(|id| !id.trim().is_empty())
        && matches!(response["status"].as_str(), Some("in_progress" | "queued"))
        && response.as_object().is_some_and(|o| {
            o.iter().all(|(k, v)| match k.as_str() {
                "id" | "status" | "object" | "model" | "service_tier" => {
                    v.is_string() || v.is_null()
                }
                "created_at" => v.is_number(),
                "output" | "tools" => v.as_array().is_some_and(Vec::is_empty),
                "background" | "store" => v == false,
                _ => v.is_null(),
            })
        })
        && bootstrap::pre_execution(event)
}

impl Candidate {
    pub(super) fn capture(
        prepared: &Prepared,
        effective: &Value,
        request: &reqwest::Request,
    ) -> Option<Box<Self>> {
        if prepared.compact
            || prepared.raw_chat.is_some()
            || prepared.route.chatgpt_plan
            || prepared.route.wire_api != WireApi::Responses
            || prepared.grok_context.is_some()
            || prepared.plan_tools_context.is_some()
            || prepared.multi_agent_context.is_active()
            || prepared.image_route_request.is_some()
            || prepared.request.image_generation_requested
            || prepared.request.image_input
            || prepared.request.auxiliary.is_some()
            || prepared.rebuild_applied
            || prepared.continuation_recovered
            || !super::output_error::is_codex_client(&prepared.source_headers)
            || request.body()?.as_bytes()?.len() > MAX_CAPTURE
            || !only_text(&prepared.source_body)
            || !only_text(effective)
        {
            return None;
        }
        Some(Box::new(Self {
            request: request.try_clone()?,
            captured: Instant::now(),
            created: false,
        }))
    }

    pub(super) fn observe(&mut self, frame: &SseFrame) -> bool {
        if self.created
            || frame.identity_event.is_some()
            || !frame.value.as_ref().is_some_and(clean_created)
        {
            return false;
        }
        self.created = true;
        true
    }

    pub(super) fn ready(&self) -> bool {
        self.created
    }

    pub(super) async fn reopen(
        mut self: Box<Self>,
        state: &Arc<AppState>,
        prepared: &mut Prepared,
        tracker: &mut RequestTracker,
        policy: &ExecutionPolicy,
        total: Deadline,
    ) -> Result<ByteStream, ServiceError> {
        let mut failure = ServiceError::new(
            502,
            "incomplete_upstream_stream",
            "Upstream closed after response.created",
        );
        failure.transport_failure = Some(TransportFailureKind::Network);
        tracker.attempt_error(&failure);
        let recovery = tracker.network_recovery.clone();
        recovery.observe(&failure, policy);
        recovery.check()?;
        let mut stop = state.stop.clone();
        let result = tokio::select! {
            biased;
            _ = stop.wait() => return Err(stopping_error()),
            _ = recovery.wait() => return Err(recovery.error()),
            result = deadline::timeout_at(total, async {
                tracker.check_quota_before_send()?;
                let upload = tracker.large_upload.as_mut().ok_or(failure)?;
                let (slot, _) = upload.reserve_send(&state.large_uploads, state.stop.clone(), total).await?;
                recovery.check()?;
                tracker.check_quota_before_send()?;
                if let Some(timeout) = self.request.timeout().copied() {
                    let left = timeout.saturating_sub(self.captured.elapsed());
                    if left.is_zero() { return Err(super::retry::total_timeout()); }
                    *self.request.timeout_mut() = Some(left);
                }
                prepared.execution = prepared.execution.renew_open();
                let open = total.cap(prepared.execution.prepare_deadline());
                if Instant::now() >= open { return Err(super::retry::total_timeout()); }
                tracker.begin_attempt("http");
                tracker.upstream_headers(self.request.headers());
                tracker.upstream_request_bytes(self.request.body().and_then(reqwest::Body::as_bytes).map_or(0, <[u8]>::len));
                tracker.quota_request_started();
                let sent = deadline::timeout_at(open, prepared.route.client.execute(self.request)).await;
                slot.finish(matches!(&sent,Ok(Ok(r)) if r.status().is_success()), !matches!(&sent,Ok(Ok(_))));
                let response = sent.map_err(|_| if Instant::now() >= total { super::retry::total_timeout() } else {
                    super::connection_error::timeout(&prepared.route)
                })?.map_err(|err| super::connection_error::request(&prepared.route, &err))?;
                recovery.recovered();
                tracker.upstream_http_version(response.version());
                tracker.upstream_response_headers(response.headers());
                tracker.quota_headers(response.headers());
                tracker.set_retry_after(retry_after_headers(response.headers()));
                mapping::observe_headers(state, prepared, response.headers()).await?;
                if !response.status().is_success() {
                    return Err(ServiceError::new(response.status().as_u16(), "upstream_stream_reopen_failed",
                        "Upstream rejected a large request after the initial handshake").with_retry_after(retry_after_headers(response.headers())));
                }
                let upstream = super::upstream::raw_stream(state, response, policy.idle_timeout).await?;
                if !upstream.is_sse { return Err(ServiceError::new(502,"incomplete_upstream_stream","Expected a Responses event stream")); }
                Ok(upstream.bytes)
            }) => result.map_err(|_| super::retry::total_timeout())?,
        };
        result.map_err(|error| error.with_upstream_not_sent(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn large_upload_reopen_rejects_tools_history_background_and_opaque_state() {
        let plain = json!({"model":"test","input":[{"type":"message","role":"user","content":[{"type":"input_text","text":"test"}]}],"stream":true});
        assert!(only_text(&plain));
        for patch in [
            json!({"tools":[{"type":"web_search"}]}),
            json!({"previous_response_id":"old"}),
            json!({"input":[{"type":"custom_tool_call_output","call_id":"a","output":"ok"}]}),
            json!({"input":[{"role":"user","content":[{"type":"input_image","file_id":"x"}]}]}),
            json!({"input":[{"role":"assistant","content":"result"}]}),
            json!({"background":true}),
            json!({"conversation":"x"}),
            json!({"store":true}),
            json!({"stream":false}),
            json!({"unknown":{}}),
        ] {
            let mut body = plain.clone();
            body.as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            assert!(!only_text(&body), "{patch}");
        }
    }

    #[test]
    fn large_upload_reopen_requires_unambiguous_control_frame() {
        let initial = json!({"type":"response.created","response":{"id":"r","status":"in_progress","output":[]}});
        assert!(clean_created(&initial));
        for patch in [
            json!({"output":[{"type":"function_call"}]}),
            json!({"usage":{"input_tokens":1}}),
            json!({"status":"completed"}),
            json!({"error":{"code":"failed"}}),
            json!({"refusal":"no"}),
            json!({"reasoning":{"text":"x"}}),
            json!({"tool_calls":[]}),
            json!({"metadata":{"tool":"x"}}),
            json!({"id":""}),
        ] {
            let mut event = initial.clone();
            event["response"]
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            assert!(!clean_created(&event), "{patch}");
        }
    }
}
