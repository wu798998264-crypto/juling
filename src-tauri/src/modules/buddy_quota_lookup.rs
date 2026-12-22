//! Coalesce active lookups only. Each provider owns a separate map and only
//! weak references survive completion or cancellation.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use tokio::sync::OnceCell;

type Pending<T> = OnceCell<Result<T, String>>;
pub(super) struct Lookups<T>(Mutex<HashMap<String, Weak<Pending<T>>>>);

impl<T: Clone> Lookups<T> {
    pub(super) fn new() -> Self {
        Self(Mutex::new(HashMap::new()))
    }

    pub(super) async fn query<F, Fut>(&self, id: &str, start: F) -> Result<T, String>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<T, String>>,
    {
        let entry = {
            let mut lookups = self.0.lock().unwrap_or_else(|e| e.into_inner());
            lookups.retain(|_, cell| cell.strong_count() > 0);
            match lookups.get(id).and_then(Weak::upgrade) {
                Some(active) => active,
                None => {
                    let active = Arc::new(OnceCell::new());
                    lookups.insert(id.to_owned(), Arc::downgrade(&active));
                    active
                }
            }
        };
        entry.get_or_init(start).await.clone()
    }
}

// Stored expiries can be Unix seconds or milliseconds. With no expiry data,
// ask for the balance first and only renew after an explicit HTTP 401.
pub(super) fn near_expiry(expiry: Option<i64>, now_ms: i64) -> bool {
    due_within(expiry, now_ms, 60_000)
}

pub(super) fn due_within(expiry: Option<i64>, now_ms: i64, lead_ms: i64) -> bool {
    expiry.filter(|v| *v > 0).is_some_and(|v| {
        let expiry_ms = if v < 100_000_000_000 {
            v.saturating_mul(1000)
        } else {
            v
        };
        expiry_ms <= now_ms.saturating_add(lead_ms)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn one_lookup_per_account_without_caching_a_finished_result() {
        let calls = AtomicUsize::new(0);
        let service = Lookups::new();
        let start = || async {
            let number = calls.fetch_add(1, Ordering::Relaxed);
            tokio::task::yield_now().await;
            Ok(number)
        };
        let (a, same, b) = tokio::join!(
            service.query("a", start),
            service.query("a", start),
            service.query("b", start)
        );
        assert_eq!(a, same);
        assert_ne!(a, b);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert_eq!(service.query("a", start).await, Ok(2));
        assert_eq!(
            service.query("a", || async { Err("offline".into()) }).await,
            Err("offline".into())
        );
        assert_eq!(service.query("a", start).await, Ok(3));
    }

    #[test]
    fn usable_sessions_do_not_rotate_when_checking_credits() {
        let now = 1_800_000_000_000;
        assert!(!near_expiry(None, now));
        assert!(!near_expiry(Some(now + 61_000), now));
        assert!(!near_expiry(Some(now / 1000 + 61), now));
        assert!(near_expiry(Some(now / 1000 + 59), now));
        assert!(near_expiry(Some(now - 10), now));
        let lead = 15 * 60_000;
        for scale in [1, 1000] {
            let later = Some((now + 600_000) / scale);
            assert!(due_within(later, now, lead));
            assert!(!near_expiry(later, now));
            assert!(!due_within(Some((now + 3_600_000) / scale), now, lead));
        }
        assert!(!due_within(None, now, lead));
    }
}

pub(super) const REAUTH_REQUIRED: &str = "WORKBUDDY_REAUTH_REQUIRED";

pub(super) fn quota_unauthorized(quota_error: &str) -> bool {
    quota_error
        .strip_prefix("BUDDY_RESOURCE_HTTP: ")
        .and_then(|error| error.rsplit_once(' '))
        .is_some_and(|(_, status)| status == "401")
        || quota_error.starts_with("请求 enterprise user usage 失败 (http=401):")
        || (quota_error.starts_with("解析 enterprise user usage 响应失败:")
            && quota_error.ends_with(" (http=401)"))
}

pub(super) fn classify_quota_refresh_error<'a>(
    token_refresh_error: Option<&str>,
    quota_error: &'a str,
) -> &'a str {
    let refresh_revoked = token_refresh_error.is_some_and(|error| {
        error.contains("invalid_grant") && error.contains("refresh token revoked")
    });
    if quota_unauthorized(quota_error) && refresh_revoked {
        REAUTH_REQUIRED
    } else {
        quota_error
    }
}

#[cfg(test)]
mod quota_refresh_tests {
    use super::{classify_quota_refresh_error, REAUTH_REQUIRED};

    const REVOKED: &str = "刷新 token 失败 (code=12153): 12153:refresh token failed:idsvc token: invalid_grant: refresh token revoked (http 401)";
    const QUOTA_UNAUTHORIZED: &str = "BUDDY_RESOURCE_HTTP: get-user-resource-summary 401";

    #[test]
    fn reports_reauthorization_when_refresh_is_revoked_and_quota_rejects_the_access_token() {
        for quota_error in [
            QUOTA_UNAUTHORIZED,
            "请求 enterprise user usage 失败 (http=401):Unauthorized",
            "解析 enterprise user usage 响应失败:empty body (http=401)",
        ] {
            assert_eq!(
                classify_quota_refresh_error(Some(REVOKED), quota_error),
                REAUTH_REQUIRED
            );
        }
    }

    #[test]
    fn unrelated_errors_remain_quota_failures() {
        for (refresh_error, quota_error) in [
            (None, QUOTA_UNAUTHORIZED),
            (Some("gateway timeout"), QUOTA_UNAUTHORIZED),
            (Some(REVOKED), "BUDDY_RESOURCE_TIMEOUT"),
        ] {
            assert_eq!(
                classify_quota_refresh_error(refresh_error, quota_error),
                quota_error
            );
        }
    }
}
