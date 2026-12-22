//! Drives the real binary over stdio with empty XDG directories, so nothing reaches Telegram.

use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    _home: tempfile::TempDir,
}

fn command(home: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tg-mcp"));
    for var in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "HOME"] {
        command.env(var, home);
    }
    command
}

impl Server {
    fn start() -> Self {
        let home = tempfile::tempdir().unwrap();
        let mut child =
            command(home.path()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut server = Self {
            stdin: child.stdin.take().unwrap(),
            stdout: BufReader::new(child.stdout.take().unwrap()),
            child,
            _home: home,
        };
        let init = server.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "test", "version": "0"}}),
        );
        assert_eq!(init["result"]["serverInfo"]["name"], "tg-mcp", "{init}");
        server.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        server
    }

    fn send(&mut self, message: Value) {
        writeln!(self.stdin, "{message}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}));
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line:?}"))
    }

    fn tool_error(&mut self, name: &str, arguments: Value) -> String {
        let reply = self.request("tools/call", json!({"name": name, "arguments": arguments}));
        assert_eq!(reply["result"]["isError"], true, "{reply}");
        reply["result"]["content"][0]["text"].as_str().unwrap().to_owned()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn lists_exactly_four_tools() {
    let reply = Server::start().request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let mut names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, ["get_media", "list_chats", "read_messages", "search_messages"]);
    for tool in tools {
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{tool}");
    }
}

#[test]
fn starts_without_config() {
    let error = Server::start().tool_error("list_chats", json!({}));
    assert!(error.contains("my.telegram.org"), "{error}");
}

#[test]
fn bad_arguments_are_tool_errors() {
    let mut server = Server::start();
    let error = server.tool_error("read_messages", json!({"chat": "me", "since": "yesterday"}));
    assert!(error.contains("2026-12-22"), "{error}");
    let error = server.tool_error("read_messages", json!({"chat": " "}));
    assert!(error.contains("specify a chat"), "{error}");
    let error = server.tool_error("search_messages", json!({"query": "  "}));
    assert!(error.contains("query"), "{error}");
    let tools = server.request("tools/list", json!({}));
    assert!(tools["result"]["tools"].is_array(), "{tools}");
}

#[test]
fn login_needs_terminal() {
    let home = tempfile::tempdir().unwrap();
    let out = command(home.path()).arg("login").stdin(Stdio::null()).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("terminal"));
    assert!(out.stdout.is_empty());
}

#[test]
#[ignore = "meaningful only for the release build"]
fn idle_memory_under_10mb() {
    let mut server = Server::start();
    server.request("tools/list", json!({}));
    let status = std::fs::read_to_string(format!("/proc/{}/status", server.child.id())).unwrap();
    let peak = status.lines().find(|l| l.starts_with("VmHWM")).unwrap();
    let kb: u64 = peak.split_whitespace().nth(1).unwrap().parse().unwrap();
    println!("idle peak: {kb} kB");
    assert!(kb < 10_240, "{kb} kB");
}
