//! Opt-in integration test for the standalone Windows client (no installed client needed).
//! The only executable launched as the client is compiled from the small fixture below.
use super::*;

const CLIENT: &str = r###"
#![windows_subsystem="windows"]
// Isolated, inert desktop-process fixture. Only records known synthetic values from this test.
fn run() -> Result<(),Box<dyn std::error::Error>> {
    use std::{env,path::PathBuf,fs::OpenOptions,io::Write};
    let root=PathBuf::from(env::var_os("JULING_ISOLATED_EXE_PROBE").ok_or("no test directory")?);
    if !root.file_name().and_then(|s|s.to_str()).unwrap_or("").starts_with("exe-test-") {return Err("forbidden root".into())}
    let here=env::current_exe()?.canonicalize()?;
    if !here.starts_with(root.canonicalize()?) || here.file_name().and_then(|s|s.to_str())!=Some("ChatGPT.exe"){return Err("unexpected fixture path".into())}
    let args:Vec<String>=env::args().skip(1).collect();
    let mode=match args.first().map(|s|s.as_str()) {
        Some("--juling-test-default")=>"default", Some("--juling-test-managed")=>"managed",
        Some("--juling-test-proxy-default")=>"proxy-default", Some("--juling-test-proxy-managed")=>"proxy-managed", _=>return Err("unexpected arguments".into())
    };
    let test_arg="--juling-fixture=中文 窗口 ' A";
    let expected_home=root.join(format!("{} home 独立",mode));
    if env::var_os("CODEX_HOME").map(PathBuf::from).as_ref()!=Some(&expected_home) {return Err("unexpected home".into())}
    if env::var_os("CODEX_CLI_PATH").is_some() || env::var_os("JULING_CODEX_DESKTOP_CLI_PATH").is_some() {return Err("CLI leak".into())}
    if args.get(1).map(|s|s.as_str())!=Some(test_arg) {return Err("argument encoding".into())}
    let user_data=env::var_os("CODEX_ELECTRON_USER_DATA_PATH").map(PathBuf::from);
    if mode.starts_with("proxy-") && (env::var("NODE_USE_ENV_PROXY")? != "0" || env::var("HTTP_PROXY")? != "socks5h://127.0.0.1:17241" || env::var("HTTPS_PROXY")? != "http://127.0.0.1:17241") {return Err("incorrect managed proxy environment".into())}
    if mode.ends_with("managed") {
        let expected=root.join("隔离 profile ' B");
        if user_data.as_ref()!=Some(&expected)||args.len()!=3||args[2]!=format!("--user-data-dir={}",expected.display()) {return Err("profile mismatch".into())}
    } else if user_data.is_some() || args.len()!=2 {return Err("old setting retained".into())}
    let pid=std::process::id();
    let record=root.join(format!("{}-{}.started",mode,pid));
    let mut file=OpenOptions::new().write(true).create_new(true).open(&record)?;
    writeln!(file,"{mode} {pid} verified")?;
    file.sync_all()?;
    drop(file);
    for _ in 0..250 {
        if root.join(format!("{}.confirmed",mode)).is_file() { break }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let mut file=OpenOptions::new().write(true).create_new(true).open(root.join(format!("{}-{}.ended",mode,pid)))?;
    writeln!(file,"{mode} {pid} complete")?;
    Ok(())
}
fn main() { if run().is_err() { std::process::exit(7); } }
"###;

#[test]
#[ignore = "Windows local package registration and a synthetic standalone process, run in isolation"]
fn juling_standalone_default_and_managed_dispatch() {
    use std::{ffi::OsString, fs, time::Instant};
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::Builder::new()
        .prefix("exe-test-")
        .tempdir()
        .unwrap();
    let root = dir.path();
    let source = root.join("fixture.rs");
    let fixture = root.join("fixture.exe");
    fs::write(&source, CLIENT).unwrap();
    let compiled = std::process::Command::new("rustc")
        .args(["--edition=2021", "-C", "target-feature=+crt-static"])
        .arg(&source)
        .arg("-o")
        .arg(&fixture)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    struct Restore(Vec<(&'static str, Option<OsString>)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            for (name, value) in self.0.drain(..) {
                if let Some(value) = value {
                    std::env::set_var(name, value)
                } else {
                    std::env::remove_var(name)
                }
            }
        }
    }
    let _restore = Restore(
        [
            "JULING_ISOLATED_EXE_PROBE",
            "JULING_TOOLS_TEST_DATA_DIR",
            "JULING_CODEX_DESKTOP_CLI_PATH",
            "CODEX_CLI_PATH",
        ]
        .into_iter()
        .map(|name| (name, std::env::var_os(name)))
        .collect(),
    );
    std::env::set_var("JULING_ISOLATED_EXE_PROBE", root);
    std::env::set_var("JULING_TOOLS_TEST_DATA_DIR", root.join("scratch-data"));
    std::env::remove_var("JULING_CODEX_DESKTOP_CLI_PATH");
    std::env::set_var("CODEX_CLI_PATH", "not-a-real-cli");
    assert_eq!(
        crate::modules::account::get_data_dir().unwrap(),
        root.join("scratch-data")
    );
    let mut confirmed = Vec::new();
    let missing = root.join("does not exist").join("ChatGPT.exe");
    assert!(!is_usable_codex_windows_gui_path(&missing));
    assert!(
        matches!(try_windows_codex_default_path(&missing,None,&HashSet::new(),&[],true,&CodexLaunchProxy::Direct,None),Err(CodexDefaultLaunchFailure::NotStarted(ref e)) if e==&app_path_missing_error("codex"))
    );
    for (mode, dir) in [
        ("default", "独立安装包"),
        ("managed", "Juling's sample 独立版"),
        ("proxy-default", "独立安装包 · 托管"),
        ("proxy-managed", "Juling's sample 多开托管"),
    ] {
        let gui = root.join(dir).join("ChatGPT.exe");
        fs::create_dir_all(gui.parent().unwrap()).unwrap();
        fs::copy(&fixture, &gui).unwrap();
        assert!(gui
            .canonicalize()
            .unwrap()
            .starts_with(root.canonicalize().unwrap()));
        assert_eq!(fs::read(&fixture).unwrap(), fs::read(&gui).unwrap());
        assert!(is_usable_codex_windows_gui_path(&gui));
        assert!(!is_windowsapps_launch_path(&gui));
        assert!(codex_package_hint_from_path(&gui).is_none());
        let reg = prepare_codex_package_launch(&gui).unwrap();
        assert!(reg.is_none());
        assert_eq!(
            codex_managed_launch_route(&gui, reg.as_ref()).unwrap(),
            CodexManagedLaunchRoute::DirectExe
        );
        let args = vec![
            format!("--juling-test-{mode}"),
            "--user-data-dir=must-not-use".to_string(),
            "--juling-fixture=中文 窗口 ' A".to_string(),
            "--user-data-dir".to_string(),
            "stale-profile".to_string(),
        ];
        let home = root.join(format!("{} home 独立", mode));
        let app = root.join("隔离 profile ' B");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&app).unwrap();
        let now = Instant::now();
        let proxy = if mode.starts_with("proxy-") { CodexLaunchProxy::Managed(17241) } else { CodexLaunchProxy::Direct };
        let pid = if mode.ends_with("default") {
            let (id, used) = launch_codex_default_with_path_fallback(
                Some(gui.clone()),
                || -> Vec<PathBuf> { panic!("no automatic rediscovery allowed") },
                |p| {
                    assert_eq!(p, &gui);
                    try_windows_codex_default_path(
                        p,
                        Some(home.to_str().unwrap()),
                        &HashSet::new(),
                        &args,
                        true,
                        &proxy,
                        None,
                    )
                },
            )
            .unwrap();
            assert_eq!(used, gui);
            id
        } else {
            let extra = proxy.windows_desktop_env().into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Vec<_>>();
            launch_windows_codex_managed_instance(&gui, home.to_str().unwrap(), &app, &args, &extra)
                .unwrap()
        };
        let dispatched = now.elapsed().as_millis();
        assert_eq!(
            fs::read_to_string(root.join(format!("{mode}-{pid}.started")))
                .unwrap()
                .trim(),
            format!("{mode} {pid} verified")
        );
        fs::write(root.join(format!("{mode}.confirmed")), b"ok").unwrap();
        let end = root.join(format!("{mode}-{pid}.ended"));
        for _ in 0..80 {
            if end.is_file() && !is_pid_running(pid) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert_eq!(
            fs::read_to_string(&end).unwrap().trim(),
            format!("{mode} {pid} complete")
        );
        assert!(!is_pid_running(pid));
        assert!(!confirmed.contains(&pid));
        confirmed.push(pid);
        println!("{} direct dispatch ok, {} ms with registration, isolated environment and arguments verified",mode,dispatched);
    }
    let started = fs::read_dir(&root)
        .unwrap()
        .flatten()
        .filter(|r| r.path().extension().and_then(|s| s.to_str()) == Some("started"))
        .count();
    assert_eq!(started, 4);
}
