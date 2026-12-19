//! `codelore-mcp` ends when its standard input ends: the agent's host closed
//! the connection, or went away. So the bridge never outlives its host, also
//! when `codewiki-mcp` started it and was killed (that shim hands its own
//! standard input, the host's pipe, to `codelore-mcp`).

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn the_bridge_ends_when_its_input_ends() {
    let data = tempfile::tempdir().unwrap();
    let roaming = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_codelore-mcp"));
    cw_core::env::remove_own(&mut command);
    let mut child = command
        .env("CODELORE_DATA_DIR", data.path())
        .env("CODELORE_LOG_DIR", data.path().join("logs"))
        // No folder of this machine's is moved or read.
        .env("APPDATA", roaming.path())
        .env("LOCALAPPDATA", roaming.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#;
    writeln!(input, "{initialize}").unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut answer = String::new();
    output.read_line(&mut answer).unwrap();
    assert!(answer.contains(r#""id":1"#), "{answer}");
    writeln!(
        input,
        r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
    )
    .unwrap();
    // The session runs; then its input ends.
    drop(input);
    let asked = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if asked.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            panic!("codelore-mcp kept running after its input ended");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status}");
}
