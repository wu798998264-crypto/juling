use super::*;
use base64::Engine;

#[tokio::test]
async fn api_key_image_routing_stays_isolated_to_bound_account_pool() {
    let root = tempfile::tempdir().unwrap();
    let mut collection: CodexLocalAccessCollection = serde_json::from_value(json!({
        "enabled": true, "port": 1455, "apiKey": "fixture-primary-key",
        "accountIds": ["pool-a", "pool-b"], "createdAt": 1, "updatedAt": 2
    }))
    .unwrap();
    collection.max_account_concurrency = 1;
    collection.account_concurrency_wait_ms = 0;
    collection.max_retry_interval_ms = 0;
    collection.session_affinity = false;
    collection.bound_oauth_quota_reserve = None;
    let mut host = NativeHostBridge::for_collection(collection);
    host.profile_dir = Some(root.path().to_path_buf());
    let mut owner = CodexAccount::new(
        "pool-a".into(),
        "fixture@example.invalid".into(),
        crate::models::codex::CodexTokens {
            access_token: format!(
                "e30.{}.fixture",
                base64::engine::general_purpose::URL_SAFE_NO_PAD
                    .encode(json!({"exp": chrono::Utc::now().timestamp() + 86400}).to_string())
            ),
            refresh_token: None,
            id_token: "fixture-id".into(),
        },
    );
    owner.plan_type = Some("plus".into());
    owner.egress_proxy_disabled = true;
    owner.usage_updated_at = Some(chrono::Utc::now().timestamp());
    owner.quota = Some(
        serde_json::from_value(json!({
            "hourly_percentage": 60, "weekly_percentage": 70,
            "hourly_window_present": true, "weekly_window_present": true,
            "hourly_reset_time": null
        }))
        .unwrap(),
    );
    host.account_overrides.insert(owner.id.clone(), owner);
    host.account_overrides
        .get_mut("pool-a")
        .unwrap()
        .tokens
        .refresh_token = Some("fixture-refresh".into());
    let mut pool_b_account = host.account_overrides["pool-a"].clone();
    pool_b_account.id = "pool-b".into();
    pool_b_account.email = "pool-b@example.invalid".into();
    host.account_overrides.insert("pool-b".into(), pool_b_account);

    let collection = host.collection_override.as_mut().unwrap();
    collection.account_ids = vec!["pool-a".into(), "pool-b".into()];
    collection.image_generation_mode = CodexLocalAccessImageGenerationMode::Enabled;
    collection.image_generation_model = "gpt-image-2".into();
    collection.image_generation_account_ids = vec!["pool-a".into(), "pool-b".into()];
    collection.api_keys = serde_json::from_value(json!([
        {
            "id": "key-a",
            "key": "fixture-key-a",
            "label": "Key A",
            "enabled": true,
            "inheritAccountPool": false,
            "accountIds": ["pool-a"]
        },
        {
            "id": "key-b",
            "key": "fixture-key-b",
            "label": "Key B",
            "enabled": true,
            "inheritAccountPool": false,
            "accountIds": ["pool-b"]
        }
    ]))
    .unwrap();
    // Shared gateway mode (not a single-instance profile gateway)
    let profile_dir = host.profile_dir.take();

    let caller_a = native_contract::Caller {
        id: "key-a".into(),
        label: "Key A".into(),
    };
    let caller_b = native_contract::Caller {
        id: "key-b".into(),
        label: "Key B".into(),
    };
    let image_req = native_contract::ImageRouteRequest {
        model: Some("gpt-image-2".into()),
        responses_model: None,
        edit: true,
        target_account_id: None,
        force_refresh: false,
        preferred_account_id: None,
        excluded_account_ids: vec![],
    };

    for edit in [false, true, false, true] {
        let image_req = native_contract::ImageRouteRequest { edit, ..image_req.clone() };
        let route_a = native_image_route(&host, &caller_a, image_req.clone())
            .await
            .unwrap();
        assert_eq!(route_a.route.account_id, "pool-a");
        drop(route_a);

        let route_b = native_image_route(&host, &caller_b, image_req.clone())
            .await
            .unwrap();
        assert_eq!(route_b.route.account_id, "pool-b");
        drop(route_b);
    }

    // Pausing pool-a must fail key-a rather than borrowing pool-b
    host.collection_override.as_mut().unwrap().paused_account_ids = vec!["pool-a".into()];
    let err = native_image_route(&host, &caller_a, image_req.clone())
        .await
        .err()
        .expect("key-a must not borrow pool-b");
    assert_eq!(err.code, "image_source_unavailable");
    // key-b still routes to pool-b
    let route_b = native_image_route(&host, &caller_b, image_req.clone())
        .await
        .unwrap();
    assert_eq!(route_b.route.account_id, "pool-b");
    drop(route_b);

    // Single-instance profile gateway with an external image source keeps working
    host.profile_dir = profile_dir;
    host.collection_override.as_mut().unwrap().paused_account_ids.clear();
    host.collection_override.as_mut().unwrap().image_generation_account_ids = vec!["pool-b".into()];
    let route_profile = native_image_route(&host, &caller_a, image_req)
        .await
        .unwrap();
    assert_eq!(route_profile.route.account_id, "pool-b");
}
