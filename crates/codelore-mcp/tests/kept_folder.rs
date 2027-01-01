//! `codelore-mcp` itself, started in a folder kept from coding agents: what an
//! agent hears over the protocol, where the name of the tool decides.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Bridge {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    asked: u64,
}

impl Bridge {
    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let id = self.asked;
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        writeln!(self.input, "{message}").unwrap();
        loop {
            let mut line = String::new();
            assert_ne!(self.output.read_line(&mut line).unwrap(), 0, "no answer");
            let answer: Value = serde_json::from_str(&line).unwrap();
            if answer["id"] == id {
                return answer;
            }
        }
    }

    /// What a call of `tool` says, as a result or as an error.
    fn call(&mut self, tool: &str, arguments: Value) -> String {
        let answer = self.ask(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        let text = &answer["result"]["content"][0]["text"];
        text.as_str()
            .or_else(|| answer["error"]["message"].as_str())
            .unwrap_or_else(|| panic!("{answer}"))
            .to_string()
    }
}

fn start(kept: &Path, data: &Path, roots: &Path) -> (std::process::Child, Bridge) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codelore-mcp"));
    // No folder of this machine's is moved or read.
    cl_core::env::remove_own_in(&mut command, roots);
    let mut child = command
        .current_dir(kept)
        .env_remove("CLAUDE_PROJECT_DIR")
        .env("CODELORE_DATA_DIR", data)
        .env("CODELORE_LOG_DIR", data.join("logs"))
        // A backend that is named is never started, and none is here.
        .env("CODELORE_URL", "http://127.0.0.1:9")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut bridge = Bridge {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        asked: 0,
    };
    bridge.ask(
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "0" },
        }),
    );
    let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    writeln!(bridge.input, "{ready}").unwrap();
    (child, bridge)
}

#[test]
fn open_project_alone_gets_past_the_check_in_a_kept_folder() {
    let folder = || tempfile::tempdir().unwrap();
    let (data, roots, kept, other) = (folder(), folder(), folder(), folder());
    cl_core::agents_off::add(data.path(), kept.path()).unwrap();
    let (mut child, mut bridge) = start(kept.path(), data.path(), roots.path());

    let another = json!({ "repo": other.path() });
    for tool in ["get_overview", "list_repos", "close_project", "sync_wiki"] {
        let said = bridge.call(tool, another.clone());
        assert!(
            said.starts_with("CodeLore is turned off for this project"),
            "{tool}: {said}"
        );
    }
    // For another folder it goes on to the backend, which is not there.
    let said = bridge.call("open_project", another);
    assert!(!said.contains("turned off"), "{said}");
    // For its own it does not.
    for own in [json!({}), json!({ "repo": kept.path() })] {
        let said = bridge.call("open_project", own);
        assert_eq!(said, cl_core::agents_off::repo_refusal());
    }

    drop(bridge);
    child.wait().unwrap();
}
