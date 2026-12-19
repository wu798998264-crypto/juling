use super::*;

const RELAY_BASE: &str = "https://relay.example.test/v1";

fn fixture_account() -> (CodexAccount, ApiProviderConfig) {
    let account = CodexAccount::new_api_key(
        "provider-catalog".into(),
        "fixture@example.invalid".into(),
        "synthetic-key".into(),
        CodexApiProviderMode::Custom,
        Some(RELAY_BASE.into()),
        Some("relay".into()),
        Some("Fixture".into()),
        vec![],
    );
    let config = ApiProviderConfig {
        mode: CodexApiProviderMode::Custom,
        base_url: Some(RELAY_BASE.into()),
        provider_id: Some("relay".into()),
        provider_name: Some("Fixture".into()),
    };
    (account, config)
}

#[test]
fn provider_route_upgrade_preserves_selection_and_other_settings() {
    use crate::modules::codex_local_access as gateway;
    let astra = "gpt-6.3-astra";
    let (mut account, _) = fixture_account();
    account.api_sync_model_catalog_to_codex = true;
    account.api_model_catalog = vec![astra.into(), "vendor-model".into()];
    for (via_gateway, expected) in [(true, "gpt-5.6-sol"), (false, "vendor-model")] {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let path = home.join(CODEX_MANAGED_MODEL_CATALOG_FILE);
        let config = get_config_toml_path(home);
        fs::write(&config, "model = \"gpt-5.6-terra\"\nmodel_catalog_json = \"juling-model-catalog.json\"\nmodel_reasoning_effort = \"high\"\n").unwrap();
        fs::write(
            &path,
            r#"{"models":[
          {"slug":"gpt-5.6-sol","display_name":"gpt-6.3-astra","context_window":123456},
          {"slug":"gpt-5.6-terra","display_name":"vendor-model"}
        ]}"#,
        )
        .unwrap();
        assert!(repair_provider_slots(home, &account, via_gateway).unwrap());
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["models"][0]["slug"], astra);
        assert_eq!(saved["models"][0]["context_window"], 123456);
        assert_eq!(saved["models"][1]["slug"], expected);
        let doc = crate::modules::codex_config_format::load_codex_config_doc(&config).unwrap();
        assert_eq!(doc["model"].as_str(), Some(expected));
        assert_eq!(doc["model_reasoning_effort"].as_str(), Some("high"));
        assert!(!repair_provider_slots(home, &account, via_gateway).unwrap());
        assert!(
            !crate::modules::codex_managed_model_catalog_version::needs_provider_route_check(&path)
        );
    }
    let slots = gateway::allocate_provider_model_slots(&[
        astra.into(),
        "gpt-5.6-sol".into(),
        "vendor-model".into(),
    ]);
    assert_eq!(slots[0].client_model, astra);
    assert_eq!(slots[1].client_model, "gpt-5.6-sol");
    assert_eq!(slots[2].client_model, "gpt-5.6-terra");
}

#[test]
fn provider_route_upgrade_leaves_user_catalog_untouched() {
    let (mut account, _) = fixture_account();
    account.api_model_catalog = vec!["gpt-6.3-astra".into()];
    let dir = tempfile::tempdir().unwrap();
    let config = get_config_toml_path(dir.path());
    let original = "model_catalog_json = \"custom.json\"\n";
    fs::write(&config, original).unwrap();
    assert!(!repair_provider_slots(dir.path(), &account, false).unwrap());
    assert_eq!(fs::read_to_string(config).unwrap(), original);
}

#[test]
fn provider_route_upgrade_direct_writer_never_publishes_gateway_aliases() {
    let (mut account, config) = fixture_account();
    account.api_model_catalog = vec!["vendor-model".into(), "gpt-6.3-astra".into()];
    account.api_sync_model_catalog_to_codex = true;
    account.api_instance_access_mode = Some("gateway".into());
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    write_api_key_runtime_provider_to_config_toml(home, &account, &config, false, true).unwrap();
    sync_or_cleanup_managed_model_catalog_for_dir(home, &account).unwrap();
    assert_eq!(
        configured_provider_base_url(home).as_deref(),
        Some(RELAY_BASE)
    );
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(home.join(CODEX_MANAGED_MODEL_CATALOG_FILE)).unwrap())
            .unwrap();
    for model in &account.api_model_catalog {
        assert!(saved["models"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["display_name"] == *model && row["slug"] == *model));
    }
}

#[test]
fn provider_route_upgrade_invalid_json_keeps_config_retryable() {
    let (mut account, _) = fixture_account();
    account.api_model_catalog = vec!["gpt-6.3-astra".into()];
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let config = get_config_toml_path(home);
    let original = "model = \"gpt-5.6-sol\"\nmodel_catalog_json = \"juling-model-catalog.json\"\n";
    fs::write(&config, original).unwrap();
    let path = home.join(CODEX_MANAGED_MODEL_CATALOG_FILE);
    fs::write(&path, "{").unwrap();
    assert!(repair_provider_slots(home, &account, false).is_err());
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    fs::write(
        &path,
        r#"{"models":[{"slug":"gpt-5.6-sol","display_name":"gpt-6.3-astra"}]}"#,
    )
    .unwrap();
    assert!(repair_provider_slots(home, &account, false).unwrap());
    assert!(fs::read_to_string(config)
        .unwrap()
        .contains("gpt-6.3-astra"));
}
