pub(crate) fn message(client: &str) -> String {
    format!("请打开 {client} 官方客户端，在账号菜单中登录或切换账号。")
}

pub(crate) fn check_binding(client: &str, account_id: Option<&str>) -> Result<(), String> {
    match account_id.map(str::trim) {
        None | Some("") => Ok(()),
        Some(_) => Err(message(client)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_import_bound_instance_requires_official_login() {
        for client in ["WorkBuddy", "WorkBuddy 国际版", "CodeBuddy", "CodeBuddy CN", "VS Code（GitHub Copilot）", "Windsurf", "Qoder", "Trae", "Trae CN"] {
            assert_eq!(check_binding(client, Some("selected")), Err(message(client)));
            assert!(check_binding(client, None).is_ok());
            assert!(check_binding(client, Some(" ")).is_ok());
        }
    }
}
