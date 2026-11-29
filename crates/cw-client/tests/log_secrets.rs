//! A request to the backend leaves neither the token nor a query string nor
//! a body in the log, at any level.
//!
//! At Debug `ureq` logs the address of each request, and at Trace every byte
//! it sends and receives. The logger keeps none of it
//! (`cw_core::logs`). This test has a program of its own, because it
//! installs the process logger and sets the environment.

use std::io::{Read, Write};
use std::net::TcpListener;

/// The token the client sends, and a word that stands for what a user
/// searched for and for the text of a note.
const TOKEN: &str = "log-secrets-token-5b0fa037e9d0f5";
const NEEDLE: &str = "needle-of-the-user";

/// Read one request from `stream` to its end: the head, then as many bytes
/// of body as `content-length` says. A connection closed with bytes unread
/// would fail the client's request.
fn read_request(stream: &mut impl Read) {
    let mut request = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(at) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            break at + 4;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(read) => request.extend_from_slice(&chunk[..read]),
        }
    };
    let head = String::from_utf8_lossy(&request[..head_end]).to_ascii_lowercase();
    let body: usize = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length:"))
        .and_then(|length| length.trim().parse().ok())
        .unwrap_or(0);
    while request.len() < head_end + body {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(read) => request.extend_from_slice(&chunk[..read]),
        }
    }
}

/// Answer every request on `listener` with an empty JSON object.
fn serve(listener: TcpListener) {
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else {
                return;
            };
            read_request(&mut stream);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
            );
        }
    });
}

#[test]
#[allow(unsafe_code)]
fn a_request_leaves_no_token_query_or_body_in_the_log() {
    let dir = std::env::temp_dir().join(format!("codewiki-log-secrets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    serve(listener);
    // SAFETY: this program has one test, and no other thread reads the
    // environment before the variables are set.
    unsafe {
        std::env::set_var("CODEWIKI_LOG_DIR", dir.join("logs"));
        std::env::set_var("CODEWIKI_LOG", "trace");
        std::env::set_var("CODEWIKI_DATA_DIR", &dir);
        std::env::set_var("CODEWIKI_URL", &url);
        std::env::set_var("CODEWIKI_TOKEN", TOKEN);
    }
    let log = cw_core::logs::init("client-test", log::LevelFilter::Info).expect("a log file");
    assert_eq!(cw_core::logs::current_level(), log::LevelFilter::Trace);

    let backend = cw_client::Backend::connect().unwrap();
    backend
        .get(&format!("/v1/repos/r/search?q={NEEDLE}&limit=5"))
        .unwrap();
    backend
        .put(
            "/v1/repos/r/explanation",
            &serde_json::json!({ "text": NEEDLE }),
        )
        .unwrap();

    let text = std::fs::read_to_string(&log).unwrap();
    // The client's own lines are there, so the level did reach Debug.
    assert!(
        text.contains(" DEBUG cw_client: GET /v1/repos/r/search 200\n"),
        "{text}"
    );
    assert!(
        text.contains(" DEBUG cw_client: PUT /v1/repos/r/explanation 200\n"),
        "{text}"
    );
    // Nothing of the HTTP client's: its Trace lines are a dump of the bytes,
    // sixteen to a line, which a search for the token alone would miss.
    for line in text.lines() {
        let target = line.split_whitespace().nth(2).unwrap_or_default();
        assert!(
            !target.starts_with("ureq") && !target.starts_with("rustls"),
            "{line}"
        );
    }
    assert!(!text.contains(TOKEN), "the token is in the log");
    assert!(!text.contains(NEEDLE), "a query or a body is in the log");
    assert!(!text.to_ascii_lowercase().contains("authorization"));
    let _ = std::fs::remove_dir_all(&dir);
}
