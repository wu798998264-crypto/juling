#[test]
fn manual_import_rejects_unowned_profile_even_if_it_has_credentials() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let env = TestEnvGuard::new("codex-local-import-profile-dir-test");

    // 多开实例的凭据只写在实例自己的 profile 目录里。
    let instance_dir = env.home_dir.join("instances").join("codex").join("work");
    std::fs::create_dir_all(&instance_dir).expect("create instance profile dir");
    std::fs::write(
        instance_dir.join("auth.json"),
        serde_json::json!({
            "auth_mode": "apikey",
            "OPENAI_API_KEY": "sk-instance-profile-key",
        })
        .to_string(),
    )
    .expect("write instance auth.json");

    let error = super::import_from_login_profile(&instance_dir).unwrap_err();
    assert!(error.contains("CODEX_TEMP_LOGIN_RECOVERY_NOT_FOUND"));
    assert!(instance_dir.join("auth.json").is_file());
}
