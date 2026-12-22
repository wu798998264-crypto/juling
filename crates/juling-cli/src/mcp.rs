use juling_core::modules::automation_protocol::{Operation, Outcome};
use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{tool, tool_handler, tool_router, ServerHandler, ServiceExt};
use serde::Deserialize;
use serde_json::json;

use crate::automation;

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct PelicanStartInput {
    /// Saved Codex account IDs to test.
    account_ids: Vec<String>,
    /// Prompt sent to every tested account.
    prompt: String,
    /// Model ID for the test, for example gpt-6.3-astra.
    model: String,
    /// Reasoning effort accepted by the model.
    effort: String,
    /// Number of accounts tested at the same time (1-10). Defaults to 3.
    concurrency: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct PelicanBatchInput {
    /// Batch ID returned by start_pelican_test.
    batch_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct PelicanHistoryInput {
    /// Number of newer batches to skip. Defaults to 0.
    offset: Option<usize>,
    /// Maximum number of batches to return (1-50). Defaults to 20.
    limit: Option<usize>,
}

struct JulingMcp {
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl JulingMcp {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Start a Codex account test (Pelican test) with one prompt across saved Codex accounts. The desktop app runs the test in the background and consumes each account's quota; the new batch is returned immediately. Inspect it with get_pelican_test or list_pelican_tests.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = true,
            idempotent_hint = false
        )
    )]
    async fn start_pelican_test(
        &self,
        Parameters(input): Parameters<PelicanStartInput>,
    ) -> CallToolResult {
        tool_result(
            automation::call(Operation::CodexPelicanStart {
                account_ids: input.account_ids,
                prompt: input.prompt,
                model: input.model,
                effort: input.effort,
                concurrency: input.concurrency.unwrap_or(3),
            })
            .await,
        )
    }

    #[tool(
        description = "Show the active Codex account test, including a completed batch until it is dismissed. Returns null when there is no active batch.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_active_pelican_test(&self) -> CallToolResult {
        tool_result(automation::call(Operation::CodexPelicanActive).await)
    }

    #[tool(
        description = "Show one Codex account test batch by ID, including per-account timing, status and token usage.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_pelican_test(
        &self,
        Parameters(input): Parameters<PelicanBatchInput>,
    ) -> CallToolResult {
        tool_result(
            automation::call(Operation::CodexPelicanGet {
                batch_id: input.batch_id,
            })
            .await,
        )
    }

    #[tool(
        description = "List saved Codex account test batches, newest first. Use offset and limit to page through the history.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn list_pelican_tests(
        &self,
        Parameters(input): Parameters<PelicanHistoryInput>,
    ) -> CallToolResult {
        tool_result(
            automation::call(Operation::CodexPelicanHistory {
                offset: input.offset.unwrap_or(0),
                limit: input.limit.unwrap_or(20),
            })
            .await,
        )
    }

    #[tool(
        description = "Stop a running Codex account test. Saved results are kept; a completed batch is returned unchanged.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true
        )
    )]
    async fn cancel_pelican_test(
        &self,
        Parameters(input): Parameters<PelicanBatchInput>,
    ) -> CallToolResult {
        tool_result(
            automation::call(Operation::CodexPelicanCancel {
                batch_id: input.batch_id,
            })
            .await,
        )
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for JulingMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("juling", env!("CARGO_PKG_VERSION")))
    }
}
fn tool_result(result: anyhow::Result<Outcome>) -> CallToolResult {
    match result {
        Ok(Outcome::Ok { data }) => CallToolResult::structured(data),
        Ok(Outcome::Error { code, message }) => {
            CallToolResult::structured_error(json!({"code":code,"message":message}))
        }
        // Never expose the local server status path or the connection token on stdout.
        Err(_) => CallToolResult::structured_error(
            json!({"code":"desktop_unavailable","message": "Could not reach an authorized Juling desktop session. Check the desktop app and its version."}),
        ),
    }
}

pub(crate) async fn serve() -> anyhow::Result<()> {
    JulingMcp::new()
        .serve(rmcp::transport::stdio_pipes())
        .await?
        .waiting()
        .await?;
    Ok(())
}
