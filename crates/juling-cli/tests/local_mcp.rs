use std::process::Stdio;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::time::timeout;
use tokio_tungstenite::{accept_async, tungstenite::Message};

use juling_core::modules::automation_protocol::{
    PELICAN_TESTS_FEATURE, REQUEST_TYPE, RESPONSE_TYPE, VERSION,
};

const CLI: &str = env!("CARGO_BIN_EXE_juling-cli");
const TEST_TOKEN: &str = "test-only-local-automation-token";

struct Session {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Session {
    async fn start(directory: &std::path::Path) -> Self {
        let mut process = Command::new(CLI)
            .env_remove("JULING_TOOLS_TEST_DATA_DIR")
            .env_remove("JULING_TEST_DATA_DIR")
            .kill_on_drop(true)
            .arg("mcp")
            .env("JULING_TOOLS_DATA_DIR", directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = process.stdin.take().unwrap();
        let output = BufReader::new(process.stdout.take().unwrap());
        let mut session = Self {
            process,
            input,
            output,
            id: 0,
        };
        let initialize = session
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": { "name": "juling-local-test", "version": "1.0.0" }
                }),
            )
            .await;
        assert_eq!(initialize["protocolVersion"], "2025-11-25");
        assert_eq!(initialize["serverInfo"]["name"], "juling");
        session
            .send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;
        session
    }

    async fn send(&mut self, data: Value) {
        let line = format!("{data}\n");
        self.input.write_all(line.as_bytes()).await.unwrap();
        self.input.flush().await.unwrap();
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": self.id, "method": method, "params": params }))
            .await;
        let mut line = String::new();
        timeout(Duration::from_secs(10), self.output.read_line(&mut line))
            .await
            .unwrap()
            .unwrap();
        assert!(!line.contains(TEST_TOKEN));
        let response: Value =
            serde_json::from_str(&line).expect("stdout is exclusively MCP JSON-RPC");
        assert_eq!(response["id"], self.id);
        assert!(response["error"].is_null(), "{response}");
        response["result"].clone()
    }

    async fn call(&mut self, name: &str, arguments: Value) -> Value {
        self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
        .await
    }

    async fn close(self) {
        drop(self.input);
        let mut process = self.process;
        assert!(timeout(Duration::from_secs(10), process.wait())
            .await
            .unwrap()
            .unwrap()
            .success());
    }
}

async fn serve_operation(listener: &TcpListener, expected: &Value, data: Value) {
    let (tcp, _) = listener.accept().await.unwrap();
    let mut socket = accept_async(tcp).await.unwrap();
    let message = socket.next().await.unwrap().unwrap().into_text().unwrap();
    let message: Value = serde_json::from_str(&message).unwrap();
    assert_eq!(message["type"], REQUEST_TYPE);
    let request = &message["payload"];
    assert_eq!(request["authToken"], TEST_TOKEN);
    assert_eq!(&request["command"], expected);
    socket
        .send(Message::Text(
            json!({
                "type": RESPONSE_TYPE,
                "payload": {
                    "requestId": request["requestId"],
                    "version": VERSION,
                    "status": "ok",
                    "data": data,
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
}

#[tokio::test]
async fn cli_pelican_commands_send_the_expected_operations() {
    let data = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    std::fs::write(
        data.path().join("server.json"),
        json!({
            "ws_port": listener.local_addr().unwrap().port(),
            "auth_token": TEST_TOKEN,
            "automation_version": VERSION,
            "automation_features": [PELICAN_TESTS_FEATURE],
        })
        .to_string(),
    )
    .unwrap();
    let desktop = tokio::spawn(async move {
        serve_operation(
            &listener,
            &json!({
                "operation": "codex_pelican_start",
                "accountIds": ["account-1", "account-2"],
                "prompt": "Test prompt",
                "model": "gpt-6.3-astra",
                "effort": "low",
                "concurrency": 2,
            }),
            json!({ "id": "batch-1", "status": "running", "items": [] }),
        )
        .await;
        serve_operation(
            &listener,
            &json!({ "operation": "codex_pelican_active" }),
            json!({ "id": "batch-1", "status": "running", "items": [] }),
        )
        .await;
        serve_operation(
            &listener,
            &json!({ "operation": "codex_pelican_get", "batchId": "batch-1" }),
            json!({ "id": "batch-1", "status": "completed", "items": [] }),
        )
        .await;
        serve_operation(
            &listener,
            &json!({ "operation": "codex_pelican_history", "offset": 3, "limit": 2 }),
            json!({ "items": [{ "id": "batch-1" }], "hasMore": false }),
        )
        .await;
        serve_operation(
            &listener,
            &json!({ "operation": "codex_pelican_cancel", "batchId": "batch-1" }),
            json!({ "id": "batch-1", "status": "cancelled", "items": [] }),
        )
        .await;
    });

    let run = |args: &'static [&'static str]| {
        let data_path = data.path().to_owned();
        async move {
            let output = Command::new(CLI)
                .env_remove("JULING_TOOLS_TEST_DATA_DIR")
                .env_remove("JULING_TEST_DATA_DIR")
                .kill_on_drop(true)
                .args(args)
                .env("JULING_TOOLS_DATA_DIR", data_path)
                .output()
                .await
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        }
    };
    let started = run(&[
        "pelican",
        "start",
        "account-1",
        "account-2",
        "--prompt",
        "Test prompt",
        "--model",
        "gpt-6.3-astra",
        "--effort",
        "low",
        "--concurrency",
        "2",
        "--json",
    ])
    .await;
    assert_eq!(started["id"], "batch-1");
    let active = run(&["pelican", "active", "--json"]).await;
    assert_eq!(active["status"], "running");
    let batch = run(&["pelican", "get", "batch-1", "--json"]).await;
    assert_eq!(batch["status"], "completed");
    let history = run(&[
        "pelican", "history", "--offset", "3", "--limit", "2", "--json",
    ])
    .await;
    assert_eq!(history["items"][0]["id"], "batch-1");
    let cancelled = run(&["pelican", "cancel", "batch-1", "--json"]).await;
    assert_eq!(cancelled["status"], "cancelled");
    desktop.await.unwrap();
}

#[tokio::test]
async fn old_desktop_rejects_pelican_commands_before_sending_any_request() {
    let data = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    std::fs::write(
        data.path().join("server.json"),
        json!({
            "ws_port": listener.local_addr().unwrap().port(),
            "auth_token": TEST_TOKEN,
            "automation_version": VERSION,
        })
        .to_string(),
    )
    .unwrap();
    let output = Command::new(CLI)
        .env_remove("JULING_TOOLS_TEST_DATA_DIR")
        .env_remove("JULING_TEST_DATA_DIR")
        .kill_on_drop(true)
        .args(["pelican", "active", "--json"])
        .env("JULING_TOOLS_DATA_DIR", data.path())
        .output()
        .await
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported_host_feature"));
    assert!(timeout(Duration::from_millis(50), listener.accept())
        .await
        .is_err());
}

#[tokio::test]
async fn mcp_exposes_only_test_tools_and_reuses_desktop_authorization() {
    let data = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    std::fs::write(
        data.path().join("server.json"),
        json!({
            "ws_port": listener.local_addr().unwrap().port(),
            "auth_token": TEST_TOKEN,
            "automation_version": VERSION,
            "automation_features": [PELICAN_TESTS_FEATURE],
        })
        .to_string(),
    )
    .unwrap();
    let desktop = tokio::spawn(async move {
        let operations = [
            (
                json!({ "operation": "codex_pelican_start", "accountIds": ["account-1"], "prompt": "Test prompt", "model": "gpt-6.3-astra", "effort": "low", "concurrency": 3 }),
                json!({ "id": "batch-1", "status": "running", "items": [] }),
            ),
            (
                json!({ "operation": "codex_pelican_active" }),
                json!({ "id": "batch-1", "status": "running", "items": [] }),
            ),
            (
                json!({ "operation": "codex_pelican_get", "batchId": "batch-1" }),
                json!({ "id": "batch-1", "status": "completed", "items": [] }),
            ),
            (
                json!({ "operation": "codex_pelican_history", "offset": 0, "limit": 5 }),
                json!({ "items": [{ "id": "batch-1" }], "hasMore": false }),
            ),
            (
                json!({ "operation": "codex_pelican_cancel", "batchId": "batch-1" }),
                json!({ "id": "batch-1", "status": "cancelled", "items": [] }),
            ),
        ];
        for (expected, reply) in operations {
            serve_operation(&listener, &expected, reply).await;
        }
    });
    let mut mcp = Session::start(data.path()).await;
    let tools = mcp.request("tools/list", json!({})).await;
    let tools = tools["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 5);
    let start = tools
        .iter()
        .find(|t| t["name"] == "start_pelican_test")
        .unwrap();
    assert_eq!(start["annotations"]["readOnlyHint"], false);
    assert!(start["description"].as_str().unwrap().contains("quota"));
    let started = mcp
        .call(
            "start_pelican_test",
            json!({
                "accountIds": ["account-1"],
                "prompt": "Test prompt",
                "model": "gpt-6.3-astra",
                "effort": "low",
            }),
        )
        .await;
    assert_eq!(started["structuredContent"]["id"], "batch-1");
    let active = mcp.call("get_active_pelican_test", json!({})).await;
    assert_eq!(active["structuredContent"]["id"], "batch-1");
    let batch = mcp
        .call("get_pelican_test", json!({ "batchId": "batch-1" }))
        .await;
    assert_eq!(batch["structuredContent"]["status"], "completed");
    let history = mcp
        .call("list_pelican_tests", json!({ "offset": 0, "limit": 5 }))
        .await;
    assert_eq!(history["structuredContent"]["items"][0]["id"], "batch-1");
    let cancelled = mcp
        .call("cancel_pelican_test", json!({ "batchId": "batch-1" }))
        .await;
    assert_eq!(cancelled["structuredContent"]["status"], "cancelled");
    desktop.await.unwrap();
    mcp.close().await;
}

#[tokio::test]
async fn mcp_disconnected_desktop_does_not_return_private_paths() {
    let data = tempfile::tempdir().unwrap();
    let mut mcp = Session::start(data.path()).await;
    let failure = mcp.call("get_active_pelican_test", json!({})).await;
    assert_eq!(failure["isError"], true);
    assert_eq!(failure["structuredContent"]["code"], "desktop_unavailable");
    assert!(!failure
        .to_string()
        .contains(data.path().file_name().unwrap().to_str().unwrap()));
    mcp.close().await;
}
