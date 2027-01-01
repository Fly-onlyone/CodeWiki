//! Tests of the bridge: the check before a call, the texts of the answers, and
//! the tools that open and close projects and review proposals.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResponse, CallToolResult};
use serde_json::{Value, json};

use crate::bridge::*;
use crate::claims::*;
use crate::format::*;
use crate::params::*;
use crate::tools::review::{proposal_text, proposals_text};

mod backend;
mod kept;
mod projects;
mod review;
mod screen;
mod texts;

/// The process folder and environment are global: tests that change them
/// take this lock and put everything back.
static PROCESS_STATE: Mutex<()> = Mutex::new(());

/// The variables a session sets, and puts back when it ends.
const SESSION_VARS: [&str; 4] = [
    "CODELORE_DATA_DIR",
    "CLAUDE_PROJECT_DIR",
    "CODELORE_URL",
    "CODELORE_TOKEN",
];

struct Session {
    _lock: std::sync::MutexGuard<'static, ()>,
    folder: PathBuf,
    saved: Vec<(&'static str, Option<std::ffi::OsString>)>,
}

impl Session {
    /// Work in `folder`, with `data` as the data folder and `project` as
    /// `CLAUDE_PROJECT_DIR`, and no backend named.
    fn start(folder: &Path, data: &Path, project: Option<&str>) -> Session {
        Session::start_with(folder, data, project, None)
    }

    /// [`Session::start`], with `backend` as `CODELORE_URL`: the bridge
    /// then talks to it and never starts a backend of its own.
    #[allow(unsafe_code)]
    fn start_with(
        folder: &Path,
        data: &Path,
        project: Option<&str>,
        backend: Option<&str>,
    ) -> Session {
        let lock = PROCESS_STATE.lock().unwrap_or_else(|e| e.into_inner());
        let session = Session {
            _lock: lock,
            folder: std::env::current_dir().unwrap(),
            saved: SESSION_VARS
                .iter()
                .map(|key| (*key, std::env::var_os(key)))
                .collect(),
        };
        std::env::set_current_dir(folder).unwrap();
        // SAFETY: every test that touches the environment holds PROCESS_STATE.
        unsafe {
            std::env::set_var("CODELORE_DATA_DIR", data);
            match project {
                Some(dir) => std::env::set_var("CLAUDE_PROJECT_DIR", dir),
                None => std::env::remove_var("CLAUDE_PROJECT_DIR"),
            }
            match backend {
                Some(url) => {
                    std::env::set_var("CODELORE_URL", url);
                    std::env::set_var("CODELORE_TOKEN", "stand-in-token");
                }
                None => {
                    std::env::remove_var("CODELORE_URL");
                    std::env::remove_var("CODELORE_TOKEN");
                }
            }
        }
        session
    }
}

impl Drop for Session {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.folder);
        // SAFETY: the lock held by this session is still held here.
        unsafe {
            for (key, old) in &self.saved {
                match old {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
    }
}

/// A backend on a local port that answers from `answer`, given a request
/// as `"GET /v1/repos"` and how many such requests came before it. It
/// answers `/v1/health` itself; it keeps every other request it is sent.
struct StandIn {
    url: String,
    seen: Arc<Mutex<Vec<String>>>,
    /// The body of each request in `seen`, in the same order.
    bodies: Arc<Mutex<Vec<String>>>,
}

impl StandIn {
    fn start(answer: impl Fn(&str, usize) -> (u16, Value) + Send + 'static) -> StandIn {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = seen.clone();
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let kept_bodies = bodies.clone();
        std::thread::spawn(move || {
            let mut counts = std::collections::HashMap::<String, usize>::new();
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).is_err() {
                        break;
                    }
                    let header = header.trim_end();
                    if header.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
                // Closing on a body nobody read resets the connection.
                let mut sent = vec![0; length];
                let _ = reader.read_exact(&mut sent);
                let request = line
                    .trim_end()
                    .rsplit_once(' ')
                    .map_or(line.trim_end(), |(request, _)| request)
                    .to_string();
                let before = counts.entry(request.clone()).or_default();
                let count = *before;
                *before += 1;
                let (status, body) = if request == "GET /v1/health" {
                    (200, json!({ "status": "ok", "version": "0.0.1" }))
                } else {
                    kept.lock().unwrap().push(request.clone());
                    kept_bodies
                        .lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&sent).into_owned());
                    answer(&request, count)
                };
                let body = body.to_string();
                let mut stream = reader.into_inner();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Stand-in\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.flush();
            }
        });
        StandIn { url, seen, bodies }
    }

    /// The body of the last request whose line is `request`, as JSON.
    fn body_of(&self, request: &str) -> Value {
        let seen = self.seen.lock().unwrap();
        let at = seen.iter().rposition(|r| r == request).unwrap();
        serde_json::from_str(&self.bodies.lock().unwrap()[at]).unwrap()
    }

    /// The requests it was sent, `/v1/health` left out.
    fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

/// The `/v1/repos` listing of a scene: `closed` is on the list, `holder`
/// (the scene's root) holds it, `open` is neither.
fn repos(root: &Path, closed: &Path, open: &Path) -> Value {
    json!([
        { "id": "closed-1", "name": "closed", "path": closed },
        { "id": "holder-1", "name": "holder", "path": root },
        { "id": "open-1", "name": "open", "path": open },
    ])
}

fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// What a tool call says to the agent: its text, or its error.
fn said(result: Result<CallToolResult, McpError>) -> String {
    match result {
        Ok(result) => result
            .content
            .iter()
            .filter_map(|block| block.as_text())
            .map(|text| text.text.clone())
            .collect(),
        Err(error) => error.message.into_owned(),
    }
}

fn overview_of(repo: &str) -> Parameters<RepoParam> {
    Parameters(RepoParam {
        repo: Some(repo.to_string()),
    })
}

fn repo_refusal() -> String {
    cl_core::agents_off::repo_refusal().to_string()
}

/// A fresh folder holding `data`, `closed` and `open`; `closed` is on the
/// list.
fn scene(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("cl-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (data, closed, open) = (root.join("data"), root.join("closed"), root.join("open"));
    for dir in [&data, &closed, &open] {
        std::fs::create_dir_all(dir).unwrap();
    }
    cl_core::agents_off::add(&data, &closed).unwrap();
    (root, data, closed, open)
}

/// A stand-in backend with the scene's listing that registers `open`,
/// holds `notes` notes for it and accepts a removal.
fn project_backend(root: &Path, closed: &Path, open: &Path, notes: usize) -> StandIn {
    let listing = repos(root, closed, open);
    let entry = json!({ "id": "open-1", "name": "open", "path": open });
    StandIn::start(move |request, _| match request {
        "GET /v1/repos" => (200, listing.clone()),
        "POST /v1/repos" | "GET /v1/repos/open-1" => (200, entry.clone()),
        "GET /v1/repos/open-1/overview" => (200, json!({ "home": "# Home", "status": {} })),
        "GET /v1/repos/open-1/notes" => (200, json!(vec![json!({ "path": "a.md" }); notes])),
        "DELETE /v1/repos/open-1" => (200, json!({ "removed": "open-1" })),
        _ => (404, json!({ "error": "not here" })),
    })
}

fn open_it(bridge: &Bridge, repo: Option<&str>) -> String {
    said(run(bridge.open_project(Parameters(RepoParam {
        repo: repo.map(str::to_string),
    }))))
}

fn close_it(bridge: &Bridge, repo: Option<&str>) -> String {
    said(run(bridge.close_project(Parameters(CloseParam {
        repo: repo.map(str::to_string),
    }))))
}

/// A fresh folder in no scene, so that no listed folder holds it.
fn outside(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cl-mcp-outside-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn git(dir: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Ann", "-c", "user.email=dev@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git is installed");
    assert!(output.status.success(), "git {args:?}");
}

fn overview_says(bridge: &Bridge, repo: &Path) -> String {
    said(run(
        bridge.get_overview(overview_of(&repo.to_string_lossy()))
    ))
}

/// A backend with one pending proposal of each kind in the listing.
fn review_backend(root: &Path, closed: &Path, open: &Path) -> StandIn {
    let listing = repos(root, closed, open);
    let entry = json!({ "id": "open-1", "name": "open", "path": open });
    let math = json!({
        "id": "p1", "status": "pending", "kind": "sync",
        "note_path": "01-Core/Math.md", "reason": "src/math.rs changed",
    });
    let retire = json!({
        "id": "p2", "status": "pending", "kind": "retire", "note_path": "",
        "reason": "the code is gone",
        "retire": [{ "path": "01-Core/Old.md", "cited": ["src/old.rs"] }],
    });
    let queue = json!([
        math,
        retire,
        { "id": "p3", "status": "approved", "kind": "sync", "note_path": "x.md", "reason": "r" },
    ]);
    StandIn::start(move |request, _| match request {
        "GET /v1/repos" => (200, listing.clone()),
        "POST /v1/repos" => (200, entry.clone()),
        "GET /v1/repos/open-1/proposals" => (200, queue.clone()),
        "GET /v1/repos/open-1/proposals/p1" => (
            200,
            json!({ "proposal": math, "patch": "--- a\n+++ b\n+new line\n" }),
        ),
        "GET /v1/repos/open-1/proposals/p2" => (200, json!({ "proposal": retire, "patch": "" })),
        "POST /v1/repos/open-1/proposals/p1/review" => (
            200,
            json!({ "id": "p1", "status": "pending", "note_path": "01-Core/Math.md" }),
        ),
        _ => (404, json!({ "error": "not here" })),
    })
}

fn decide_it(bridge: &Bridge, id: &str, decision: &str, reason: Option<&str>) -> String {
    said(run(bridge.decide_proposal(Parameters(DecideParams {
        id: id.to_string(),
        decision: decision.to_string(),
        reason: reason.map(str::to_string),
        model: "claude-sonnet-5-5".to_string(),
        repo: None,
    }))))
}

/// Whether no request decided or held a proposal.
fn decided_nothing(backend: &StandIn) -> bool {
    backend
        .seen()
        .iter()
        .all(|r| !r.contains("/approve") && !r.contains("/review") && !r.contains("/reject"))
}
