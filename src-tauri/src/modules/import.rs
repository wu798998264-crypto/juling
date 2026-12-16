use crate::models;
use crate::modules;
use tauri::Emitter;

fn nonempty_note_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn looks_like_google_refresh_token(value: &str) -> bool {
    value.trim().starts_with("1//")
}

fn validate_delimited_email(email: &str) -> Result<(), String> {
    if email.is_empty() || !email.contains('@') {
        return Err("账号格式无效".to_string());
    }
    let (local, domain) = email
        .split_once('@')
        .ok_or_else(|| "账号格式无效".to_string())?;
    if local.is_empty() || domain.is_empty() || !domain.contains('.') {
        return Err("账号格式无效".to_string());
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct DelimitedAccountLine {
    email: String,
    note_update: modules::account::AccountNoteUpdate,
    refresh_token: Option<String>,
}

fn parse_delimited_account_line(line: &str) -> Result<DelimitedAccountLine, String> {
    let parts: Vec<&str> = line.split("----").map(str::trim).collect();
    if parts.len() < 3 || parts.len() > 5 {
        return Err("待授权账号格式无效".to_string());
    }
    validate_delimited_email(parts[0])?;
    let email = parts[0].to_string();
    if parts.len() == 5 {
        return Ok(DelimitedAccountLine {
            email,
            note_update: modules::account::AccountNoteUpdate {
                note: None,
                account_password: nonempty_note_value(parts[1]),
                aux_email: nonempty_note_value(parts[2]),
                two_factor_secret: nonempty_note_value(parts[3]),
                phone_number: None,
                mail_url: None,
            },
            refresh_token: nonempty_note_value(parts[4]),
        });
    }
    if parts.len() == 4 && looks_like_google_refresh_token(parts[3]) {
        return Ok(DelimitedAccountLine {
            email,
            note_update: modules::account::AccountNoteUpdate {
                note: None,
                account_password: nonempty_note_value(parts[1]),
                two_factor_secret: nonempty_note_value(parts[2]),
                phone_number: None,
                mail_url: None,
                aux_email: None,
            },
            refresh_token: nonempty_note_value(parts[3]),
        });
    }
    Ok(DelimitedAccountLine {
        email,
        note_update: modules::account::AccountNoteUpdate {
            note: None,
            account_password: nonempty_note_value(parts[1]),
            two_factor_secret: nonempty_note_value(parts[2]),
            phone_number: None,
            mail_url: parts.get(3).copied().and_then(nonempty_note_value),
            aux_email: None,
        },
        refresh_token: None,
    })
}

fn find_account_by_email(email: &str) -> Result<Option<models::Account>, String> {
    Ok(modules::list_accounts()?
        .into_iter()
        .find(|account| account.email.eq_ignore_ascii_case(email)))
}

fn import_account_profile_only(
    email: String,
    note_update: modules::account::AccountNoteUpdate,
) -> Result<models::Account, String> {
    if let Some(existing) = find_account_by_email(&email)? {
        return modules::account::update_account_note(&existing.id, note_update);
    }
    modules::account::create_pending_oauth_account(email, note_update)
}

async fn import_delimited_account_line(
    parsed: DelimitedAccountLine,
) -> Result<models::Account, String> {
    if let Some(refresh_token) = parsed
        .refresh_token
        .as_deref()
        .filter(|value| looks_like_google_refresh_token(value))
        .map(str::to_string)
    {
        match modules::oauth::refresh_access_token(&refresh_token).await {
            Ok(token_response) => {
                let token = models::TokenData::new(
                    token_response.access_token,
                    token_response
                        .refresh_token
                        .unwrap_or_else(|| refresh_token.clone()),
                    token_response.expires_in,
                    Some(parsed.email.clone()),
                    None,
                    None,
                )
                .with_oauth_metadata(token_response.oauth_client_key, token_response.id_token);
                let account = modules::upsert_account(parsed.email.clone(), None, token)?;
                return modules::account::update_account_note(&account.id, parsed.note_update);
            }
            Err(error) => {
                modules::logger::log_error(&format!(
                    "刷新 Token 失败 {}，改为只导入账号资料: {}",
                    parsed.email, error
                ));
            }
        }
    }
    import_account_profile_only(parsed.email, parsed.note_update)
}

/// 从 JSON 导入账号
pub async fn import_from_json_logic(json_content: String) -> Result<Vec<models::Account>, String> {
    modules::logger::log_info("开始从 JSON 导入账号...");

    let trimmed = json_content.trim();
    if trimmed.contains("----") && !trimmed.starts_with('{') && !trimmed.starts_with('[') {
        let mut imported = Vec::new();
        for (index, line) in trimmed
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .enumerate()
        {
            let parsed = parse_delimited_account_line(line)
                .map_err(|error| format!("第 {} 行{}", index + 1, error))?;
            imported.push(import_delimited_account_line(parsed).await?);
        }
        modules::logger::log_info(&format!("分隔行导入完成，共导入 {} 个账号", imported.len()));
        if !imported.is_empty() {
            modules::websocket::broadcast_data_changed("import_from_json");
        }
        return Ok(imported);
    }

    // 简化格式: [{"email": "xxx", "refresh_token": "..."}]
    #[derive(Debug, serde::Deserialize)]
    struct SimpleAccount {
        #[serde(default)]
        email: Option<String>,
        #[serde(default, alias = "refreshToken")]
        refresh_token: Option<String>,
        #[serde(default, alias = "pendingOAuth")]
        pending_oauth: bool,
        #[serde(default, alias = "authorizationStatus")]
        authorization_status: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(
            default,
            alias = "account_note",
            alias = "accountNote",
            alias = "note",
            alias = "remark"
        )]
        notes: Option<String>,
        #[serde(
            default,
            alias = "twoFactorSecret",
            alias = "account_two_factor_secret",
            alias = "accountTwoFactorSecret"
        )]
        two_factor_secret: Option<String>,
        #[serde(default, alias = "accountPassword", alias = "password")]
        account_password: Option<String>,
        #[serde(
            default,
            alias = "phoneNumber",
            alias = "account_phone_number",
            alias = "accountPhoneNumber"
        )]
        phone_number: Option<String>,
        #[serde(
            default,
            alias = "mailUrl",
            alias = "mail_address",
            alias = "mailAddress",
            alias = "mail_query_url",
            alias = "mailQueryUrl"
        )]
        mail_url: Option<String>,
        #[serde(
            default,
            alias = "auxEmail",
            alias = "backup_email",
            alias = "backupEmail",
            alias = "recovery_email",
            alias = "recoveryEmail"
        )]
        aux_email: Option<String>,
    }

    // 尝试解析为简化格式数组
    let simple_accounts: Result<Vec<SimpleAccount>, _> = serde_json::from_str(&json_content)
        .or_else(|_| {
            // 单个简化账号
            serde_json::from_str::<SimpleAccount>(&json_content).map(|a| vec![a])
        });

    if let Ok(accounts) = simple_accounts {
        let mut imported = Vec::new();

        for simple in accounts {
            modules::logger::log_info(&format!(
                "正在导入账号: {}",
                simple.email.as_deref().unwrap_or("<auto>")
            ));

            let has_pending_authorization_status = simple
                .authorization_status
                .as_deref()
                .map(str::trim)
                .map(|value| {
                    value.eq_ignore_ascii_case("pending")
                        || value.eq_ignore_ascii_case("pending_oauth")
                })
                .unwrap_or(false);
            if simple.pending_oauth
                || has_pending_authorization_status
                || simple
                    .refresh_token
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty()
            {
                let Some(email) = simple.email.clone().filter(|value| value.contains('@')) else {
                    continue;
                };
                match modules::account::create_pending_oauth_account_with_tags(
                    email,
                    modules::account::AccountNoteUpdate {
                        note: simple.notes,
                        two_factor_secret: simple.two_factor_secret,
                        account_password: simple.account_password,
                        phone_number: simple.phone_number,
                        mail_url: simple.mail_url,
                        aux_email: simple.aux_email,
                    },
                    simple.tags,
                ) {
                    Ok(account) => imported.push(account),
                    Err(error) => {
                        modules::logger::log_error(&format!("保存待授权账号失败: {}", error))
                    }
                }
                continue;
            }
            let refresh_token = simple.refresh_token.clone().unwrap_or_default();
            // 使用 refresh_token 获取 access_token
            match modules::oauth::refresh_access_token(&refresh_token).await {
                Ok(token_response) => {
                    let email = match simple
                        .email
                        .clone()
                        .filter(|value| !value.trim().is_empty())
                    {
                        Some(email) => email,
                        None => match modules::oauth::get_user_info(&token_response.access_token)
                            .await
                        {
                            Ok(info) => info.email,
                            Err(error) => {
                                modules::logger::log_error(&format!(
                                    "自动识别导入账号邮箱失败: {}",
                                    error
                                ));
                                continue;
                            }
                        },
                    };
                    // 构建 TokenData
                    let token = models::TokenData::new(
                        token_response.access_token,
                        token_response.refresh_token.unwrap_or(refresh_token),
                        token_response.expires_in,
                        Some(email.clone()),
                        None,
                        None,
                    )
                    .with_oauth_metadata(token_response.oauth_client_key, token_response.id_token);

                    match modules::upsert_account(email.clone(), None, token) {
                        Ok(mut new_account) => {
                            if !simple.tags.is_empty() {
                                if let Ok(acc) = modules::account::update_account_tags(
                                    &new_account.id,
                                    simple.tags,
                                ) {
                                    new_account = acc;
                                }
                            }
                            let note_update = modules::account::AccountNoteUpdate {
                                note: simple.notes,
                                two_factor_secret: simple.two_factor_secret,
                                account_password: simple.account_password,
                                phone_number: simple.phone_number,
                                mail_url: simple.mail_url,
                                aux_email: simple.aux_email,
                            };
                            match modules::account::update_account_note(
                                &new_account.id,
                                note_update,
                            ) {
                                Ok(acc) => new_account = acc,
                                Err(error) => {
                                    modules::logger::log_error(&format!(
                                        "保存账号备注失败 {}: {}",
                                        new_account.email, error
                                    ));
                                    continue;
                                }
                            }
                            modules::logger::log_info(&format!(
                                "导入账号成功: {}",
                                new_account.email
                            ));
                            imported.push(new_account);
                        }
                        Err(e) => {
                            modules::logger::log_error(&format!("保存账号失败 {}: {}", email, e));
                        }
                    }
                }
                Err(e) => {
                    modules::logger::log_error(&format!(
                        "刷新 Token 失败 {}: {}",
                        simple.email.as_deref().unwrap_or("<auto>"),
                        e
                    ));
                }
            }
        }

        modules::logger::log_info(&format!("JSON 导入完成，共导入 {} 个账号", imported.len()));
        return Ok(imported);
    }

    // 尝试解析为完整账号格式（向后兼容）
    let accounts: Vec<models::Account> = serde_json::from_str(&json_content)
        .or_else(|_| serde_json::from_str::<models::Account>(&json_content).map(|a| vec![a]))
        .map_err(|e| format!("JSON 格式错误: {}", e))?;

    let mut imported = Vec::new();

    for old_account in accounts {
        match modules::upsert_account(
            old_account.email.clone(),
            old_account.name.clone(),
            old_account.token.clone(),
        ) {
            Ok(mut new_account) => {
                if !old_account.tags.is_empty() {
                    if let Ok(acc) =
                        modules::account::update_account_tags(&new_account.id, old_account.tags)
                    {
                        new_account = acc;
                    }
                }
                match modules::account::update_account_note(
                    &new_account.id,
                    modules::account::AccountNoteUpdate {
                        note: old_account.notes,
                        two_factor_secret: old_account.two_factor_secret,
                        account_password: old_account.account_password,
                        phone_number: old_account.phone_number,
                        mail_url: old_account.mail_url,
                        aux_email: old_account.aux_email,
                    },
                ) {
                    Ok(acc) => new_account = acc,
                    Err(error) => {
                        modules::logger::log_error(&format!(
                            "保存账号备注失败 {}: {}",
                            new_account.email, error
                        ));
                        continue;
                    }
                }
                modules::logger::log_info(&format!("导入账号: {}", new_account.email));
                imported.push(new_account);
            }
            Err(e) => {
                modules::logger::log_error(&format!("导入账号失败 {}: {}", old_account.email, e));
            }
        }
    }

    modules::logger::log_info(&format!("JSON 导入完成，共导入 {} 个账号", imported.len()));

    // 广播数据变更通知
    if !imported.is_empty() {
        modules::websocket::broadcast_data_changed("import_from_json");
    }

    Ok(imported)
}

#[derive(serde::Serialize, Clone)]
pub struct FileImportResult {
    pub imported: Vec<models::Account>,
    pub failed: Vec<FileImportFailure>,
}

#[derive(serde::Serialize, Clone)]
pub struct FileImportFailure {
    pub email: String,
    pub error: String,
}

/// 从本地文件导入账号（支持多种 JSON 格式）
pub async fn import_from_files_logic(file_paths: Vec<String>) -> Result<FileImportResult, String> {
    use std::fs;
    use std::path::Path;

    if file_paths.is_empty() {
        return Err("未选择任何文件".to_string());
    }

    modules::logger::log_info(&format!("开始从 {} 个文件导入账号...", file_paths.len()));

    // 收集所有候选条目
    let mut candidates: Vec<ImportEntry> = Vec::new();

    for file_path in &file_paths {
        let path = Path::new(file_path);
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                modules::logger::log_error(&format!("读取文件失败 {:?}: {}", file_path, e));
                continue;
            }
        };

        let trimmed = content.trim();
        if trimmed.is_empty() {
            continue;
        }

        // 从文件名推断 email
        let filename_email = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.replace("_at_", "@").replace("_AT_", "@"))
            .filter(|s| s.contains('@'));

        // 尝试解析为 JSON
        let parsed: serde_json::Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                modules::logger::log_error(&format!("JSON 解析失败 {:?}: {}", file_path, e));
                continue;
            }
        };

        match parsed {
            serde_json::Value::Array(arr) => {
                // Format B: JSON 数组
                for item in arr {
                    if let Some(entry) = extract_import_entry(&item, &filename_email) {
                        candidates.push(entry);
                    }
                }
            }
            serde_json::Value::Object(_) => {
                // Format A / D: 单个对象
                if let Some(entry) = extract_import_entry(&parsed, &filename_email) {
                    candidates.push(entry);
                }
            }
            _ => {
                modules::logger::log_error(&format!("不支持的 JSON 格式 {:?}", file_path));
            }
        }
    }

    if candidates.is_empty() {
        return Err("未找到有效的 refresh_token".to_string());
    }

    modules::logger::log_info(&format!(
        "发现 {} 个候选账号，开始导入...",
        candidates.len()
    ));

    let mut imported = Vec::new();
    let mut failed: Vec<FileImportFailure> = Vec::new();
    let total = candidates.len();

    for (index, entry) in candidates.into_iter().enumerate() {
        // 发送进度事件
        if let Some(app_handle) = crate::get_app_handle() {
            let _ = app_handle.emit(
                "accounts:file-import-progress",
                serde_json::json!({
                    "current": index + 1,
                    "total": total,
                    "email": entry.email.as_deref().unwrap_or(""),
                }),
            );
        }

        let Some(refresh_token) = entry.refresh_token else {
            let email = entry.email.unwrap_or_default();
            match modules::account::create_pending_oauth_account_with_tags(
                email.clone(),
                entry.note_update,
                entry.tags,
            ) {
                Ok(account) => imported.push(account),
                Err(error) => {
                    modules::logger::log_error(&format!("保存待授权账号失败 {}: {}", email, error));
                    failed.push(FileImportFailure { email, error });
                }
            }
            continue;
        };

        // 使用 refresh_token 获取 access_token
        match modules::oauth::refresh_access_token(&refresh_token).await {
            Ok(token_response) => {
                // 尝试获取用户信息以确定 email
                let email = if let Some(ref e) = entry.email {
                    e.clone()
                } else {
                    match modules::oauth::get_user_info(&token_response.access_token).await {
                        Ok(info) => info.email,
                        Err(e) => {
                            modules::logger::log_error(&format!(
                                "获取用户信息失败，跳过此条目: {}",
                                e
                            ));
                            continue;
                        }
                    }
                };

                let token = models::TokenData::new(
                    token_response.access_token,
                    token_response.refresh_token.unwrap_or(refresh_token),
                    token_response.expires_in,
                    Some(email.clone()),
                    None,
                    None,
                )
                .with_oauth_metadata(token_response.oauth_client_key, token_response.id_token);

                match modules::upsert_account(email.clone(), None, token) {
                    Ok(mut new_account) => {
                        if !entry.tags.is_empty() {
                            if let Ok(acc) =
                                modules::account::update_account_tags(&new_account.id, entry.tags)
                            {
                                new_account = acc;
                            }
                        }
                        match modules::account::update_account_note(
                            &new_account.id,
                            entry.note_update,
                        ) {
                            Ok(acc) => new_account = acc,
                            Err(error) => {
                                let msg = format!("保存账号备注失败: {}", error);
                                modules::logger::log_error(&format!("{}: {}", email, msg));
                                failed.push(FileImportFailure { email, error: msg });
                                continue;
                            }
                        }
                        modules::logger::log_info(&format!("导入账号成功: {}", new_account.email));
                        imported.push(new_account);
                    }
                    Err(e) => {
                        let msg = format!("保存失败: {}", e);
                        modules::logger::log_error(&format!("保存账号失败 {}: {}", email, msg));
                        failed.push(FileImportFailure { email, error: msg });
                    }
                }
            }
            Err(e) => {
                let label = entry.email.as_deref().unwrap_or("unknown").to_string();
                let msg = format!("Token 刷新失败: {}", e);
                modules::logger::log_error(&format!("{}: {}", label, msg));
                failed.push(FileImportFailure {
                    email: label,
                    error: msg,
                });
            }
        }
    }

    modules::logger::log_info(&format!(
        "文件导入完成，成功 {} 个，失败 {} 个",
        imported.len(),
        failed.len()
    ));

    if !imported.is_empty() {
        modules::websocket::broadcast_data_changed("import_from_files");
    }

    Ok(FileImportResult { imported, failed })
}

struct ImportEntry {
    email: Option<String>,
    refresh_token: Option<String>,
    tags: Vec<String>,
    note_update: modules::account::AccountNoteUpdate,
}

/// 从 JSON 值中提取 ImportEntry
fn extract_import_entry(
    value: &serde_json::Value,
    fallback_email: &Option<String>,
) -> Option<ImportEntry> {
    let obj = value.as_object()?;

    let pending_oauth = obj
        .get("pending_oauth")
        .or_else(|| obj.get("pendingOAuth"))
        .and_then(|value| value.as_bool())
        .unwrap_or(false);

    // 提取 refresh_token：顶层 或 token.refresh_token
    let refresh_token = obj
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .or_else(|| {
            obj.get("token")
                .and_then(|t| t.get("refresh_token"))
                .and_then(|v| v.as_str())
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let refresh_token = if pending_oauth {
        None
    } else {
        Some(refresh_token?)
    };

    // 提取 email：顶层
    let email = obj
        .get("email")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| fallback_email.clone());

    let tags = obj
        .get("tags")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|val| val.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect::<Vec<String>>()
        })
        .unwrap_or_default();

    let read_string = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| obj.get(*key).and_then(|value| value.as_str()))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let notes = read_string(&["notes", "note", "account_note", "accountNote", "remark"]);
    let two_factor_secret = read_string(&[
        "two_factor_secret",
        "twoFactorSecret",
        "account_two_factor_secret",
        "accountTwoFactorSecret",
    ]);
    let account_password = read_string(&["account_password", "accountPassword", "password"]);
    let phone_number = read_string(&[
        "phone_number",
        "phoneNumber",
        "account_phone_number",
        "accountPhoneNumber",
    ]);
    let mail_url = read_string(&[
        "mail_url",
        "mailUrl",
        "mail_address",
        "mailAddress",
        "mail_query_url",
        "mailQueryUrl",
    ]);
    let aux_email = read_string(&[
        "aux_email",
        "auxEmail",
        "backup_email",
        "backupEmail",
        "recovery_email",
        "recoveryEmail",
    ]);

    Some(ImportEntry {
        email,
        refresh_token,
        tags,
        note_update: modules::account::AccountNoteUpdate {
            note: notes,
            two_factor_secret,
            account_password,
            phone_number,
            mail_url,
            aux_email,
        },
    })
}

#[cfg(test)]
mod account_note_import_tests {
    use super::*;
    use std::fs;

    fn with_test_data_dir<T>(name: &str, run: impl FnOnce() -> T) -> T {
        let _lock = crate::modules::test_support::env_lock()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let data_dir = std::env::temp_dir().join(format!(
            "{}-{}-{}",
            name,
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&data_dir);
        fs::create_dir_all(&data_dir).expect("create test data dir");
        std::env::set_var("JULING_TOOLS_TEST_DATA_DIR", &data_dir);
        let result = run();
        std::env::remove_var("JULING_TOOLS_TEST_DATA_DIR");
        let _ = fs::remove_dir_all(&data_dir);
        result
    }

    #[test]
    fn import_pending_oauth_json_preserves_tags_and_notes() {
        with_test_data_dir("antigravity-pending-json-import-test", || {
            let runtime = tokio::runtime::Runtime::new().expect("create runtime");
            let accounts = runtime
                .block_on(import_from_json_logic(
                    r#"{
                      "email": "pending-json@example.com",
                      "pending_oauth": true,
                      "tags": ["test", "work"],
                      "notes": "delivery note",
                      "account_password": "password-1",
                      "two_factor_secret": "JBSWY3DPEHPK3PXP",
                      "phone_number": "13800000000",
                      "mail_url": "https://mail.example.test/inbox"
                    }"#
                    .to_string(),
                ))
                .expect("import pending JSON");
            assert_eq!(accounts.len(), 1);
            let account = &accounts[0];
            assert!(account.pending_oauth);
            assert_eq!(account.tags, ["test", "work"]);
            assert_eq!(account.notes.as_deref(), Some("delivery note"));
            assert_eq!(account.account_password.as_deref(), Some("password-1"));
            assert_eq!(
                account.two_factor_secret.as_deref(),
                Some("JBSWY3DPEHPK3PXP")
            );
            assert_eq!(account.phone_number.as_deref(), Some("13800000000"));
            assert_eq!(
                account.mail_url.as_deref(),
                Some("https://mail.example.test/inbox")
            );
        });
    }

    #[test]
    fn pending_oauth_file_round_trip_preserves_tags_and_notes() {
        with_test_data_dir("antigravity-pending-file-import-test", || {
            let data_dir = std::env::var_os("JULING_TOOLS_TEST_DATA_DIR").unwrap();
            let data_dir = std::path::Path::new(&data_dir);
            let source = modules::account::create_pending_oauth_account_with_tags(
                "pending-file@example.test".to_string(),
                modules::account::AccountNoteUpdate {
                    note: Some("delivery note".to_string()),
                    ..Default::default()
                },
                vec!["work".to_string()],
            )
            .expect("create source account");
            let runtime = tokio::runtime::Runtime::new().expect("create runtime");
            let json = runtime
                .block_on(crate::commands::import::export_accounts(vec![source.id]))
                .expect("export source account");
            let path = data_dir.join("accounts_export.json");
            fs::write(&path, json).expect("write account export");
            fs::write(
                data_dir.join("unselected.json"),
                r#"[{"email":"unselected@example.test","pending_oauth":true}]"#,
            )
            .unwrap();

            std::env::set_var("JULING_TOOLS_TEST_DATA_DIR", data_dir.join("restored"));
            assert!(runtime.block_on(import_from_files_logic(Vec::new())).is_err());
            let result = runtime
                .block_on(import_from_files_logic(vec![path.to_string_lossy().into_owned()]))
                .expect("import account file");
            assert!(result.failed.is_empty(), "{}", serde_json::json!(result.failed));
            assert_eq!(result.imported.len(), 1);
            let account = modules::account::load_account(&result.imported[0].id).unwrap();
            assert_eq!(account.email, "pending-file@example.test");
            assert_eq!(modules::account::list_accounts().unwrap().len(), 1);
            assert!(account.pending_oauth);
            assert_eq!(account.tags, ["work"]);
            assert_eq!(account.notes.as_deref(), Some("delivery note"));
        });
    }

    #[test]
    fn import_pending_oauth_delimited_line_preserves_fields() {
        with_test_data_dir("antigravity-pending-line-import-test", || {
            let runtime = tokio::runtime::Runtime::new().expect("create runtime");
            let accounts = runtime
                .block_on(import_from_json_logic(
                    "line@example.com----password-2----JBSWY3DPEHPK3PXP----https://mail.example.test/open"
                        .to_string(),
                ))
                .expect("import pending line");
            assert_eq!(accounts.len(), 1);
            let account = &accounts[0];
            assert!(account.pending_oauth);
            assert_eq!(account.account_password.as_deref(), Some("password-2"));
            assert_eq!(
                account.two_factor_secret.as_deref(),
                Some("JBSWY3DPEHPK3PXP")
            );
            assert_eq!(
                account.mail_url.as_deref(),
                Some("https://mail.example.test/open")
            );
        });
    }

    #[test]
    fn parse_delimited_credential_line_maps_aux_email_and_refresh_token() {
        let parsed = super::parse_delimited_account_line(
            "user@example.com----pwd123----backup@smailbox.us----JBSWY3DPEHPK3PXP----1//05abcTOKEN",
        )
        .expect("parse 5-part line");
        assert_eq!(parsed.email, "user@example.com");
        assert_eq!(
            parsed.note_update.account_password.as_deref(),
            Some("pwd123")
        );
        assert_eq!(
            parsed.note_update.aux_email.as_deref(),
            Some("backup@smailbox.us")
        );
        assert_eq!(
            parsed.note_update.two_factor_secret.as_deref(),
            Some("JBSWY3DPEHPK3PXP")
        );
        assert_eq!(parsed.refresh_token.as_deref(), Some("1//05abcTOKEN"));
        assert!(parsed.note_update.mail_url.is_none());
    }

    #[test]
    fn import_credential_line_without_rt_saves_account_profile() {
        with_test_data_dir("antigravity-credential-line-profile-only-test", || {
            let runtime = tokio::runtime::Runtime::new().expect("create runtime");
            let accounts = runtime
                .block_on(import_from_json_logic(
                    "profile@example.com----pwd----aux@smailbox.us----JBSWY3DPEHPK3PXP----"
                        .to_string(),
                ))
                .expect("import profile-only line");
            assert_eq!(accounts.len(), 1);
            let account = &accounts[0];
            assert!(account.pending_oauth);
            assert_eq!(account.account_password.as_deref(), Some("pwd"));
            assert_eq!(account.aux_email.as_deref(), Some("aux@smailbox.us"));
            assert_eq!(
                account.two_factor_secret.as_deref(),
                Some("JBSWY3DPEHPK3PXP")
            );
        });
    }
}
