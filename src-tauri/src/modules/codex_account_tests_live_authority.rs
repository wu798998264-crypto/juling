#[test]
fn manual_import_codex_refresh_requires_independent_grant() {
    let _lock = crate::modules::test_support::env_lock().lock().unwrap_or_else(|e| e.into_inner());
    let env = TestEnvGuard::new("codex-independent-grant");
    let tokens = make_codex_tokens("demo@example.com", "acc", "org", "current", "desktop");
    let account = upsert_account(tokens.clone()).unwrap();
    let profile = env.codex_home();
    write_oauth_auth_file(&profile, &tokens, "acc");
    let before = fs::read(profile.join("auth.json")).unwrap();
    assert!(!super::owns_refresh_grant(&account));
    let rt = tokio::runtime::Runtime::new().unwrap();
    let error = rt.block_on(super::force_refresh_managed_account(&account.id, "test")).unwrap_err();
    assert_eq!(error, super::INDEPENDENT_CODEX_LOGIN_REQUIRED);
    let mut expired = account.clone();
    expired.tokens.access_token = make_jwt(serde_json::json!({"exp": 1}));
    save_account(&expired).unwrap();
    let keepalive = rt.block_on(super::keepalive_managed_account(&account.id, "test")).unwrap();
    assert!(matches!(keepalive, super::CodexKeepaliveOutcome::DeferredToDefaultProfile));
    let quota = rt.block_on(super::prepare_account_for_quota_query(&account.id)).unwrap_err();
    assert_eq!(quota, super::INDEPENDENT_CODEX_LOGIN_REQUIRED);
    let new = make_codex_tokens("demo@example.com", "acc", "org", "independent", "fresh");
    let authorized = super::upsert_independent_oauth_account(new).unwrap();
    assert!(super::owns_refresh_grant(&load_account(&authorized.id).unwrap()));
    assert!(serde_json::to_value(&authorized).unwrap().get("juling_refresh_grant").is_none());
    let rotated = make_codex_tokens("demo@example.com", "acc", "org", "rotated", "next");
    let (saved, changed) = super::persist_refreshed_account(&authorized, rotated).unwrap();
    assert!(changed && super::owns_refresh_grant(&saved));
    assert!(super::write_auth_file_to_dir(&profile, &saved).is_err());
    let imported = upsert_account(tokens).unwrap();
    assert!(!super::owns_refresh_grant(&imported));
    assert_eq!(fs::read(profile.join("auth.json")).unwrap(), before);
}

#[test]
fn account_switch_does_not_adopt_or_replace_a_rotated_desktop_session() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let env = TestEnvGuard::new("codex-switch-preserves-official-rotation");
    let outgoing = seed_oauth_account(make_codex_tokens(
        "demo@example.com", "acc-current", "org-current", "stored", "rt-stored",
    ));
    let incoming = upsert_account(make_codex_tokens(
        "second@example.com", "acc-second", "org-second", "second", "rt-second",
    )).unwrap();
    let mut rotated = make_codex_tokens(
        "demo@example.com", "acc-current", "org-current", "official", "rt-official",
    );
    rotated.access_token = make_jwt(serde_json::json!({
        "exp": 4_102_448_400i64,
        "https://api.openai.com/auth": {
            "chatgpt_account_id": "acc-current", "organization_id": "org-current"
        }
    }));
    let profile = env.codex_home();
    let mut auth = build_oauth_auth_file(&rotated, "acc-current");
    auth.last_refresh = Some(serde_json::json!(chrono::Utc::now().timestamp()));
    fs::write(profile.join("auth.json"), serde_json::to_vec(&auth).unwrap()).unwrap();
    assert!(!super::managed_account_tokens_need_refresh(&outgoing));

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let before = fs::read(profile.join("auth.json")).unwrap();
    let current = load_account_index().current_account_id;
    for target in [&incoming, &outgoing] {
        let error = runtime.block_on(super::switch_account_managed(&target.id)).unwrap_err();
        assert!(error.contains("Codex 官方客户端登录"));
        assert_eq!(fs::read(profile.join("auth.json")).unwrap(), before);
        assert_eq!(load_account_index().current_account_id, current);
        let saved = load_account(&target.id).unwrap();
        assert_eq!(saved.tokens.access_token, target.tokens.access_token);
        assert_eq!(saved.tokens.refresh_token, target.tokens.refresh_token);
        assert_eq!(saved.token_generation, target.token_generation);
    }
    assert!(super::read_official_oauth_tokens(&profile).is_none());
}

#[test]
fn electron_process_entries_do_not_authorize_desktop_credential_import() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let env = TestEnvGuard::new("codex-live-authority-electron-profile");
    let mut account = seed_oauth_account(make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "stored",
        "rt-stored",
    ));
    let generation = account.token_generation;
    let electron_dir = env.home_dir.join("AppData/Roaming/Codex/web/Codex");
    fs::create_dir_all(&electron_dir).unwrap();
    let entries = [(123, Some(electron_dir.to_string_lossy().into_owned()))];

    let official_tokens = |email, expires| {
        let mut tokens = make_codex_tokens(
            email,
            "acc-current",
            "org-current",
            "official",
            "rt-official",
        );
        tokens.access_token = make_jwt(serde_json::json!({
            "exp": expires,
            "https://api.openai.com/auth": { "chatgpt_account_id": "acc-current" }
        }));
        tokens
    };
    for (email, expires) in [
        ("other@example.com", 4_102_448_400i64),
        ("demo@example.com", 4_102_441_200),
    ] {
        write_oauth_auth_file(
            &env.codex_home(),
            &official_tokens(email, expires),
            "acc-current",
        );
        assert!(
            !super::sync_account_from_live_authority_sources_with_entries(&mut account, &entries)
                .unwrap()
        );
        let unchanged = load_account(&account.id).unwrap();
        assert_eq!(unchanged.token_generation, generation);
        assert_eq!(unchanged.tokens.refresh_token, account.tokens.refresh_token);
    }

    let fresh = official_tokens("demo@example.com", 4_102_448_400);
    write_oauth_auth_file(&env.codex_home(), &fresh, "acc-current");
    let auth_path = env.codex_home().join("auth.json");
    let auth_before = fs::read(&auth_path).unwrap();
    assert!(
        !super::sync_account_from_live_authority_sources_with_entries(&mut account, &[]).unwrap()
    );
    let original = account.tokens.clone();
    assert!(
        !super::sync_account_from_live_authority_sources_with_entries(&mut account, &entries)
            .unwrap()
    );
    let persisted = load_account(&account.id).unwrap();
    for item in [&account, &persisted] {
        assert_eq!(item.tokens.access_token, original.access_token);
        assert_eq!(item.tokens.refresh_token, original.refresh_token);
        assert_eq!(item.token_generation, generation);
    }
    assert_eq!(fs::read(auth_path).unwrap(), auth_before);
}

#[test]
fn authority_snapshot_requires_newer_refresh_marker() {
    let mut account = CodexAccount::new(
        "codex_test".to_string(),
        "demo@example.com".to_string(),
        make_codex_tokens(
            "demo@example.com",
            "acc-current",
            "org-current",
            "old",
            "rt-old",
        ),
    );
    account.account_id = Some("acc-current".to_string());
    account.organization_id = Some("org-current".to_string());
    account.token_updated_at = Some(2000);

    let snapshot = LocalCodexOAuthSnapshot {
        tokens: make_codex_tokens(
            "demo@example.com",
            "acc-current",
            "org-current",
            "new",
            "rt-new",
        ),
        email: "demo@example.com".to_string(),
        user_id: Some("user-current".to_string()),
        subscription_active_until: None,
        account_id: Some("acc-current".to_string()),
        organization_id: Some("org-current".to_string()),
        last_refresh_at: Some(1000),
    };
    assert!(!should_accept_authority_snapshot(&account, &snapshot));

    let newer_snapshot = LocalCodexOAuthSnapshot {
        last_refresh_at: Some(3000),
        ..snapshot
    };
    assert!(should_accept_authority_snapshot(&account, &newer_snapshot));
}

#[test]
fn authority_snapshot_with_newer_marker_but_older_access_token_is_rejected() {
    let mut account = CodexAccount::new(
        "codex_test_monotonic".to_string(),
        "demo@example.com".to_string(),
        make_codex_tokens(
            "demo@example.com",
            "acc-current",
            "org-current",
            "current",
            "rt-current",
        ),
    );
    account.account_id = Some("acc-current".to_string());
    account.organization_id = Some("org-current".to_string());
    account.tokens.access_token = make_jwt(serde_json::json!({
        "exp": 20_000i64,
        "https://api.openai.com/auth": { "chatgpt_account_id": "acc-current" }
    }));
    account.token_updated_at = Some(2_000);

    let mut snapshot_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "older",
        "rt-older",
    );
    snapshot_tokens.access_token = make_jwt(serde_json::json!({
        "exp": 10_000i64,
        "https://api.openai.com/auth": { "chatgpt_account_id": "acc-current" }
    }));
    let snapshot = LocalCodexOAuthSnapshot {
        tokens: snapshot_tokens,
        email: "demo@example.com".to_string(),
        user_id: Some("user-current".to_string()),
        subscription_active_until: None,
        account_id: Some("acc-current".to_string()),
        organization_id: Some("org-current".to_string()),
        last_refresh_at: Some(3_000),
    };

    assert!(!should_accept_authority_snapshot(&account, &snapshot));
}

#[test]
fn runtime_snapshot_freshness_prefers_latest_official_refresh() {
    let mut older_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "older-runtime",
        "rt-older-runtime",
    );
    older_tokens.access_token = make_jwt(serde_json::json!({
        "exp": 10_000i64,
        "https://api.openai.com/auth": { "chatgpt_account_id": "acc-current" }
    }));
    let older = LocalCodexOAuthSnapshot {
        tokens: older_tokens,
        email: "demo@example.com".to_string(),
        user_id: Some("user-current".to_string()),
        subscription_active_until: None,
        account_id: Some("acc-current".to_string()),
        organization_id: Some("org-current".to_string()),
        last_refresh_at: Some(2_000),
    };
    let mut newer_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "newer-runtime",
        "rt-newer-runtime",
    );
    newer_tokens.access_token = make_jwt(serde_json::json!({
        "exp": 20_000i64,
        "https://api.openai.com/auth": { "chatgpt_account_id": "acc-current" }
    }));
    let newer = LocalCodexOAuthSnapshot {
        tokens: newer_tokens,
        // 即使运行态文件的 last_refresh 标记较旧，也优先采用有效期更晚的 access_token。
        last_refresh_at: Some(1_000),
        ..older.clone()
    };

    assert!(
        super::local_oauth_snapshot_freshness_key(&newer)
            > super::local_oauth_snapshot_freshness_key(&older)
    );
}

#[test]
fn runtime_authority_sync_chooses_the_newest_owned_and_marked_profile() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let env = TestEnvGuard::new("codex-runtime-authority-selection-test");
    let mut stored_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "stored",
        "rt-stored",
    );
    stored_tokens.access_token = make_jwt(serde_json::json!({
        "exp": 5_000i64,
        "https://api.openai.com/auth": { "chatgpt_account_id": "acc-current" }
    }));
    let account = seed_oauth_account(stored_tokens);

    let mut older_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "older-runtime",
        "rt-older-runtime",
    );
    older_tokens.access_token = make_jwt(serde_json::json!({
        "exp": 10_000i64,
        "https://api.openai.com/auth": { "chatgpt_account_id": "acc-current" }
    }));
    let older_dir = crate::modules::codex_temp_login::isolated_test_profile();
    write_managed_projection_to_dir(&older_dir, &account).unwrap();
    write_oauth_auth_file(&older_dir, &older_tokens, "acc-current");

    let mut newer_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "newer-runtime",
        "rt-newer-runtime",
    );
    newer_tokens.access_token = make_jwt(serde_json::json!({
        "exp": 20_000i64,
        "https://api.openai.com/auth": { "chatgpt_account_id": "acc-current" }
    }));
    let newer_dir = crate::modules::codex_temp_login::isolated_test_profile();
    write_oauth_auth_file(&newer_dir, &newer_tokens, "acc-current");
    let external = env.codex_home();
    write_oauth_auth_file(&external, &newer_tokens, "acc-current");
    write_managed_projection_to_dir(&external, &account).unwrap();
    // Neither an external marker nor a temporary login without a projection suffices.
    assert!(!super::sync_account_from_runtime_authority_dirs(
        &account.id,
        &[external, newer_dir.clone()],
    ).unwrap());
    write_managed_projection_to_dir(&newer_dir, &account).unwrap();
    assert!(
        super::sync_account_from_runtime_authority_dirs(&account.id, &[newer_dir, older_dir])
            .expect("sync newest runtime authority")
    );
    let persisted = load_account(&account.id).expect("load synced account");
    assert_eq!(persisted.tokens.access_token, newer_tokens.access_token);
    assert_eq!(
        persisted.tokens.refresh_token.as_deref(),
        newer_tokens.refresh_token.as_deref()
    );
}

#[test]
fn reauth_consumer_sync_keeps_running_official_profile_unchanged() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let env = TestEnvGuard::new("codex-reauth-local-store-only-test");
    let account = seed_oauth_account(make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "reauth-new",
        "rt-reauth-new",
    ));
    let runtime_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "runtime-current",
        "rt-runtime-current",
    );
    write_oauth_auth_file(&env.codex_home(), &runtime_tokens, "acc-current");
    let before = fs::read(env.codex_home().join("auth.json")).unwrap();
    tokio::runtime::Runtime::new()
        .expect("create runtime")
        .block_on(super::sync_bound_oauth_consumers_after_reauth(&account.id))
        .expect("sync reauthorized local consumers");

    assert!(super::load_local_oauth_snapshot_from_official_store(&env.codex_home()).is_none());
    assert_eq!(fs::read(env.codex_home().join("auth.json")).unwrap(), before);
    let persisted_account = load_account(&account.id).expect("local Juling account");
    assert_eq!(
        persisted_account.tokens.access_token,
        account.tokens.access_token
    );
}

#[test]
fn default_auth_store_prefers_auth_json_over_keychain() {
    let base_dir = make_temp_dir("codex-auth-store-file-priority-test");
    let file_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "file",
        "rt-file",
    );
    let keychain_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "keychain",
        "rt-keychain",
    );
    write_oauth_auth_file(&base_dir, &file_tokens, "acc-current");

    let snapshot = super::load_local_oauth_snapshot_from_official_store_with_keychain_reader(
        &base_dir,
        |_| Ok(Some(build_oauth_auth_file(&keychain_tokens, "acc-current"))),
    )
    .expect("file auth snapshot");

    assert_eq!(snapshot.tokens.access_token, file_tokens.access_token);
    assert_eq!(snapshot.tokens.refresh_token.as_deref(), Some("rt-file"));
    fs::remove_dir_all(&base_dir).expect("cleanup temp dir");
}

#[test]
fn explicit_keyring_auth_store_prefers_keychain() {
    let base_dir = make_temp_dir("codex-auth-store-keyring-priority-test");
    let file_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "file",
        "rt-file",
    );
    let keychain_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "keychain",
        "rt-keychain",
    );
    write_oauth_auth_file(&base_dir, &file_tokens, "acc-current");
    fs::write(
        base_dir.join("config.toml"),
        "cli_auth_credentials_store = \"keyring\"\n",
    )
    .expect("write keyring config");

    let snapshot = super::load_local_oauth_snapshot_from_official_store_with_keychain_reader(
        &base_dir,
        |_| Ok(Some(build_oauth_auth_file(&keychain_tokens, "acc-current"))),
    )
    .expect("keychain auth snapshot");

    assert_eq!(snapshot.tokens.access_token, keychain_tokens.access_token);
    assert_eq!(
        snapshot.tokens.refresh_token.as_deref(),
        Some("rt-keychain")
    );
    fs::remove_dir_all(&base_dir).expect("cleanup temp dir");
}

#[test]
fn switch_presync_only_persists_rotated_credentials_from_owned_login_profiles() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let env = TestEnvGuard::new("codex-switch-presync-current-auth-test");
    let mut current = seed_oauth_account(make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "stored",
        "rt-stored",
    ));
    current.token_updated_at = Some(1);
    save_account(&current).expect("make stored credential older than official refresh");
    let target = upsert_account(make_codex_tokens(
        "target@example.com",
        "acc-target",
        "org-target",
        "target",
        "rt-target",
    ))
    .expect("seed target account");
    assert_ne!(target.id, current.id);
    assert_eq!(
        load_account_index().current_account_id.as_deref(),
        Some(current.id.as_str())
    );

    let rotated_tokens = make_codex_tokens(
        "demo@example.com",
        "acc-current",
        "org-current",
        "rotated",
        "rt-rotated",
    );
    write_oauth_auth_file(&env.codex_home(), &rotated_tokens, "acc-current");

    let before = fs::read(env.codex_home().join("auth.json")).unwrap();
    assert!(!super::sync_account_from_runtime_authority_dirs(&current.id, &[env.codex_home()]).unwrap());
    assert_eq!(load_account(&current.id).unwrap().tokens.refresh_token, current.tokens.refresh_token);
    assert_eq!(fs::read(env.codex_home().join("auth.json")).unwrap(), before);

    let profile = crate::modules::codex_temp_login::isolated_test_profile();
    write_managed_projection_to_dir(&profile, &current).unwrap();
    write_oauth_auth_file(&profile, &rotated_tokens, "acc-current");
    assert!(super::sync_account_from_runtime_authority_dirs(&current.id, &[profile]).unwrap());
    let persisted = load_account(&current.id).expect("load current account after presync");
    assert_eq!(persisted.tokens.access_token, rotated_tokens.access_token);
    assert_eq!(
        persisted.tokens.refresh_token.as_deref(),
        Some("rt-rotated")
    );
}
