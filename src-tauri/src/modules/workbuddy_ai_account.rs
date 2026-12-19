use std::{
    collections::HashSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::models::workbuddy::WorkbuddyAccount;

use super::{atomic_write, secure_account_storage, workbuddy_account};

const PLATFORM: &str = "workbuddy_ai";
static SWITCH: Mutex<()> = Mutex::new(());
static WRITE: Mutex<()> = Mutex::new(());

// Refresh tokens can rotate server-side. A second request with the same
// account's old token must not race the first request.
static REFRESHING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

pub struct RefreshGuard(String);

impl RefreshGuard {
    pub fn acquire(id: &str) -> Result<Self, String> {
        let mut pending = REFRESHING.lock().map_err(|error| error.to_string())?;
        if !pending.insert(id.to_owned()) {
            return Err("WORKBUDDY_AI_REFRESH_IN_PROGRESS".into());
        }
        Ok(Self(id.to_owned()))
    }
}

impl Drop for RefreshGuard {
    fn drop(&mut self) {
        if let Ok(mut pending) = REFRESHING.lock() {
            pending.remove(&self.0);
        }
    }
}

fn directory() -> Result<PathBuf, String> {
    Ok(super::account::get_data_dir()?.join("workbuddy_ai_accounts"))
}

fn account_path(id: &str) -> Result<PathBuf, String> {
    let suffix = id
        .strip_prefix("workbuddy_ai_")
        .ok_or("WORKBUDDY_AI_INVALID_ID")?;
    if suffix.len() != 64 || !suffix.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("WORKBUDDY_AI_INVALID_ID".into());
    }
    Ok(directory()?.join(format!("{id}.json")))
}

pub(super) fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub fn load(id: &str) -> Result<WorkbuddyAccount, String> {
    let path = account_path(id)?;
    let content = read_optional(&path)?.ok_or("WORKBUDDY_AI_ACCOUNT_NOT_FOUND")?;
    secure_account_storage::deserialize_encrypted_snapshot(&content)
}

fn list_inner(tolerate_unreadable: bool) -> Result<Vec<WorkbuddyAccount>, String> {
    let entries = match fs::read_dir(directory()?) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut accounts = Vec::new();
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            if let Some(id) = path.file_stem().and_then(|id| id.to_str()) {
                match load(id) {
                    Ok(account) => accounts.push(account),
                    Err(error) if tolerate_unreadable => {
                        super::logger::log_warn(&format!(
                            "[WorkBuddy AI Checkin] 跳过无法读取的账号文件: id={}, error={}",
                            id, error
                        ));
                    }
                    Err(error) => return Err(error),
                }
            }
        }
    }
    accounts.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(accounts)
}

pub fn list() -> Result<Vec<WorkbuddyAccount>, String> {
    list_inner(false)
}

pub(crate) fn list_available() -> Result<Vec<WorkbuddyAccount>, String> {
    list_inner(true)
}

fn write(account: &WorkbuddyAccount) -> Result<(), String> {
    let path = account_path(&account.id)?;
    let content = secure_account_storage::serialize_account_file(PLATFORM, account)?;
    atomic_write::write_secret_string_atomic_if_changed(&path, &content).map(|_| ())
}

fn identity(session: &Value) -> Result<String, String> {
    let account = &session["account"];
    let uid = account["uid"]
        .as_str()
        .filter(|uid| !uid.trim().is_empty())
        .ok_or("WORKBUDDY_AI_MISSING_ACCOUNT_ID")?;
    let enterprise = account["enterpriseId"].as_str().filter(|id| !id.is_empty());
    let identity = serde_json::to_vec(&(uid, enterprise)).map_err(|error| error.to_string())?;
    Ok(format!("{PLATFORM}_{:x}", Sha256::digest(identity)))
}

pub fn store_session(session: Value) -> Result<WorkbuddyAccount, String> {
    store_session_inner(session, None)
}

pub fn store_refreshed_session(
    previous: &WorkbuddyAccount,
    session: Value,
) -> Result<WorkbuddyAccount, String> {
    store_session_inner(session, Some(previous))
}

fn store_session_inner(
    session: Value,
    refreshing: Option<&WorkbuddyAccount>,
) -> Result<WorkbuddyAccount, String> {
    let id = identity(&session)?;
    let token = session["auth"]["accessToken"]
        .as_str()
        .filter(|token| !token.trim().is_empty())
        .ok_or("WORKBUDDY_AI_MISSING_ACCESS_TOKEN")?
        .to_string();
    if !session["accounts"].is_array() || !session["allAccounts"].is_array() {
        return Err("WORKBUDDY_AI_INVALID_SESSION".into());
    }
    let payload = workbuddy_account::build_local_import_payload(token, Some(session), None);
    let _guard = WRITE.lock().map_err(|error| error.to_string())?;
    let path = account_path(&id)?;
    let previous = read_optional(&path)?
        .map(|content| {
            secure_account_storage::deserialize_encrypted_snapshot::<WorkbuddyAccount>(&content)
        })
        .transpose()?;
    if let Some(expected) = refreshing {
        if id != expected.id
            || !previous
                .as_ref()
                .is_some_and(|current| current.auth_raw == expected.auth_raw)
        {
            return Err("WORKBUDDY_AI_ACCOUNT_CHANGED".into());
        }
    }
    let now = chrono::Utc::now().timestamp();
    let mut account: WorkbuddyAccount = serde_json::from_value(serde_json::json!({
        "id": id,
        "email": payload.email,
        "access_token": payload.access_token,
        "created_at": previous.as_ref().map_or(now, |value| value.created_at),
        "last_used": now,
    }))
    .map_err(|error| error.to_string())?;
    account.uid = payload.uid;
    account.nickname = payload.nickname;
    account.enterprise_id = payload.enterprise_id;
    account.enterprise_name = payload.enterprise_name;
    account.refresh_token = payload.refresh_token;
    account.token_type = payload.token_type;
    account.expires_at = payload.expires_at;
    account.domain = payload.domain;
    account.plan_type = payload.profile_raw.as_ref().and_then(|raw| {
        raw["editionType"]
            .as_str()
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    });
    account.auth_raw = payload.auth_raw;
    account.profile_raw = payload.profile_raw;
    account.status = payload.status;
    if let Some(previous) = previous {
        account.tags = previous.tags;
        account.last_switched_at = previous.last_switched_at;
        account.quota_raw = previous.quota_raw;
        account.quota_query_last_error = previous.quota_query_last_error;
        account.quota_query_last_error_at = previous.quota_query_last_error_at;
        account.usage_updated_at = previous.usage_updated_at;
        account.last_checkin_time = previous.last_checkin_time;
        account.checkin_streak = previous.checkin_streak;
        account.checkin_rewards = previous.checkin_rewards;
    }
    write(&account)?;
    Ok(account)
}

pub fn update_quota(
    id: &str,
    access_token: &str,
    result: Result<Value, String>,
) -> Result<WorkbuddyAccount, String> {
    let _guard = WRITE.lock().map_err(|error| error.to_string())?;
    let mut account = load(id)?;
    if account.access_token != access_token {
        return Ok(account);
    }
    match result {
        Ok(value) => {
            account.quota_raw = Some(serde_json::json!({"userResource": value}));
            account.usage_updated_at = Some(chrono::Utc::now().timestamp_millis());
            account.quota_query_last_error = None;
            account.quota_query_last_error_at = None;
        }
        Err(error) => {
            account.quota_query_last_error = Some(error);
            account.quota_query_last_error_at = Some(chrono::Utc::now().timestamp_millis());
        }
    }
    write(&account)?;
    Ok(account)
}

pub fn update_tags(id: &str, tags: Vec<String>) -> Result<WorkbuddyAccount, String> {
    let _guard = WRITE.lock().map_err(|error| error.to_string())?;
    let mut account = load(id)?;
    account.tags = Some(tags);
    write(&account)?;
    Ok(account)
}

fn local_date(timestamp: i64) -> Option<chrono::NaiveDate> {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(timestamp, 0)
        .single()
        .map(|datetime| datetime.date_naive())
}

pub fn update_checkin_info(
    id: &str,
    last_checkin_time: Option<i64>,
    streak: Option<i32>,
    rewards: Option<Value>,
) -> Result<WorkbuddyAccount, String> {
    let _guard = WRITE.lock().map_err(|error| error.to_string())?;
    let mut account = load(id)?;
    apply_checkin_result(&mut account, last_checkin_time, streak, rewards);
    write(&account)?;
    Ok(account)
}

fn apply_checkin_result(
    account: &mut WorkbuddyAccount,
    last_checkin_time: Option<i64>,
    streak: Option<i32>,
    rewards: Option<Value>,
) {
    let previous_time = account.last_checkin_time;
    if let Some(time) = last_checkin_time {
        account.last_checkin_time = Some(time);
    }
    account.checkin_streak = streak.or_else(|| {
        inferred_streak(previous_time?, last_checkin_time?, account.checkin_streak)
    });
    if rewards.is_some() {
        account.checkin_rewards = rewards;
    }
}

pub fn delete(ids: Vec<String>) -> Result<(), String> {
    let paths = ids
        .iter()
        .map(|id| account_path(id))
        .collect::<Result<Vec<_>, _>>()?;
    let _guard = WRITE.lock().map_err(|error| error.to_string())?;
    for path in paths {
        atomic_write::remove_file_locked(&path)?;
    }
    Ok(())
}

pub fn import_json(content: &str) -> Result<Vec<WorkbuddyAccount>, String> {
    let value: Value = serde_json::from_str(content).map_err(|error| error.to_string())?;
    let items = match value {
        Value::Array(items) => items,
        item => vec![item],
    };
    let accounts = items
        .into_iter()
        .map(|value| {
            let account: WorkbuddyAccount =
                serde_json::from_value(value).map_err(|error| error.to_string())?;
            let session = account
                .auth_raw
                .as_ref()
                .ok_or("WORKBUDDY_AI_MISSING_SESSION")?;
            if identity(session)? != account.id
                || session["auth"]["accessToken"].as_str() != Some(account.access_token.as_str())
            {
                return Err("WORKBUDDY_AI_INVALID_BACKUP".into());
            }
            Ok(account)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let _guard = WRITE.lock().map_err(|error| error.to_string())?;
    for account in &accounts {
        write(account)?;
    }
    Ok(accounts)
}

pub fn current_id() -> Result<Option<String>, String> {
    let accounts = list()?;
    Ok(super::provider_current_state::resolve_existing_current_account_id(
        PLATFORM,
        accounts.iter().map(|account| account.id.as_str()),
    ))
}

pub(crate) const MISSING_APP_PATH: &str = "APP_PATH_NOT_FOUND:workbuddy_ai";
pub(crate) const SWITCHED_MISSING_APP_PATH: &str = "APP_PATH_MISSING_AFTER_SWITCH:workbuddy_ai";

pub(crate) fn executable_at(path: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let bundle = if path.is_dir() {
            path
        } else {
            path.ancestors().nth(3)?
        };
        let executable = bundle.join("Contents/MacOS/Electron");
        if !executable.is_file() || (path != bundle && path != executable) {
            return None;
        }
        let info = plist::Value::from_file(bundle.join("Contents/Info.plist"))
            .ok()?
            .into_dictionary()?;
        return (info.get("CFBundleIdentifier")?.as_string()? == "com.workbuddy.workbuddy-ai")
            .then_some(executable);
    }
    #[cfg(target_os = "windows")]
    {
        let executable = if path.is_dir() { path.join("WorkBuddyAI.exe") } else { path.to_owned() };
        return (executable.is_file() && executable.file_name()?.to_str()?.eq_ignore_ascii_case("WorkBuddyAI.exe"))
            .then_some(executable);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = path;
        None
    }
}

#[cfg(target_os = "windows")]
pub(super) const WINDOWS_LAUNCHER_PATHS: &[&str] = &[
    r"WorkBuddy AI\WorkBuddyAI.exe",
    r"workbuddy-ai\WorkBuddyAI.exe",
    r"WorkBuddyAI\WorkBuddyAI.exe",
];

#[cfg(target_os = "windows")]
fn launcher_under(root: PathBuf) -> Option<PathBuf> {
    WINDOWS_LAUNCHER_PATHS
        .iter()
        .find_map(|path| executable_at(&root.join(path)))
}

pub(crate) fn detect_executable() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let system = PathBuf::from("/Applications/WorkBuddy AI.app");
        let user = dirs::home_dir().map(|home| home.join("Applications/WorkBuddy AI.app"));
        return std::iter::once(system).chain(user).find_map(|path| executable_at(&path));
    }
    #[cfg(target_os = "windows")]
    {
        let local = std::env::var_os("LOCALAPPDATA").map(|path| PathBuf::from(path).join("Programs"));
        let system = ["ProgramFiles", "ProgramFiles(x86)"].into_iter().filter_map(std::env::var_os);
        return local
            .into_iter()
            .chain(system.map(PathBuf::from))
            .find_map(launcher_under);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    None
}

#[cfg(all(test, target_os = "windows"))]
#[test]
fn detects_workbuddy_ai_launcher_without_accepting_versioned_apps() {
    let root = tempfile::tempdir().unwrap();
    let install = root.path().join("WorkBuddyAI");
    let app = install.join("versions/5.12.5/WorkBuddyAI-app.exe");
    std::fs::create_dir_all(app.parent().unwrap()).unwrap();
    std::fs::write(&app, []).unwrap();
    assert_eq!(executable_at(&app), None);
    assert_eq!(launcher_under(root.path().to_owned()), None);

    let launcher = install.join("WorkBuddyAI.exe");
    std::fs::write(&launcher, []).unwrap();
    assert_eq!(launcher_under(root.path().to_owned()), Some(launcher.clone()));
    assert_eq!(executable_at(&install), Some(launcher));
}

pub(super) fn resolve_executable() -> Result<PathBuf, String> {
    let config = super::config::get_user_config();
    let path = config.workbuddy_ai_app_path.trim();
    if !path.is_empty() {
        return executable_at(Path::new(path)).ok_or_else(|| MISSING_APP_PATH.into());
    }
    detect_executable().ok_or_else(|| MISSING_APP_PATH.into())
}

pub fn launch_current() -> Result<(), String> {
    let _switch = SWITCH.try_lock().map_err(|_| "WORKBUDDY_AI_SWITCH_IN_PROGRESS")?;
    launch(&resolve_executable()?)
}

fn launch(executable: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let bundle = executable
            .ancestors()
            .nth(3)
            .ok_or("WORKBUDDY_AI_APP_NOT_FOUND")?;
        let status = Command::new("/usr/bin/open")
            .arg("-a")
            .arg(bundle)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| error.to_string())?;
        if !status.success() {
            return Err("WORKBUDDY_AI_LAUNCH_FAILED".into());
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new(executable)
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())?;
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = executable;
        return Err("WORKBUDDY_AI_APP_NOT_FOUND".into());
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn session(uid: &str, enterprise_id: Option<&str>, token: &str) -> Value {
        let account = json!({"uid": uid, "enterpriseId": enterprise_id, "nickname": "Fixture"});
        json!({
            "account": account,
            "accounts": [account],
            "allAccounts": [account],
            "auth": {"accessToken": token, "refreshToken": "fixture-refresh"},
        })
    }

    #[test]
    fn identity_is_stable_across_refresh_and_separates_tenants() {
        let personal = identity(&session("alice", None, "old")).unwrap();
        assert_eq!(
            personal,
            identity(&session("alice", Some(""), "new")).unwrap()
        );
        assert_ne!(
            personal,
            identity(&session("alice", Some("team"), "old")).unwrap()
        );
        assert_ne!(personal, identity(&session("bob", None, "old")).unwrap());
        assert!(account_path("workbuddy_domestic").is_err());
        assert!(account_path("workbuddy_ai_../domestic").is_err());
    }
}

fn inferred_streak(previous: i64, current: i64, count: Option<i32>) -> Option<i32> {
    match (local_date(current)? - local_date(previous)?).num_days() {
        0 => count,
        1 => count.map(|days| days.saturating_add(1)),
        _ => None,
    }
}

#[test]
fn checkin_does_not_invent_a_streak_after_a_gap() {
    let now = 1704110400;
    let mut account: WorkbuddyAccount = serde_json::from_value(serde_json::json!({
        "id": "fixture", "email": "a@example.org", "access_token": "new",
        "created_at": now, "last_used": now,
    })).unwrap();
    let reward = serde_json::json!({"credit": 5});
    apply_checkin_result(&mut account, Some(now), Some(5), Some(reward.clone()));
    assert_eq!(account.checkin_rewards, Some(reward));
    assert_eq!(account.last_checkin_time, Some(now));
    assert_eq!(account.checkin_streak, Some(5));
    assert_eq!(account.access_token, "new");
    apply_checkin_result(&mut account, Some(now+172800), None, None);
    assert_eq!(account.checkin_streak, None);
    assert_eq!(inferred_streak(now, now, Some(5)), Some(5));
    assert_eq!(inferred_streak(now, now+86400, Some(5)), Some(6));
    assert_eq!(inferred_streak(now, now+172800, Some(5)), None);
    assert_eq!(inferred_streak(now, now+86400, None), None);
}
