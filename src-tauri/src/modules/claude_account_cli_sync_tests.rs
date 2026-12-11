use super::*;

fn credentials(access: &str, refresh: &str, expires_at: Option<i64>) -> Value {
    let mut value = json!({"claudeAiOauth": {"accessToken": access, "refreshToken": refresh}});
    if let Some(expiry) = expires_at {
        value["claudeAiOauth"]["expiresAt"] = json!(expiry);
    }
    value
}

#[test]
fn oauth_result_merges_user_edits_and_rejects_reauthorization_or_deleted_accounts() {
    let _lock = crate::modules::test_support::env_lock().lock().unwrap();
    let dir = std::env::temp_dir().join(format!("claude-oauth-cas-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    let previous = std::env::var_os("JULING_TOOLS_TEST_DATA_DIR");
    std::env::set_var("JULING_TOOLS_TEST_DATA_DIR", &dir);
    let config =
        json!({"oauthAccount": {"accountUuid": "cas-account", "emailAddress": "cas@example.com"}});
    let original = derive_account_from_snapshots(
        credentials("original", "refresh-1", Some(1000)),
        config,
        None,
    )
    .unwrap();
    let original = save_account_and_index(original).unwrap();
    update_account_tags(&original.id, vec!["keep-new-tag".to_string()]).unwrap();
    update_account_note(&original.id, Some("keep-new-note")).unwrap();
    let rotated = credentials("rotated", "refresh-2", Some(2000));
    let saved = update_oauth_account_if_current(
        &original.id,
        &original.claude_credentials_raw,
        |current| {
            current.claude_credentials_raw = Some(rotated.clone());
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(saved.tags, Some(vec!["keep-new-tag".to_string()]));
    assert_eq!(saved.account_note.as_deref(), Some("keep-new-note"));
    assert_eq!(saved.claude_credentials_raw, Some(rotated.clone()));

    // An older refresh or stale CLI snapshot completes after rotation.
    let result =
        update_oauth_account_if_current(&original.id, &original.claude_credentials_raw, |_| {
            panic!("stale OAuth result must not be applied")
        })
        .unwrap();
    assert_eq!(result.claude_credentials_raw, Some(rotated.clone()));

    // Usage requested with the old login cannot overwrite a new login/status.
    let mut reauthorized = saved.clone();
    reauthorized.claude_credentials_raw = Some(credentials("reauth", "refresh-3", Some(3000)));
    reauthorized.status = Some("new-login".to_string());
    let reauthorized = save_account_and_index(reauthorized).unwrap();
    let mut old_usage = saved;
    old_usage.claude_usage_raw = Some(json!({"stale": true}));
    let result = save_oauth_quota_result(&old_usage).unwrap();
    assert_eq!(
        result.claude_credentials_raw,
        reauthorized.claude_credentials_raw
    );
    assert_eq!(result.status.as_deref(), Some("new-login"));
    assert!(result.claude_usage_raw.is_none());

    remove_account(&original.id).unwrap();
    assert!(save_oauth_quota_result(&old_usage).is_err());
    assert!(!account_file_path(&original.id).unwrap().exists());
    assert!(!load_index()
        .unwrap()
        .accounts
        .iter()
        .any(|account| account.id == original.id));
    if let Some(value) = previous {
        std::env::set_var("JULING_TOOLS_TEST_DATA_DIR", value);
    } else {
        std::env::remove_var("JULING_TOOLS_TEST_DATA_DIR");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn quota_refresh_guard_deduplicates_and_releases_on_cancellation() {
    let id = format!("refresh-guard-{}", uuid::Uuid::new_v4());
    let first = ClaudeQuotaRefreshGuard::acquire(&id).unwrap();
    assert!(ClaudeQuotaRefreshGuard::acquire(&id).is_none());
    assert!(ClaudeQuotaRefreshGuard::acquire("another-account").is_some());
    drop(first);
    assert!(ClaudeQuotaRefreshGuard::acquire(&id).is_some());
}
