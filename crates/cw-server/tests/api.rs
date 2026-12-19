//! Drives the router in-process: auth, repository lifecycle, queries, review.

use std::fs;
use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use cw_server::{Host, ServerConfig, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const TOKEN: &str = "test-token";
const SECRET: &str = "hook-secret";

/// An environment with nothing set.
fn no_env(_: &str) -> Option<String> {
    None
}

/// Have the process embed with the word-form embedder, which empty settings
/// and an empty environment name. Until the embedder slot is configured it
/// holds what the machine's environment names, and the updates of a test
/// would call that server. Every harness calls this before its router runs.
fn no_model_server() {
    cw_wiki::semantic::configure(&cw_core::settings::Resolved::from_parts(
        &Default::default(),
        no_env,
    ));
}

/// The program around a test's server. Its embedder is the process's, the
/// word-form one [`no_model_server`] chose, and the server never replaces
/// it: tests run in parallel in this process, and a test that points its
/// server's embedder at a stand-in that answers once would have another
/// test's update or search take that answer.
pub(crate) fn host() -> Host {
    Host {
        configure_embedder: |_| {},
        ..Host::default()
    }
}

/// An address where nothing listens: bound, noted, then closed. A test that
/// chooses a server points its address here or at a stand-in, never at the
/// server's default port, where a real one may run.
fn closed_port() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

struct Harness {
    app: Router,
    data: tempfile::TempDir,
    repo: tempfile::TempDir,
}

impl Harness {
    fn new() -> Self {
        Self::with_webhook_secret(Some(SECRET))
    }

    fn with_webhook_secret(secret: Option<&str>) -> Self {
        Self::with_config(secret, true, no_env)
    }

    /// A server whose settings may or may not be changed, under the
    /// environment `env` reads. The machine's own environment is never read,
    /// so a provider configured on it cannot be called by a test.
    fn with_config(
        secret: Option<&str>,
        settings_writable: bool,
        env: fn(&str) -> Option<String>,
    ) -> Self {
        let data = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let r = repo.path();
        write(
            r,
            "Cargo.toml",
            "[package]\nname = \"demo\"\ndescription = \"Demo crate\"\n",
        );
        write(
            r,
            "src/lib.rs",
            "//! Demo crate.\npub mod math;\n\n/// Entry point.\npub fn run() -> u64 { math::double(21) }\n",
        );
        write(
            r,
            "src/math.rs",
            "//! Arithmetic helpers.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
        );
        no_model_server();
        let app = router(ServerConfig {
            data_dir: data.path().to_path_buf(),
            token: TOKEN.into(),
            webhook_secret: secret.map(str::to_string),
            settings_writable,
            env,
            host: host(),
        });
        Self { app, data, repo }
    }

    async fn put(&self, uri: &str, body: Value) -> Value {
        let (status, body) = self.call("PUT", uri, Some(TOKEN), Some(body)).await;
        assert_eq!(status, StatusCode::OK, "PUT {uri}: {body}");
        body
    }

    /// The error a change of the settings is refused with.
    async fn refused(&self, body: Value) -> (StatusCode, String) {
        let (status, body) = self
            .call("PUT", "/v1/settings", Some(TOKEN), Some(body))
            .await;
        (
            status,
            body["error"].as_str().unwrap_or_default().to_string(),
        )
    }

    async fn call(
        &self,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        self.call_as(method, uri, token, None, body).await
    }

    /// As [`Self::call`], from a client that names itself in the client
    /// header, as the MCP bridge does.
    async fn call_as(
        &self,
        method: &str,
        uri: &str,
        token: Option<&str>,
        client: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let client = client.map(|client| (cw_core::CLIENT_HEADER, client));
        self.call_named(method, uri, token, client, body).await
    }

    /// A call with the token, from an MCP bridge of CodeWiki, which names
    /// itself in the header of the old name.
    async fn call_as_legacy_bridge(&self, uri: &str) -> StatusCode {
        let client = Some(("x-codewiki-client", cw_core::MCP_CLIENT));
        self.call_named("GET", uri, Some(TOKEN), client, None)
            .await
            .0
    }

    /// As [`Self::call`], with `client` as a header name and its value.
    async fn call_named(
        &self,
        method: &str,
        uri: &str,
        token: Option<&str>,
        client: Option<(&str, &str)>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        if let Some((header, client)) = client {
            request = request.header(header, client);
        }
        let request = match body {
            Some(json) => request
                .header("content-type", "application/json")
                .body(Body::from(json.to_string()))
                .unwrap(),
            None => request.body(Body::empty()).unwrap(),
        };
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// Deliver a webhook: a raw body with the given headers, no bearer token.
    async fn hook(&self, headers: &[(&str, &str)], body: &str) -> (StatusCode, Value) {
        let mut request = Request::builder().method("POST").uri("/v1/hooks/git");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::from(body.to_string())).unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// Register a folder and return its id and name.
    async fn register(&self, root: &Path) -> (String, String) {
        let path = root.to_string_lossy().to_string();
        let repo = self.post("/v1/repos", Some(json!({ "path": path }))).await;
        (
            repo["id"].as_str().unwrap().to_string(),
            repo["name"].as_str().unwrap().to_string(),
        )
    }

    /// Wait for a background update to give the repository notes.
    async fn wait_for_notes(&self, id: &str) -> u64 {
        for _ in 0..600 {
            let notes = self.get(&format!("/v1/repos/{id}/status")).await["notes"]
                .as_u64()
                .unwrap();
            if notes > 0 {
                return notes;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("the update started by the webhook never finished");
    }

    async fn get(&self, uri: &str) -> Value {
        let (status, body) = self.call("GET", uri, Some(TOKEN), None).await;
        assert_eq!(status, StatusCode::OK, "GET {uri}: {body}");
        body
    }

    async fn post(&self, uri: &str, body: Option<Value>) -> Value {
        let (status, body) = self.call("POST", uri, Some(TOKEN), body).await;
        assert_eq!(status, StatusCode::OK, "POST {uri}: {body}");
        body
    }
}

fn git(root: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=Ann", "-c", "user.email=dev@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git is installed");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn paths(queue: &Value) -> Vec<String> {
    queue["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["path"].as_str().unwrap().to_string())
        .collect()
}

const MATH_NOTE: &str = "01-Core/demo/Math%20Module.md";

/// A registered repository whose note was edited by hand and whose source
/// changed since: the next update queues one proposal for that note.
async fn repo_with_a_hand_edited_note(h: &Harness) -> String {
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    let edited = note["text"].as_str().unwrap().to_string() + "\n## Gotchas\n\n- Mine.\n";
    h.put(
        &format!("/v1/repos/{id}/note?path={MATH_NOTE}"),
        json!({ "text": edited }),
    )
    .await;
    write(
        h.repo.path(),
        "src/math.rs",
        "//! Arithmetic helpers for the demo.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    id
}

#[path = "api/agents.rs"]
mod agents;
#[path = "api/analysis.rs"]
mod analysis;
#[path = "api/proposals.rs"]
mod proposals;
#[path = "api/repos.rs"]
mod repos;
#[path = "api/review.rs"]
mod review;
#[path = "api/settings.rs"]
mod settings;
#[path = "api/webhook.rs"]
mod webhook;
