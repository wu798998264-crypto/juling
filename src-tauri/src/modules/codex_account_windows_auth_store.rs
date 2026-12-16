// Detect and clean up storage left by Juling's temporary login sessions.
#[cfg(target_os = "windows")]
mod windows_auth_store {
    use super::*;

    fn entry(base_dir: &Path, service: &str, prefix: &str) -> Result<keyring::Entry, String> {
        let canonical = fs::canonicalize(base_dir).unwrap_or_else(|_| base_dir.to_path_buf());
        let digest = format!(
            "{:x}",
            Sha256::digest(canonical.to_string_lossy().as_bytes())
        );
        keyring::Entry::new(service, &format!("{prefix}|{}", &digest[..16]))
            .map_err(|_| "CODEX_AUTH_KEYRING_UNAVAILABLE".to_string())
    }

    pub(super) fn credentials_present(base_dir: &Path) -> bool {
        // Preserve a keyring-backed session for recovery without opening the vault.
        base_dir.join("secrets/codex_auth.age").is_file() ||
            matches!(codex_auth_credentials_store_mode(base_dir),
                CodexAuthCredentialsStoreMode::Keyring | CodexAuthCredentialsStoreMode::Auto)
    }

    pub(super) fn delete(base_dir: &Path) -> Result<bool, String> {
        // Keep shared MCP keys unless the entire owned temporary login profile is
        // being removed. The caller retains the directory if key cleanup fails.
        let removed = match entry(base_dir, "Codex Auth", "cli")?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(_) => Err("CODEX_AUTH_KEYRING_DELETE_FAILED".to_string()),
        }?;
        if base_dir.join(".juling-temp-login.json").is_file()
            || (!base_dir.join("secrets/local.age").exists()
                && !base_dir.join("secrets/mcp_oauth.age").exists())
        {
            match entry(base_dir, "codex", "secrets")?.delete_credential() {
                Ok(()) => return Ok(true),
                Err(keyring::Error::NoEntry) => {}
                Err(_) => return Err("CODEX_AUTH_KEYRING_DELETE_FAILED".to_string()),
            }
        }
        Ok(removed)
    }

}
