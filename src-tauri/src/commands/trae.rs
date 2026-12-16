use std::collections::BTreeMap;
use std::time::Instant;
use tauri::AppHandle;

use crate::models::trae::{TraeAccount, TraeOAuthStartResponse};
use crate::modules::{logger, trae_account, trae_auto_checkin, trae_oauth};

fn resolve_trae_refresh_protection_map(
    accounts: &[TraeAccount],
) -> BTreeMap<String, Option<std::path::PathBuf>> {
    trae_account::resolve_running_account_refresh_protection_map(accounts)
}

#[tauri::command]
pub async fn list_trae_accounts() -> Result<Vec<TraeAccount>, String> {
    tauri::async_runtime::spawn_blocking(trae_account::list_accounts_checked)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn delete_trae_account(account_id: String) -> Result<(), String> {
    trae_account::remove_account(&account_id)
}

#[tauri::command]
pub fn delete_trae_accounts(account_ids: Vec<String>) -> Result<(), String> {
    trae_account::remove_accounts(&account_ids)
}

#[tauri::command]
pub fn import_trae_from_json(json_content: String) -> Result<Vec<TraeAccount>, String> {
    trae_account::import_from_json(&json_content)
}

#[tauri::command]
pub async fn trae_oauth_login_start(
    platform_id: Option<String>,
) -> Result<TraeOAuthStartResponse, String> {
    let platform = trae_account::TraePlatformKind::parse(platform_id.as_deref())?;
    logger::log_info(&format!(
        "[Trae OAuth] start 命令触发: platform={}",
        platform.provider_key()
    ));
    trae_oauth::start_login(platform).await
}

#[tauri::command]
pub async fn trae_oauth_login_complete(
    app: AppHandle,
    login_id: String,
    platform_id: Option<String>,
) -> Result<TraeAccount, String> {
    let platform = trae_account::TraePlatformKind::parse(platform_id.as_deref())?;
    logger::log_info(&format!(
        "[Trae OAuth] complete 命令触发: platform={}, login_id={}",
        platform.provider_key(),
        login_id
    ));

    let payload = trae_oauth::complete_login(login_id.as_str(), platform).await?;
    let mut account = trae_account::upsert_account(payload)?;

    match trae_account::refresh_account_async(account.id.as_str()).await {
        Ok(refreshed) => account = refreshed,
        Err(err) => {
            logger::log_warn(&format!("[Trae OAuth] 登录后自动刷新配额失败: {}", err));
        }
    }

    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(account)
}

#[tauri::command]
pub fn trae_oauth_login_cancel(
    login_id: Option<String>,
    platform_id: Option<String>,
) -> Result<(), String> {
    let platform = trae_account::TraePlatformKind::parse(platform_id.as_deref())?;
    logger::log_info(&format!(
        "[Trae OAuth] cancel 命令触发: platform={}, login_id={}",
        platform.provider_key(),
        login_id.as_deref().unwrap_or("<none>")
    ));
    trae_oauth::cancel_login(login_id.as_deref(), platform)
}

#[tauri::command]
pub fn trae_oauth_submit_callback_url(
    login_id: String,
    callback_url: String,
    platform_id: Option<String>,
) -> Result<(), String> {
    let platform = trae_account::TraePlatformKind::parse(platform_id.as_deref())?;
    trae_oauth::submit_callback_url(login_id.as_str(), callback_url.as_str(), platform)
}

#[tauri::command]
pub fn export_trae_accounts(account_ids: Vec<String>) -> Result<String, String> {
    trae_account::export_accounts(&account_ids)
}

#[tauri::command]
pub async fn refresh_trae_token(app: AppHandle, account_id: String) -> Result<TraeAccount, String> {
    let started_at = Instant::now();
    logger::log_info(&format!(
        "[Trae Command] 手动刷新账号开始: account_id={}",
        account_id
    ));

    if let Ok(accounts) = trae_account::list_accounts_checked() {
        let protection_map = resolve_trae_refresh_protection_map(&accounts);
        if let Some(storage_path) = protection_map.get(account_id.as_str()) {
            logger::log_info(&format!(
                "[Trae Command] 命中运行中实例账号，改为仅额度刷新: account_id={}, storage_path={}",
                account_id,
                storage_path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "-".to_string())
            ));
            let result = trae_account::refresh_account_usage_only_async(
                &account_id,
                storage_path.as_deref(),
            )
            .await;
            match &result {
                Ok(account) => {
                    let _ = crate::modules::tray::update_tray_menu(&app);
                    logger::log_info(&format!(
                        "[Trae Command] 仅额度刷新完成: account_id={}, email={}, elapsed={}ms",
                        account.id,
                        account.email,
                        started_at.elapsed().as_millis()
                    ));
                }
                Err(err) => {
                    logger::log_warn(&format!(
                        "[Trae Command] 仅额度刷新失败: account_id={}, elapsed={}ms, error={}",
                        account_id,
                        started_at.elapsed().as_millis(),
                        err
                    ));
                }
            }
            return result;
        }
    }

    match trae_account::refresh_account_async(&account_id).await {
        Ok(account) => {
            let _ = crate::modules::tray::update_tray_menu(&app);
            logger::log_info(&format!(
                "[Trae Command] 刷新完成: account_id={}, email={}, elapsed={}ms",
                account.id,
                account.email,
                started_at.elapsed().as_millis()
            ));
            Ok(account)
        }
        Err(err) => {
            logger::log_warn(&format!(
                "[Trae Command] 刷新失败: account_id={}, elapsed={}ms, error={}",
                account_id,
                started_at.elapsed().as_millis(),
                err
            ));
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn refresh_all_trae_tokens(app: AppHandle) -> Result<i32, String> {
    let started_at = Instant::now();
    logger::log_info("[Trae Command] 批量刷新开始");

    let accounts = trae_account::list_accounts_checked()?;
    let protection_map = resolve_trae_refresh_protection_map(&accounts);
    let mut success_count = 0;

    for account in accounts {
        if let Some(storage_path) = protection_map.get(account.id.as_str()) {
            logger::log_info(&format!(
                "[Trae Command] 批量刷新命中运行中实例账号，改为仅额度刷新: account_id={}, storage_path={}",
                account.id,
                storage_path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "-".to_string())
            ));
            match trae_account::refresh_account_usage_only_async(
                account.id.as_str(),
                storage_path.as_deref(),
            )
            .await
            {
                Ok(_) => {
                    success_count += 1;
                }
                Err(err) => {
                    logger::log_warn(&format!(
                        "[Trae Command] 批量仅额度刷新失败: account_id={}, error={}",
                        account.id, err
                    ));
                }
            }
            continue;
        }

        match trae_account::refresh_account_async(account.id.as_str()).await {
            Ok(_) => {
                success_count += 1;
            }
            Err(err) => {
                logger::log_warn(&format!(
                    "[Trae Command] 批量刷新失败: account_id={}, error={}",
                    account.id, err
                ));
            }
        }
    }

    let _ = crate::modules::tray::update_tray_menu(&app);

    logger::log_info(&format!(
        "[Trae Command] 批量刷新完成: success={}, elapsed={}ms",
        success_count,
        started_at.elapsed().as_millis()
    ));
    Ok(success_count as i32)
}

#[tauri::command]
pub async fn refresh_trae_tokens_for_platform(
    app: AppHandle,
    platform_id: Option<String>,
) -> Result<i32, String> {
    let started_at = Instant::now();
    let platform = trae_account::TraePlatformKind::parse(platform_id.as_deref())?;
    logger::log_info(&format!(
        "[Trae Command] platform batch refresh start: platform={}",
        platform.provider_key()
    ));

    let results = trae_account::refresh_tokens_for_platform(platform).await?;
    let success_count = results.iter().filter(|(_, result)| result.is_ok()).count();
    for (account_id, result) in results {
        if let Err(err) = result {
            logger::log_warn(&format!(
                "[Trae Command] platform batch refresh failed: platform={}, account_id={}, error={}",
                platform.provider_key(),
                account_id,
                err
            ));
        }
    }

    let _ = crate::modules::tray::update_tray_menu(&app);

    logger::log_info(&format!(
        "[Trae Command] platform batch refresh done: platform={}, success={}, elapsed={}ms",
        platform.provider_key(),
        success_count,
        started_at.elapsed().as_millis()
    ));
    Ok(success_count as i32)
}

#[tauri::command]
pub fn add_trae_account_with_token(
    app: AppHandle,
    access_token: String,
) -> Result<TraeAccount, String> {
    let payload = crate::models::trae::TraeImportPayload {
        email: "unknown".to_string(),
        user_id: None,
        nickname: None,
        access_token,
        refresh_token: None,
        token_type: None,
        expires_at: None,
        plan_type: None,
        plan_reset_at: None,
        trae_auth_raw: None,
        trae_profile_raw: None,
        trae_entitlement_raw: None,
        trae_usage_raw: None,
        trae_server_raw: None,
        trae_usertag_raw: None,
        status: None,
        status_reason: None,
    };
    let account = trae_account::upsert_account(payload)?;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(account)
}

#[tauri::command]
pub async fn update_trae_account_tags(
    account_id: String,
    tags: Vec<String>,
) -> Result<TraeAccount, String> {
    trae_account::update_account_tags(&account_id, tags)
}

#[tauri::command]
pub fn get_trae_accounts_index_path() -> Result<String, String> {
    trae_account::accounts_index_path_string()
}

#[tauri::command]
pub async fn inject_trae_account(
    app: AppHandle,
    account_id: String,
    platform_id: Option<String>,
) -> Result<String, String> {
    switch_trae(app, account_id, platform_id, false).await
}

pub(crate) async fn switch_trae(
    app: AppHandle,
    account_id: String,
    platform_id: Option<String>,
    require_binding: bool,
) -> Result<String, String> {
    let platform = trae_account::TraePlatformKind::parse(platform_id.as_deref())?;
    let _ = (app, account_id, require_binding);
    Err(crate::modules::official_client_login::message(platform.display_name()))
}

// ============ 签到功能命令 ============

/// 获取 Trae 账号的今日签到状态
#[tauri::command]
pub async fn get_trae_checkin_status(
    account_id: String,
) -> Result<trae_account::CheckinStatusResult, String> {
    let device_id = trae_auto_checkin::ensure_device_id_persisted(account_id.clone()).await?;
    trae_account::get_trae_checkin_status(&account_id, &device_id).await
}

/// 领取 Trae 账号的今日签到积分
#[tauri::command]
pub async fn claim_trae_checkin(
    account_id: String,
) -> Result<trae_account::CheckinStatusResult, String> {
    let device_id = trae_auto_checkin::ensure_device_id_persisted(account_id.clone()).await?;
    trae_account::claim_trae_checkin(&account_id, &device_id).await
}

// ============ 自动签到命令 ============

#[tauri::command]
pub async fn get_trae_auto_checkin_config() -> Result<trae_auto_checkin::TraeAutoCheckinConfig, String> {
    tauri::async_runtime::spawn_blocking(trae_auto_checkin::get_config_checked)
        .await
        .map_err(|error| format!("自动签到配置任务失败: {error}"))?
}

#[tauri::command]
pub async fn migrate_trae_auto_checkin_config(
    legacy_config: trae_auto_checkin::TraeAutoCheckinConfig,
) -> Result<trae_auto_checkin::TraeAutoCheckinConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        trae_auto_checkin::migrate_config_if_missing(&legacy_config)
    })
    .await
    .map_err(|error| format!("自动签到配置任务失败: {error}"))?
}

#[tauri::command]
pub async fn save_trae_auto_checkin_config(
    config: trae_auto_checkin::TraeAutoCheckinConfig,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || trae_auto_checkin::save_config(&config))
        .await
        .map_err(|error| format!("自动签到配置任务失败: {error}"))?
}

#[tauri::command]
pub async fn get_trae_auto_checkin_logs(
    retry: Option<bool>,
) -> Result<
    crate::modules::wakeup_history_store::HistoryRead<
        crate::modules::trae_auto_checkin::TraeAutoCheckinLogRecord,
    >,
    String,
> {
    tauri::async_runtime::spawn_blocking(move || {
        trae_auto_checkin::get_logs_checked(retry.unwrap_or(false))
    })
    .await
    .map_err(|error| format!("签到历史任务失败: {error}"))?
}

#[tauri::command]
pub async fn clear_trae_auto_checkin_logs() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(trae_auto_checkin::clear_logs)
        .await
        .map_err(|error| format!("签到历史任务失败: {error}"))?
}

#[tauri::command]
pub async fn run_trae_auto_checkin_now(app: AppHandle, force: bool) -> Result<String, String> {
    trae_auto_checkin::run_trae_auto_checkin_cycle_if_needed(&app, force).await
}
