use crate::models;
use crate::modules;
use tauri::AppHandle;

async fn refresh_account_quota_after_login(account: models::Account) -> models::Account {
    let mut refreshing_account = account;
    let account_id = refreshing_account.id.clone();

    match modules::fetch_quota_with_fresh_token(&mut refreshing_account, true).await {
        Ok(quota) => {
            if let Err(e) = modules::update_account_quota(&refreshing_account, quota) {
                modules::logger::log_warn(&format!(
                    "OAuth 登录后自动刷新配额写回失败: account_id={}, error={}",
                    account_id, e
                ));
                return refreshing_account;
            }

            match modules::load_account(&account_id) {
                Ok(updated) => updated,
                Err(e) => {
                    modules::logger::log_warn(&format!(
                        "OAuth 登录后自动刷新配额后读取账号失败: account_id={}, error={}",
                        account_id, e
                    ));
                    refreshing_account
                }
            }
        }
        Err(e) => {
            modules::logger::log_warn(&format!(
                "OAuth 登录后自动刷新配额失败: account_id={}, error={}",
                account_id, e
            ));
            refreshing_account
        }
    }
}

async fn save_oauth_account(
    token_res: modules::oauth::TokenResponse,
    details: modules::account::AccountNoteUpdate,
    target_account_id: Option<String>,
) -> Result<models::Account, String> {
    let refresh_token = token_res.refresh_token.ok_or_else(|| {
        let msg = "未获取到刷新令牌，请在 Google 账号权限中撤销聚灵的旧授权后重试。".to_string();
        modules::logger::log_error(&msg);
        msg
    })?;

    modules::logger::log_info("获取用户信息...");
    let user_info = modules::oauth::get_user_info(&token_res.access_token)
        .await
        .map_err(|e| {
            modules::logger::log_error(&format!("获取用户信息失败: {}", e));
            e
        })?;

    let token_data = models::TokenData::new(
        token_res.access_token,
        refresh_token,
        token_res.expires_in,
        Some(user_info.email.clone()),
        None,
        user_info.id.clone(),
    )
    .with_oauth_metadata(token_res.oauth_client_key, token_res.id_token);

    let mut account = modules::account::upsert_account_for_oauth(
        user_info.email.clone(),
        user_info.get_display_name(),
        token_data,
        target_account_id.as_deref(),
    )
    .map_err(|e| {
        modules::logger::log_error(&format!("保存账号失败: {}", e));
        e
    })?;

    if target_account_id.is_none() {
        modules::account::apply_account_note_after_oauth(&mut account, details)?;
    }
    modules::websocket::broadcast_data_changed("oauth_login");
    Ok(account)
}

#[tauri::command]
pub async fn start_oauth_login(
    app_handle: AppHandle,
    flow_id: uuid::Uuid,
    note: Option<String>,
    two_factor_secret: Option<String>,
    account_password: Option<String>,
    phone_number: Option<String>,
    mail_url: Option<String>,
    aux_email: Option<String>,
    target_account_id: Option<String>,
) -> Result<models::Account, String> {
    let (callback, redirect_uri) =
        modules::oauth_server::authorize(app_handle, flow_id, target_account_id.as_deref(), true)
            .await?;
    let details = modules::account::AccountNoteUpdate {
        note,
        two_factor_secret,
        account_password,
        phone_number,
        mail_url,
        aux_email,
    };
    let account = callback
        .exchange_and_save(&redirect_uri, |token| {
            save_oauth_account(token, details, target_account_id)
        })
        .await?;
    Ok(refresh_account_quota_after_login(account).await)
}

#[tauri::command]
pub async fn complete_oauth_login(
    app_handle: AppHandle,
    flow_id: uuid::Uuid,
    note: Option<String>,
    two_factor_secret: Option<String>,
    account_password: Option<String>,
    phone_number: Option<String>,
    mail_url: Option<String>,
    aux_email: Option<String>,
    target_account_id: Option<String>,
) -> Result<models::Account, String> {
    let (callback, redirect_uri) =
        modules::oauth_server::authorize(app_handle, flow_id, target_account_id.as_deref(), false)
            .await?;
    let details = modules::account::AccountNoteUpdate {
        note,
        two_factor_secret,
        account_password,
        phone_number,
        mail_url,
        aux_email,
    };
    let account = callback
        .exchange_and_save(&redirect_uri, |token| {
            save_oauth_account(token, details, target_account_id)
        })
        .await?;
    Ok(refresh_account_quota_after_login(account).await)
}

#[tauri::command]
pub async fn prepare_oauth_url(
    app_handle: AppHandle,
    flow_id: uuid::Uuid,
    target_account_id: Option<String>,
) -> Result<String, String> {
    modules::oauth_server::prepare_oauth_url(app_handle, flow_id, target_account_id.as_deref())
        .await
}

#[tauri::command]
pub async fn submit_oauth_callback_url(
    app_handle: AppHandle,
    flow_id: uuid::Uuid,
    callback_url: String,
) -> Result<(), String> {
    modules::oauth_server::submit_oauth_callback_url(app_handle, flow_id, callback_url.as_str())
        .await
}

#[tauri::command]
pub async fn cancel_oauth_login(flow_id: uuid::Uuid) -> Result<(), String> {
    modules::oauth_server::cancel_oauth_flow(flow_id);
    Ok(())
}
