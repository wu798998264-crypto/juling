//! Client credential stores are owned by their respective applications.

use std::path::Path;

pub fn read_codebuddy_secret_storage_value(
    _extension_id: &str,
    _key: &str,
    _user_data_dir: Option<&str>,
) -> Result<Option<String>, String> {
    Err("请打开 CodeBuddy 官方客户端，在账号菜单中登录或切换账号。".into())
}

pub fn read_codebuddy_cn_secret_storage_value(
    _extension_id: &str,
    _key: &str,
    _user_data_dir: Option<&str>,
) -> Result<Option<String>, String> {
    Err("请打开 CodeBuddy CN 官方客户端，在账号菜单中登录或切换账号。".into())
}

pub fn read_github_auth_sessions(
    _user_data_dir: Option<&str>,
) -> Result<Option<Vec<serde_json::Value>>, String> {
    Err("请打开 VS Code（GitHub Copilot） 官方客户端，在账号菜单中登录或切换账号。".into())
}

pub(crate) fn read_qoder_secret_snapshot<const N: usize>(
    _db_path: &Path,
    _keys: [&str; N],
) -> Result<[Option<String>; N], String> {
    Err("请打开 Qoder 官方客户端，在账号菜单中登录或切换账号。".into())
}

pub fn inject_secret_to_state_db_for_codebuddy(
    _db_path: &std::path::Path,
    _db_key: &str,
    _plaintext: &str,
) -> Result<(), String> {
    Err("请打开 CodeBuddy 官方客户端，在账号菜单中登录或切换账号。".into())
}

pub fn inject_secret_to_state_db_for_codebuddy_cn(
    _db_path: &std::path::Path,
    _db_key: &str,
    _plaintext: &str,
) -> Result<(), String> {
    Err("请打开 CodeBuddy CN 官方客户端，在账号菜单中登录或切换账号。".into())
}

pub(crate) fn qoder_storage_ready(_data_root: &Path) -> Result<bool, String> {
    Err("请打开 Qoder 官方客户端，在账号菜单中登录或切换账号。".into())
}

pub fn inject_qoder_secret_snapshot(
    _db_path: &Path,
    _entries: &[(&str, &str)],
) -> Result<(), String> {
    Err("请打开 Qoder 官方客户端，在账号菜单中登录或切换账号。".into())
}
