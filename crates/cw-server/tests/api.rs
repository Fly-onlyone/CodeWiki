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
fn host() -> Host {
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
        let mut request = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        if let Some(client) = client {
            request = request.header(cw_core::CLIENT_HEADER, client);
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

#[tokio::test]
async fn health_is_open_and_everything_else_needs_the_token() {
    let h = Harness::new();
    let (status, body) = h.call("GET", "/v1/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    for token in [None, Some("wrong"), Some("")] {
        let (status, _) = h.call("GET", "/v1/repos", token, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token:?}");
    }
    let (status, body) = h.call("GET", "/v1/repos", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([]));
}

#[tokio::test]
async fn shutdown_needs_the_token() {
    let h = Harness::new();
    for token in [None, Some("wrong")] {
        let (status, _) = h.call("POST", "/v1/shutdown", token, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token:?}");
    }
    let (status, body) = h.call("POST", "/v1/shutdown", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body["status"], "stopping");
}

#[tokio::test]
async fn backend_status_needs_the_token_and_counts_only_bridge_calls() {
    let h = Harness::new();
    for token in [None, Some("wrong")] {
        let (status, _) = h.call("GET", "/v1/status", token, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token:?}");
    }
    let status = h.get("/v1/status").await;
    assert_eq!(status["version"], cw_core::VERSION);
    assert_eq!(status["updates"], json!([]));
    assert_eq!(status["bridge"]["last_call"], Value::Null);
    assert!(status["now"].as_u64().unwrap() > 0);

    // The app's own calls, a client with another name, and a bridge without
    // the token are not bridge calls.
    h.get("/v1/repos").await;
    let (code, _) = h
        .call_as("GET", "/v1/repos", Some(TOKEN), Some("app"), None)
        .await;
    assert_eq!(code, StatusCode::OK);
    let (code, _) = h
        .call_as(
            "GET",
            "/v1/repos",
            Some("wrong"),
            Some(cw_core::MCP_CLIENT),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    // Nor is the health check a bridge makes before each call: it is open.
    let (code, _) = h
        .call_as("GET", "/v1/health", None, Some(cw_core::MCP_CLIENT), None)
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(
        h.get("/v1/status").await["bridge"]["last_call"],
        Value::Null
    );

    let (code, _) = h
        .call_as(
            "GET",
            "/v1/repos",
            Some(TOKEN),
            Some(cw_core::MCP_CLIENT),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    let status = h.get("/v1/status").await;
    let last_call = status["bridge"]["last_call"].as_u64().unwrap();
    assert!(last_call > 0);
    assert!(last_call <= status["now"].as_u64().unwrap());

    // The health check stays as it was: open, and with nothing added.
    let (_, health) = h.call("GET", "/v1/health", None, None).await;
    assert_eq!(
        health,
        json!({ "status": "ok", "name": "codewiki", "version": cw_core::VERSION })
    );
}

#[tokio::test]
async fn an_update_shows_in_the_status_only_while_it_runs() {
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(h.get("/v1/status").await["updates"], json!([]));
    // One that fails is over too.
    let (code, _) = h
        .call("POST", "/v1/repos/unknown/update", Some(TOKEN), None)
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    assert_eq!(h.get("/v1/status").await["updates"], json!([]));
}

#[tokio::test]
async fn settings_need_the_token_and_start_at_the_defaults() {
    let h = Harness::new();
    let (status, _) = h.call("GET", "/v1/settings", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = h
        .call("PUT", "/v1/settings", Some("wrong"), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let settings = h.get("/v1/settings").await;
    assert_eq!(settings["writable"], true);
    assert_eq!(
        settings["secrets"],
        if cfg!(windows) { "dpapi" } else { "env_only" }
    );
    assert_eq!(
        settings["embed"]["model"],
        json!({ "value": null, "source": "default", "env": "CODEWIKI_EMBED_MODEL", "default": null })
    );
    // CodeWiki calls no AI model: the settings of the writer it once had
    // are no settings.
    for retired in ["llm", "anthropic", "cliproxy"] {
        assert_eq!(settings.get(retired), None, "{retired}");
    }
    assert_eq!(settings["embed"]["problem"], Value::Null);
    assert_eq!(settings["embed"]["provider"]["value"], "local");
    assert_eq!(
        settings["embed"]["provider"]["options"],
        json!([
            "local",
            "lmstudio",
            "ollama",
            "llamacpp",
            "lemonade",
            "mistralrs",
            "openai",
            "none"
        ])
    );
    assert!(
        settings["embed"]["name"]
            .as_str()
            .unwrap()
            .starts_with("local")
    );
    assert_eq!(
        settings["openai"]["api_key"],
        json!({ "state": "unset", "hint": "", "env": "OPENAI_API_KEY" })
    );
    assert_eq!(
        settings["openai"]["base_url"]["value"],
        "https://api.openai.com/v1"
    );
    assert_eq!(settings["ollama"]["host"]["source"], "default");
    // Reading saves nothing.
    assert!(!h.data.path().join("settings.json").exists());
}

#[tokio::test]
async fn a_saved_setting_is_reported_and_takes_effect() {
    let h = Harness::new();
    let closed = closed_port();
    let settings = h
        .put(
            "/v1/settings",
            json!({
                "embed": { "provider": "Ollama", "model": " nomic " },
                "ollama": { "host": format!("{closed}/") },
            }),
        )
        .await;
    assert_eq!(settings["embed"]["provider"]["value"], "ollama");
    assert_eq!(settings["embed"]["provider"]["source"], "saved");
    assert_eq!(settings["embed"]["model"]["value"], "nomic");
    assert_eq!(settings["ollama"]["host"]["value"], closed);
    assert_eq!(settings["embed"]["name"], "ollama:nomic");
    assert_eq!(settings["embed"]["problem"], Value::Null);
    assert_eq!(h.get("/v1/settings").await, settings);

    // A field that is not named stays; `null` clears one.
    let settings = h
        .put("/v1/settings", json!({ "embed": { "model": null } }))
        .await;
    assert_eq!(settings["embed"]["provider"]["value"], "ollama");
    assert_eq!(settings["embed"]["model"]["value"], Value::Null);
    assert_eq!(settings["embed"]["model"]["source"], "default");
    // The embedder then takes its own default model.
    assert_eq!(settings["embed"]["name"], "ollama:embeddinggemma+gemma");

    // Blank text clears as well.
    let settings = h
        .put("/v1/settings", json!({ "embed": { "provider": "  " } }))
        .await;
    assert_eq!(settings["embed"]["provider"]["value"], "local");
    assert_eq!(settings["embed"]["provider"]["source"], "default");
    assert_eq!(settings["embed"]["problem"], Value::Null);
}

#[cfg(windows)]
#[tokio::test]
async fn a_saved_key_is_never_shown() {
    // Made up: not a real key.
    const KEY: &str = "sample-key-for-tests-0042";
    let h = Harness::new();
    let settings = h
        .put(
            "/v1/settings",
            json!({
                "embed": { "provider": "openai" },
                "openai": { "api_key": { "set": KEY }, "base_url": closed_port() },
            }),
        )
        .await;
    assert_eq!(
        settings["openai"]["api_key"],
        json!({ "state": "saved", "hint": "0042", "env": "OPENAI_API_KEY" })
    );
    assert!(
        settings["embed"]["name"]
            .as_str()
            .unwrap()
            .starts_with("openai:")
    );
    assert!(!settings.to_string().contains(KEY));
    assert!(!h.get("/v1/settings").await.to_string().contains(KEY));
    let file = fs::read_to_string(h.data.path().join("settings.json")).unwrap();
    assert!(!file.contains(KEY));

    let settings = h
        .put(
            "/v1/settings",
            json!({ "openai": { "api_key": { "remove": true } } }),
        )
        .await;
    assert_eq!(settings["openai"]["api_key"]["state"], "unset");
    let problem = settings["embed"]["problem"].as_str().unwrap();
    assert!(problem.contains("OPENAI_API_KEY"), "{problem}");
    h.put("/v1/settings", json!({ "embed": { "provider": null } }))
        .await;
}

#[tokio::test]
async fn a_change_that_cannot_be_applied_changes_nothing() {
    let h = Harness::new();
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": "ollama" }, "ollama": { "host": closed_port() } }),
    )
    .await;
    for (body, expected) in [
        (
            json!({ "embed": { "provider": "bert" } }),
            "unknown embedder 'bert'",
        ),
        (
            json!({ "embed": { "colour": "red" } }),
            "unknown setting 'embed.colour'",
        ),
        (
            json!({ "paint": { "colour": "red" } }),
            "unknown setting 'paint.colour'",
        ),
        // The writer CodeWiki once had is no setting any more.
        (
            json!({ "llm": { "provider": "ollama" } }),
            "unknown setting 'llm.provider'",
        ),
        (
            json!({ "embed": { "model": 7 } }),
            "embed.model must be text or null",
        ),
        (json!({ "embed": "ollama" }), "'embed' must be an object"),
        (json!(["embed"]), "must be a JSON object"),
        (
            json!({ "openai": { "base_url": "api.openai.com" } }),
            "starts with http://",
        ),
        (
            json!({ "openai": { "api_key": "in the clear" } }),
            "openai.api_key takes",
        ),
        // One field that can be applied beside one that cannot.
        (
            json!({ "embed": { "model": "nomic", "provider": "bert" } }),
            "unknown embedder 'bert'",
        ),
    ] {
        let (status, error) = h.refused(body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(error.contains(expected), "{body}: {error}");
    }
    let settings = h.get("/v1/settings").await;
    assert_eq!(settings["embed"]["provider"]["value"], "ollama");
    assert_eq!(settings["embed"]["model"]["value"], Value::Null);
    h.put("/v1/settings", json!({ "embed": { "provider": null } }))
        .await;
}

/// An environment in which only the embedder's model is set.
fn model_from_env(name: &str) -> Option<String> {
    (name == "CODEWIKI_EMBED_MODEL").then(|| "env-model".to_string())
}

fn builtin_from_env(name: &str) -> Option<String> {
    (name == "CODEWIKI_EMBED").then(|| "builtin".to_string())
}

#[tokio::test]
async fn a_built_in_embedder_named_by_the_environment_says_it_was_removed() {
    let h = Harness::with_config(Some(SECRET), true, builtin_from_env);
    let settings = h.get("/v1/settings").await;
    let problem = settings["embed"]["problem"].as_str().unwrap_or_default();
    assert!(problem.contains("was removed"), "{problem}");
}

#[tokio::test]
async fn a_setting_given_by_the_environment_cannot_be_changed() {
    let h = Harness::with_config(Some(SECRET), true, model_from_env);
    let settings = h.get("/v1/settings").await;
    assert_eq!(
        settings["embed"]["model"],
        json!({ "value": "env-model", "source": "env", "env": "CODEWIKI_EMBED_MODEL", "default": null })
    );
    let (status, error) = h.refused(json!({ "embed": { "model": "other" } })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error.contains("embed.model is set by the environment variable CODEWIKI_EMBED_MODEL"),
        "{error}"
    );
    // The settings beside it can still be changed, and work with it.
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "ollama" }, "ollama": { "host": closed_port() } }),
        )
        .await;
    assert_eq!(settings["embed"]["name"], "ollama:env-model");
    h.put("/v1/settings", json!({ "embed": { "provider": null } }))
        .await;
}

#[tokio::test]
async fn a_server_that_listens_beyond_this_machine_takes_no_changes() {
    let h = Harness::with_config(Some(SECRET), false, no_env);
    assert_eq!(h.get("/v1/settings").await["writable"], false);
    let (status, error) = h
        .refused(json!({ "embed": { "provider": "ollama" } }))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(error.contains("environment variables"), "{error}");
    assert!(!h.data.path().join("settings.json").exists());
}

/// Answer one HTTP request with `status` and `reply`, in place of an
/// embedder's server. Returns the address to point a setting at.
fn stand_in(status: u16, reply: Value) -> String {
    use std::io::{BufRead, BufReader, Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some((key, value)) = line.split_once(':')
                && key.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let text = reply.to_string();
        let mut stream = reader.into_inner();
        write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        )
        .unwrap();
        stream.flush().unwrap();
    });
    url
}

#[tokio::test]
async fn a_test_reports_whether_the_embedder_answers() {
    let h = Harness::new();
    let (status, _) = h.call("POST", "/v1/settings/test/embed", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The embedder that needs no server.
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], true, "{result}");
    assert!(result["name"].as_str().unwrap().starts_with("local"));
    assert!(result["dimensions"].as_u64().unwrap() > 0);
    assert!(result["ms"].is_u64(), "{result}");

    let server = stand_in(200, json!({ "embeddings": [[0.1, 0.2, 0.3]] }));
    h.put(
        "/v1/settings",
        json!({
            "embed": { "provider": "ollama", "model": "nomic" },
            "ollama": { "host": server },
        }),
    )
    .await;
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["name"], "ollama:nomic");
    assert_eq!(result["dimensions"], 3);

    // The server says no: its own explanation comes back. That is an
    // answer, not an error of this backend.
    let server = stand_in(404, json!({ "error": "model \"nomic\" not found" }));
    h.put("/v1/settings", json!({ "ollama": { "host": server } }))
        .await;
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], false, "{result}");
    assert_eq!(result["name"], "ollama:nomic");
    let error = result["error"].as_str().unwrap();
    assert!(
        error.contains("404") && error.contains("not found"),
        "{error}"
    );

    // Settings that select nothing usable say what is missing.
    h.put("/v1/settings", json!({ "embed": { "provider": "openai" } }))
        .await;
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], false);
    assert_eq!(result["name"], Value::Null);
    assert!(
        result["error"].as_str().unwrap().contains("OPENAI_API_KEY"),
        "{result}"
    );

    // Semantic search turned off is said too.
    h.put("/v1/settings", json!({ "embed": { "provider": "none" } }))
        .await;
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], false);
    assert_eq!(result["error"], "semantic search is turned off");
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": null, "model": null }, "ollama": { "host": null } }),
    )
    .await;
}

#[tokio::test]
async fn the_routes_of_the_built_in_writer_are_gone() {
    let h = Harness::new();
    for (method, uri) in [("POST", "/v1/settings/test/llm"), ("GET", "/v1/cliproxy")] {
        let (status, _) = h.call(method, uri, Some(TOKEN), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_route_ends_serve() {
    no_model_server();
    let data = tempfile::tempdir().unwrap();
    let config = ServerConfig {
        data_dir: data.path().to_path_buf(),
        token: TOKEN.into(),
        webhook_secret: None,
        settings_writable: true,
        env: no_env,
        host: host(),
    };
    let (bound_tx, bound_rx) = std::sync::mpsc::channel();
    let server = tokio::spawn(cw_server::serve(
        config,
        "127.0.0.1:0".parse().unwrap(),
        move |addr| {
            bound_tx.send(addr).unwrap();
            Ok(())
        },
        // Never resolves: only the route can stop the server.
        std::future::pending(),
    ));
    let addr = tokio::task::spawn_blocking(move || bound_rx.recv().unwrap())
        .await
        .unwrap();

    let reply = tokio::task::spawn_blocking(move || {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(addr).unwrap();
        write!(
            stream,
            "POST /v1/shutdown HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {TOKEN}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply
    })
    .await
    .unwrap();
    assert!(reply.starts_with("HTTP/1.1 202"), "{reply}");

    let ended = tokio::time::timeout(std::time::Duration::from_secs(10), server).await;
    assert!(
        matches!(ended, Ok(Ok(Ok(())))),
        "serve did not end: {ended:?}"
    );
}

#[tokio::test]
async fn the_repository_list_says_whether_each_folder_is_there() {
    let h = Harness::new();
    let gone = tempfile::tempdir().unwrap();
    let (here_id, _) = h.register(h.repo.path()).await;
    let (gone_id, _) = h.register(gone.path()).await;
    drop(gone);

    let listed = h.get("/v1/repos").await;
    let present = |id: &str| {
        listed
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap_or_else(|| panic!("{id} is not listed: {listed}"))["present"]
            .clone()
    };
    assert_eq!(present(&here_id), json!(true));
    assert_eq!(present(&gone_id), json!(false));
    // The flag is worked out per request, never stored.
    let stored = fs::read_to_string(h.data.path().join("repos.json")).unwrap();
    assert!(!stored.contains("present"), "{stored}");

    let (status, _) = h
        .call("DELETE", &format!("/v1/repos/{gone_id}"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let listed = h.get("/v1/repos").await;
    assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed[0]["id"], json!(here_id));
}

#[tokio::test]
async fn a_line_from_a_newer_version_does_not_hide_the_other_notes() {
    let h = Harness::new();
    let path = h.repo.path().to_string_lossy().to_string();
    let repo = h.post("/v1/repos", Some(json!({ "path": path }))).await;
    let id = repo["id"].as_str().unwrap().to_string();
    h.post(&format!("/v1/repos/{id}/update"), None).await;

    // A newer CodeWiki wrote a note of a kind this version does not know.
    let jsonl = h.repo.path().join("obsidian/.codewiki/notes.jsonl");
    let text = fs::read_to_string(&jsonl).unwrap();
    let first = text.lines().next().unwrap();
    let future = first.replacen(r#""id":""#, r#""id":"future-"#, 1);
    let future = future.replacen(r#""kind":""#, r#""kind":"future_"#, 1);
    assert_ne!(future, first);
    fs::write(&jsonl, format!("{text}{future}\n")).unwrap();

    let (status, notes) = h
        .call("GET", &format!("/v1/repos/{id}/notes"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{notes}");
    let paths: Vec<&str> = notes
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["path"].as_str().unwrap())
        .collect();
    assert!(paths.contains(&"_HOME.md"), "{paths:?}");
}

#[tokio::test]
async fn full_repository_flow() {
    let h = Harness::new();
    let path = h.repo.path().to_string_lossy().to_string();

    let (status, _) = h
        .call(
            "POST",
            "/v1/repos",
            Some(TOKEN),
            Some(json!({ "path": "Z:/does/not/exist" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let repo = h.post("/v1/repos", Some(json!({ "path": path }))).await;
    let id = repo["id"].as_str().unwrap().to_string();
    // Adding twice is idempotent.
    assert_eq!(
        h.post("/v1/repos", Some(json!({ "path": path }))).await["id"],
        id
    );
    assert_eq!(h.get("/v1/repos").await.as_array().unwrap().len(), 1);

    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert!(report["written"].as_array().unwrap().len() >= 4, "{report}");
    assert_eq!(report["link_rate"], 1.0);

    let status = h.get(&format!("/v1/repos/{id}/status")).await;
    assert_eq!(status["files"], 3);
    assert!(status["symbols"].as_u64().unwrap() >= 4);

    let notes = h.get(&format!("/v1/repos/{id}/notes")).await;
    let paths: Vec<&str> = notes
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["path"].as_str().unwrap())
        .collect();
    assert!(
        paths.contains(&"_HOME.md") && paths.contains(&"01-Core/demo/Math Module.md"),
        "{paths:?}"
    );

    let note = h
        .get(&format!(
            "/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md"
        ))
        .await;
    assert!(
        note["text"]
            .as_str()
            .unwrap()
            .contains("> Arithmetic helpers.")
    );
    assert_eq!(note["info"]["state"], "generated");
    // The whole note is the default: the app saves what it reads.
    assert!(note.get("left_out").is_none(), "{note}");
    // A coding agent asks for the note without its walk-through of calls.
    let cut = h
        .get(&format!(
            "/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md&view=agent"
        ))
        .await;
    let whole = note["text"].as_str().unwrap();
    let agent = cut["text"].as_str().unwrap();
    assert!(agent.contains("> Arithmetic helpers.") && agent.contains("## See also"));
    assert!(!agent.contains("## How it works"), "{agent}");
    if whole.contains("## How it works") {
        assert_eq!(cut["left_out"], json!(["How it works"]));
    } else {
        assert_eq!(agent, whole);
    }
    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/note?path=math%20module&view=short"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Notes can also be fetched by name.
    assert_eq!(
        h.get(&format!("/v1/repos/{id}/note?path=math%20module"))
            .await["info"]["path"],
        "01-Core/demo/Math Module.md"
    );

    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/note?path=../../Cargo.toml"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let hits = h.get(&format!("/v1/repos/{id}/search?q=doubles")).await;
    assert!(
        hits.as_array()
            .unwrap()
            .iter()
            .any(|x| x["key"] == "demo::math::double"),
        "{hits}"
    );
    // Text mode matches the start of words and embeds nothing: a word typed
    // half-way finds the symbol, another form of the word does not. (The
    // default mode finds that form through the word-form embedder, but the
    // embedder is one slot for the whole process, which other tests of this
    // file change while this one runs, so that is not asserted here.)
    let found = |hits: &Value| {
        hits.as_array()
            .unwrap()
            .iter()
            .any(|x| x["key"] == "demo::math::double")
    };
    let typed = h
        .get(&format!("/v1/repos/{id}/search?q=doub&mode=text"))
        .await;
    assert!(found(&typed), "{typed}");
    let other_form = h
        .get(&format!("/v1/repos/{id}/search?q=doubling&mode=text"))
        .await;
    assert!(!found(&other_form), "{other_form}");
    // The text typed as a note's title lists that note first.
    let titled = h
        .get(&format!("/v1/repos/{id}/search?q=math%20module&mode=text"))
        .await;
    assert_eq!(titled[0]["key"], "01-Core/demo/Math Module.md", "{titled}");
    // The default mode, which merges in the embedder's matches, keeps it first.
    let hybrid = h
        .get(&format!("/v1/repos/{id}/search?q=Math%20Module"))
        .await;
    assert_eq!(hybrid[0]["key"], "01-Core/demo/Math Module.md", "{hybrid}");

    let symbol = h.get(&format!("/v1/repos/{id}/symbol?name=double")).await;
    assert_eq!(symbol["symbol"]["qualified"], "demo::math::double");
    assert_eq!(symbol["used_by"][0]["qualified"], "demo::run");

    let context = h
        .get(&format!("/v1/repos/{id}/context?target=src/math.rs"))
        .await;
    assert_eq!(context["type"], "file");
    assert!(
        context["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n == "01-Core/demo/Math Module.md")
    );

    let chain = h
        .get(&format!("/v1/repos/{id}/path?from=run&to=double"))
        .await;
    assert_eq!(chain, json!(["demo::run", "demo::math::double"]));

    let graph = h.get(&format!("/v1/repos/{id}/graph")).await;
    assert!(graph["nodes"].as_array().unwrap().len() >= 4);
    assert_eq!(graph["edges"].as_array().unwrap().len(), 1);

    let answer = h
        .post(
            &format!("/v1/repos/{id}/ask"),
            Some(json!({ "question": "arithmetic helpers" })),
        )
        .await;
    assert!(
        answer["answer"].as_str().unwrap().contains("Math Module"),
        "{answer}"
    );

    // Edit a note through the API, change its source, and review the proposal.
    let edited = note["text"].as_str().unwrap().to_string() + "\n## Gotchas\n\n- Mine.\n";
    let (status, _) = h
        .call(
            "PUT",
            &format!("/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md"),
            Some(TOKEN),
            Some(json!({ "text": edited })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    write(
        h.repo.path(),
        "src/math.rs",
        "//! Arithmetic helpers for the demo.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(report["proposed"], json!(["01-Core/demo/Math Module.md"]));

    let proposals = h.get(&format!("/v1/repos/{id}/proposals")).await;
    let pid = proposals[0]["id"].as_str().unwrap().to_string();
    let detail = h.get(&format!("/v1/repos/{id}/proposals/{pid}")).await;
    assert!(detail["patch"].as_str().unwrap().contains("for the demo"));

    let approved = h
        .post(&format!("/v1/repos/{id}/proposals/{pid}/approve"), None)
        .await;
    assert_eq!(approved["status"], "approved");
    let after = h
        .get(&format!(
            "/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md"
        ))
        .await;
    assert!(after["text"].as_str().unwrap().contains("for the demo"));
    // Approval settles the note: the next update proposes nothing.
    let quiet = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(quiet["proposed"], json!([]));

    let (status, _) = h
        .call("DELETE", &format!("/v1/repos/{id}"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = h
        .call("GET", &format!("/v1/repos/{id}/status"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        h.repo.path().join("obsidian/_HOME.md").exists(),
        "removing a repo keeps its vault"
    );
}

#[tokio::test]
async fn a_note_whose_file_is_gone_is_not_found_not_a_failure() {
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    // The file goes while its entry stays, until the next sync.
    fs::remove_file(h.repo.path().join("obsidian/01-Core/demo/Math Module.md")).unwrap();
    let (status, body) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let error = body["error"].as_str().unwrap();
    assert!(error.contains("Math Module.md"), "{error}");
    assert!(error.contains("gone"), "{error}");
}

#[tokio::test]
async fn test_routes_name_the_suite_note() {
    let h = Harness::new();
    let root = h.repo.path();
    write(
        root,
        "tests/math.rs",
        "use demo::math::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n",
    );
    let (id, _) = h.register(root).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;

    let meta = cw_vault::VaultMeta::load(&root.join("obsidian")).unwrap();
    let suite = meta
        .notes
        .values()
        .find(|entry| entry.id.starts_with("suite:"))
        .expect("the sync wrote a suite note")
        .path
        .clone();

    let map = h.get(&format!("/v1/repos/{id}/tests")).await;
    assert_eq!(map["test_files"][0]["path"], "tests/math.rs");
    assert_eq!(map["test_files"][0]["note"], suite.as_str());

    let impact = h
        .post(
            &format!("/v1/repos/{id}/impacted-tests"),
            Some(json!({ "files": ["src/math.rs"] })),
        )
        .await;
    assert_eq!(impact["test_files"][0]["path"], "tests/math.rs");
    assert_eq!(impact["test_files"][0]["note"], suite.as_str());
}

#[tokio::test]
async fn test_routes_without_a_suite_note_have_no_note_key() {
    let h = Harness::new();
    let root = h.repo.path();
    write(
        root,
        "tests/math.rs",
        "use demo::math::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n",
    );
    // Never synced: the repository has no vault.
    let (id, _) = h.register(root).await;
    h.post(&format!("/v1/repos/{id}/reindex"), None).await;
    let map = h.get(&format!("/v1/repos/{id}/tests")).await;
    assert_eq!(map["test_files"][0]["path"], "tests/math.rs");
    assert!(map["test_files"][0].get("note").is_none(), "{map}");
    let impact = h
        .post(
            &format!("/v1/repos/{id}/impacted-tests"),
            Some(json!({ "files": ["src/math.rs"] })),
        )
        .await;
    assert_eq!(impact["test_files"][0]["path"], "tests/math.rs");
    assert!(impact["test_files"][0].get("note").is_none(), "{impact}");
}

#[tokio::test]
async fn analysis_routes() {
    let h = Harness::new();
    let root = h.repo.path();
    write(
        root,
        "tests/math.rs",
        "use demo::math::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n",
    );
    write(
        root,
        "src/net.rs",
        "pub fn configure() {\n    std::env::set_var(\"MODE\", \"fast\");\n    let _ = unsafe { std::mem::zeroed::<u8>() };\n}\n",
    );
    write(
        root,
        "src/lib.rs",
        "//! Demo crate.\npub mod math;\npub mod net;\n\n/// Entry point.\npub fn run() -> u64 { math::double(21) }\n",
    );
    write(
        root,
        "lcov.info",
        "SF:src/math.rs\nDA:4,3\nend_of_record\nSF:src/net.rs\nDA:1,0\nDA:2,0\nDA:3,0\nend_of_record\n",
    );
    let path = root.to_string_lossy().to_string();
    let id = h.post("/v1/repos", Some(json!({ "path": path }))).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    h.post(&format!("/v1/repos/{id}/reindex"), None).await;

    let map = h.get(&format!("/v1/repos/{id}/tests")).await;
    assert_eq!(map["tests_total"], 1);
    assert_eq!(map["test_files"][0]["path"], "tests/math.rs");
    assert_eq!(map["test_files"][0]["kind"], "integration");
    // `run` in `lib.rs` uses `math.rs`, but no test calls `run`.
    assert_eq!(map["untested"], json!(["src/lib.rs", "src/net.rs"]));

    let impact = h
        .post(
            &format!("/v1/repos/{id}/impacted-tests"),
            Some(json!({ "files": ["src\\math.rs", "src/net.rs"] })),
        )
        .await;
    assert_eq!(impact["test_files"][0]["path"], "tests/math.rs");
    assert_eq!(impact["test_files"][0]["tests"], json!(["doubles"]));
    assert_eq!(
        impact["commands"],
        json!(["cargo test -p demo --test math"])
    );
    assert_eq!(impact["untested_changes"], json!(["src/net.rs"]));
    // No body: the working tree's changes are used; outside git there are none.
    let idle = h
        .post(&format!("/v1/repos/{id}/impacted-tests"), None)
        .await;
    assert_eq!(idle["test_files"], json!([]));

    // Nothing imported yet: the report in the repository root is read.
    let found = h.get(&format!("/v1/repos/{id}/coverage")).await;
    assert_eq!(found["source"], "lcov.info");
    let coverage = h
        .post(
            &format!("/v1/repos/{id}/coverage"),
            Some(json!({ "report": "lcov.info", "limit": 5 })),
        )
        .await;
    assert_eq!(coverage["format"], "lcov");
    assert_eq!(coverage["percent"], 25.0);
    assert_eq!(coverage["least_covered"][0]["path"], "src/net.rs");
    assert_eq!(coverage["least_covered"][0]["uncovered_lines"], 3);
    // The import is stored: it survives the report file.
    fs::remove_file(root.join("lcov.info")).unwrap();
    let stored = h.get(&format!("/v1/repos/{id}/coverage?limit=1")).await;
    assert_eq!(stored["lines_found"], 4);
    let inline = h
        .post(
            &format!("/v1/repos/{id}/coverage"),
            Some(json!({ "text": "<coverage><packages><package><classes><class filename=\"src/math.rs\"><lines><line number=\"4\" hits=\"1\"/></lines></class></classes></package></packages></coverage>" })),
        )
        .await;
    assert_eq!(inline["format"], "cobertura");
    assert_eq!(inline["percent"], 100.0);
    for (body, expected) in [
        (
            json!({ "report": "../outside.info" }),
            StatusCode::BAD_REQUEST,
        ),
        (json!({ "report": "missing.info" }), StatusCode::NOT_FOUND),
        (json!({ "text": "not a report" }), StatusCode::BAD_REQUEST),
    ] {
        let (status, _) = h
            .call(
                "POST",
                &format!("/v1/repos/{id}/coverage"),
                Some(TOKEN),
                Some(body.clone()),
            )
            .await;
        assert_eq!(status, expected, "{body}");
    }

    let findings = h.get(&format!("/v1/repos/{id}/security")).await;
    let rules: Vec<(&str, u64)> = findings
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["rule"].as_str().unwrap(), f["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        rules,
        [("security/env-set-var", 2), ("security/unsafe-block", 3)]
    );
    assert_eq!(findings[0]["file"], "src/net.rs");
    assert_eq!(findings[0]["level"], "warning");
    // The `unsafe` block has no `// SAFETY:` comment.
    assert_eq!(findings[1]["level"], "warning");
    let errors = h.get(&format!("/v1/repos/{id}/security?level=error")).await;
    assert_eq!(errors, json!([]));
    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/security?level=loud"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // A small healthy repository has nothing to refactor.
    assert_eq!(h.get(&format!("/v1/repos/{id}/refactor")).await, json!([]));
    let mut big = String::from("//! Big.\n");
    for i in 0..650 {
        big.push_str(&format!("pub const C{i}: u32 = {i};\n"));
    }
    write(root, "src/big.rs", &big);
    write(
        root,
        "src/lib.rs",
        "//! Demo crate.\npub mod big;\npub mod math;\npub mod net;\n\n/// Entry point.\npub fn run() -> u64 { math::double(21) }\n",
    );
    h.post(&format!("/v1/repos/{id}/reindex"), None).await;
    let plan = h.get(&format!("/v1/repos/{id}/refactor?limit=5")).await;
    assert_eq!(plan[0]["kind"], "split_file");
    assert_eq!(plan[0]["target"], "src/big.rs");
    assert!(plan[0]["steps"].as_array().unwrap().len() >= 3, "{plan}");
    assert!(plan[0]["evidence"][0].as_str().unwrap().contains("lines"));

    for route in ["tests", "coverage", "security", "refactor"] {
        let (status, _) = h
            .call("GET", &format!("/v1/repos/{id}/{route}"), None, None)
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{route}");
    }
}

/// `X-Hub-Signature-256` value for `body` under `secret`.
fn signature(secret: &str, body: &str) -> String {
    let mac = cw_core::hash::hmac_sha256(secret.as_bytes(), body.as_bytes());
    let hex: String = mac.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256={hex}")
}

#[tokio::test]
async fn git_webhook_is_off_without_a_secret() {
    let h = Harness::with_webhook_secret(None);
    let body = json!({ "repository": { "name": "demo" } }).to_string();
    let (status, _) = h
        .hook(&[("x-hub-signature-256", &signature(SECRET, &body))], &body)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn git_webhook_updates_the_matching_repository() {
    let h = Harness::new();
    let (id, name) = h.register(h.repo.path()).await;
    let body = json!({
        "ref": "refs/heads/main",
        "repository": { "name": name, "full_name": format!("acme/{name}") },
    })
    .to_string();
    let signed = signature(SECRET, &body);

    // The bearer token is not what opens this route.
    let bearer = format!("Bearer {TOKEN}");
    for headers in [
        vec![],
        vec![("authorization", bearer.as_str())],
        vec![("x-hub-signature-256", "sha256=00")],
        vec![("x-hub-signature-256", signed.trim_start_matches("sha256="))],
        vec![("x-gitlab-token", "wrong")],
    ] {
        let (status, _) = h.hook(&headers, &body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{headers:?}");
    }
    // A signature covers the exact bytes sent.
    let (status, _) = h
        .hook(&[("x-hub-signature-256", &signed)], &format!("{body} "))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let other = json!({ "repository": { "name": "someone-elses-repo" } }).to_string();
    let (status, _) = h
        .hook(
            &[("x-hub-signature-256", &signature(SECRET, &other))],
            &other,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = h
        .hook(&[("x-hub-signature-256", &signature(SECRET, "{"))], "{")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(h.get(&format!("/v1/repos/{id}/status")).await["notes"], 0);

    let (status, reply) = h.hook(&[("x-hub-signature-256", &signed)], &body).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{reply}");
    assert_eq!(reply["repo"], id);
    // The update runs after the response; it is the one `/update` runs.
    assert!(h.wait_for_notes(&id).await >= 4);
    assert!(h.repo.path().join("obsidian/_HOME.md").exists());
    // The status names the update while it runs and drops it when it ends.
    // The notes are written a moment before that, so wait for it.
    let mut running = h.get("/v1/status").await["updates"].clone();
    for _ in 0..600 {
        if running == json!([]) {
            break;
        }
        assert_eq!(running[0]["repo"], id);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        running = h.get("/v1/status").await["updates"].clone();
    }
    assert_eq!(running, json!([]), "the update never left the status");

    // GitLab sends the secret itself and names the project differently.
    let gitlab = json!({
        "object_kind": "push",
        "project": { "name": "Demo", "path_with_namespace": format!("group/sub/{name}") },
    })
    .to_string();
    let (status, reply) = h.hook(&[("x-gitlab-token", SECRET)], &gitlab).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{reply}");
    assert_eq!(reply["repo"], id);
}

#[tokio::test]
async fn workspace_view_and_contracts() {
    let h = Harness::new();
    let server = tempfile::tempdir().unwrap();
    let client = tempfile::tempdir().unwrap();
    let gone = tempfile::tempdir().unwrap();
    write(
        server.path(),
        "Cargo.toml",
        "[package]\nname = \"server\"\n\n[dependencies]\nserde = \"1\"\naxum = \"0.8\"\n",
    );
    write(server.path(), "src/lib.rs", "pub mod api;\n");
    write(
        server.path(),
        "src/api.rs",
        "pub fn routes() -> Router {\n    let api = Router::new()\n        .route(\"/items\", get(list).post(add))\n        .route(\"/items/{id}\", get(read))\n        .route(\"/export\", get(export));\n    Router::new().nest(\"/v1\", api)\n}\n",
    );
    write(
        client.path(),
        "Cargo.toml",
        "[package]\nname = \"client\"\n\n[dependencies]\nserde = \"1\"\nureq = \"3\"\n",
    );
    write(
        client.path(),
        "src/main.rs",
        "fn main() {\n    let id = 7;\n    get(\"/v1/items\");\n    get(&format!(\"/v1/items/{id}?full=1\"));\n    get(\"/v1/reports/daily\");\n}\n",
    );
    let (server_id, server_name) = h.register(server.path()).await;
    let (client_id, client_name) = h.register(client.path()).await;
    let (gone_id, gone_name) = h.register(gone.path()).await;
    drop(gone);

    let view = h.get("/v1/workspace").await;
    let repos = view["repos"].as_array().unwrap();
    assert_eq!(repos.len(), 3, "{view}");
    let entry = |id: &str| repos.iter().find(|r| r["id"] == id).unwrap();
    let s = entry(&server_id);
    assert_eq!(s["name"], server_name.as_str());
    assert_eq!(s["files"], 3);
    assert!(s["symbols"].as_u64().unwrap() >= 1, "{s}");
    assert_eq!(s["notes"], 0);
    assert_eq!(s["pending_proposals"], 0);
    assert_eq!(s["stale"], false);
    assert!(s["hotspots"].as_array().unwrap().len() <= 3);
    assert!(s.get("error").is_none(), "{s}");
    // A repository whose folder is gone is listed, not fatal.
    let g = entry(&gone_id);
    assert!(g["error"].as_str().unwrap().contains("not found"), "{g}");
    assert_eq!(g["files"], 0);

    let shared = view["shared_dependencies"].as_array().unwrap();
    assert_eq!(shared.len(), 1, "{view}");
    assert_eq!(shared[0]["name"], "serde");
    let mut users: Vec<&str> = shared[0]["repos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect();
    users.sort_unstable();
    let mut expected = [server_name.as_str(), client_name.as_str()];
    expected.sort_unstable();
    assert_eq!(users, expected);

    let own = h.get(&format!("/v1/repos/{server_id}/contracts")).await;
    let provided: Vec<(&str, &str, u64)> = own["provided"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["method"].as_str().unwrap(),
                p["path"].as_str().unwrap(),
                p["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        provided,
        [
            ("GET", "/v1/items", 3),
            ("POST", "/v1/items", 3),
            ("GET", "/v1/items/{id}", 4),
            ("GET", "/v1/export", 5),
        ]
    );
    assert_eq!(own["provided"][0]["file"], "src/api.rs");
    assert_eq!(own["consumed"], json!([]));
    let calls = h.get(&format!("/v1/repos/{client_id}/contracts")).await;
    assert_eq!(calls["consumed"].as_array().unwrap().len(), 3, "{calls}");
    assert_eq!(calls["consumed"][1]["path"], "/v1/items/{id}");
    assert_eq!(calls["consumed"][1]["line"], 4);

    let all = h.get("/v1/workspace/contracts").await;
    let matched: Vec<(&str, usize)> = all["matched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["path"].as_str().unwrap(),
                l["providers"].as_array().unwrap().len(),
            )
        })
        .collect();
    assert_eq!(matched, [("/v1/items", 2), ("/v1/items/{id}", 1)], "{all}");
    assert_eq!(all["matched"][0]["repo"], client_name.as_str());
    assert_eq!(
        all["matched"][0]["providers"][0]["repo"],
        server_name.as_str()
    );
    assert_eq!(all["unprovided"].as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all["unprovided"][0]["path"], "/v1/reports/daily");
    assert_eq!(all["unconsumed"].as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all["unconsumed"][0]["path"], "/v1/export");
    assert_eq!(all["errors"].as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all["errors"][0]["repo"], gone_name.as_str());

    for uri in [
        "/v1/workspace".to_string(),
        "/v1/workspace/contracts".to_string(),
        format!("/v1/repos/{server_id}/contracts"),
    ] {
        let (status, _) = h.call("GET", &uri, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
    }
    let (status, _) = h
        .call("GET", "/v1/repos/unknown/contracts", Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_agent_explains_a_note_through_the_routes() {
    const NOTE: &str = "01-Core/demo/Math%20Module.md";
    const PICTURE: &str =
        "root = Picture([f])\nf = Flow([Step(\"A number\"), Step(\"Twice the number\")])\n";
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    let unexplained = report["unexplained"].as_u64().unwrap();
    assert!(unexplained >= 2, "{report}");

    for (method, uri) in [
        ("GET", format!("/v1/repos/{id}/explanations")),
        ("GET", format!("/v1/repos/{id}/explanation?path={NOTE}")),
        ("PUT", format!("/v1/repos/{id}/explanation?path={NOTE}")),
    ] {
        let (status, _) = h
            .call(method, &uri, None, Some(json!({ "base": "" })))
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }

    // What waits, narrowed to a file and to a number.
    let queue = h.get(&format!("/v1/repos/{id}/explanations")).await;
    assert_eq!(
        queue["waiting"],
        json!({ "behind": 0, "unexplained": unexplained })
    );
    assert_eq!(queue["matching"], unexplained);
    let queue = h
        .get(&format!(
            "/v1/repos/{id}/explanations?files=src/nothing.rs,%20src/math.rs&limit=1"
        ))
        .await;
    assert_eq!(queue["notes"].as_array().unwrap().len(), 1, "{queue}");
    assert!(queue["matching"].as_u64().unwrap() < unexplained, "{queue}");
    assert_eq!(queue["notes"][0]["why"], "unexplained");
    assert_eq!(queue["notes"][0]["sources"], json!(["src/math.rs"]));
    let none = h
        .get(&format!(
            "/v1/repos/{id}/explanations?folder=05-Operations/nothing"
        ))
        .await;
    assert_eq!(none["notes"], json!([]));

    // The brief of one note.
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={NOTE}"))
        .await;
    assert_eq!(brief["path"], "01-Core/demo/Math Module.md");
    assert_eq!(brief["kind"], "concept");
    let yours: Vec<&str> = brief["yours"]
        .as_array()
        .unwrap()
        .iter()
        .map(|y| y["heading"].as_str().unwrap())
        .collect();
    // No test reaches the module, so no section about its tests is the
    // agent's to write.
    assert_eq!(yours, ["What it does", "How it works", "Gotchas"]);
    assert_eq!(brief["sources"], json!([{ "path": "src/math.rs" }]));
    assert_eq!(brief["limits"]["section_words"], 300);
    let base = brief["base"].as_str().unwrap().to_string();
    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/explanation?path=_HOME.md"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/explanation?path=No%20Such%20Note"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Faults come back as an answer the agent can read, not as an error.
    let uri = format!("/v1/repos/{id}/explanation?path={NOTE}");
    let outcome = h
        .put(
            &uri,
            json!({
                "base": base,
                "sections": [{ "heading": "Items", "text": "Mine." }],
                "pictures": [{ "section": "Gotchas", "source": "root = Chart([])" }],
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "issues");
    assert!(
        outcome["issues"].as_array().unwrap().len() >= 2,
        "{outcome}"
    );
    let outcome = h
        .put(
            &uri,
            json!({ "base": "older", "sections": [{ "heading": "Gotchas", "text": "x" }] }),
        )
        .await;
    assert_eq!(outcome["outcome"], "changed");

    let outcome = h
        .put(
            &uri,
            json!({
                "base": base,
                "sections": [
                    { "heading": "How it works", "text": "Each helper is one multiplication, so none can fail or overflowzebra quietly." },
                    { "heading": "Gotchas", "text": "- A result above the largest number wraps in a release build." },
                ],
                "pictures": [{ "section": "How it works", "source": PICTURE }],
                "read": ["src/lib.rs"],
                "model": "claude-code",
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "saved", "{outcome}");
    assert_eq!(outcome["sections"], json!(["How it works", "Gotchas"]));
    assert_eq!(outcome["pictures"], 1);
    assert_eq!(outcome["waiting"]["unexplained"], unexplained - 1);

    let note = h.get(&format!("/v1/repos/{id}/note?path={NOTE}")).await;
    assert_eq!(note["info"]["state"], "generated");
    assert_eq!(note["info"]["explanation"], "explained");
    assert_eq!(note["info"]["explained_by"], "claude-code");
    assert_eq!(
        note["pictures"],
        json!([{ "section": "How it works", "source": PICTURE }])
    );
    assert!(
        note["text"]
            .as_str()
            .unwrap()
            .contains("wraps in a release build")
    );
    // The view for an agent has no picture.
    let cut = h
        .get(&format!("/v1/repos/{id}/note?path={NOTE}&view=agent"))
        .await;
    assert!(cut.get("pictures").is_none(), "{cut}");
    // `How it works` is the agent's now, and says what the code does not
    // say in one place: it is no longer left out.
    assert!(cut.get("left_out").is_none(), "{cut}");
    assert!(cut["text"].as_str().unwrap().contains("overflowzebra"));
    // The new words are found by a search at once.
    let hits = h
        .get(&format!("/v1/repos/{id}/search?q=overflowzebra"))
        .await;
    assert!(
        hits.as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["key"] == "01-Core/demo/Math Module.md"),
        "{hits}"
    );
    // An update leaves the explained note alone.
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(report["written"], json!([]));
    assert_eq!(report["proposed"], json!([]));
    assert_eq!(report["unexplained"], unexplained - 1);

    // A file the agent read changes: the explanation is behind.
    let lib = fs::read_to_string(h.repo.path().join("src/lib.rs")).unwrap();
    write(
        h.repo.path(),
        "src/lib.rs",
        &format!("{lib}\n// A later line.\n"),
    );
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(
        report["behind"],
        json!(["01-Core/demo/Math Module.md"]),
        "{report}"
    );
    let queue = h.get(&format!("/v1/repos/{id}/explanations")).await;
    assert_eq!(queue["notes"][0]["why"], "behind");
    assert_eq!(queue["notes"][0]["behind"], json!(["src/lib.rs changed"]));
    let note = h.get(&format!("/v1/repos/{id}/note?path={NOTE}")).await;
    assert_eq!(note["info"]["explanation"], "behind");

    // The owner edits the note: what an agent sends now is a proposal.
    let edited = note["text"]
        .as_str()
        .unwrap()
        .replace("wraps in", "wraps around in");
    h.put(
        &format!("/v1/repos/{id}/note?path={NOTE}"),
        json!({ "text": edited }),
    )
    .await;
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={NOTE}"))
        .await;
    assert_eq!(brief["edited_by_hand"], true);
    let outcome = h
        .put(
            &uri,
            json!({
                "base": brief["base"],
                "sections": [{ "heading": "What it does", "text": "It holds the arithmetic the demo needs." }],
                "pictures": [{ "section": "What it does", "source": PICTURE }],
                "model": "claude-code",
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "proposed", "{outcome}");
    let pid = outcome["proposal"].as_str().unwrap().to_string();
    let after = h.get(&format!("/v1/repos/{id}/note?path={NOTE}")).await;
    assert_eq!(after["text"], json!(edited));
    assert_eq!(after["pictures"].as_array().unwrap().len(), 1);

    let detail = h.get(&format!("/v1/repos/{id}/proposals/{pid}")).await;
    assert_eq!(detail["proposal"]["kind"], "agent");
    assert_eq!(detail["proposal"]["model"], "claude-code");
    assert_eq!(
        detail["proposal"]["reason"],
        "claude-code explained this note"
    );
    let offered: Vec<&str> = detail["pictures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["section"].as_str().unwrap())
        .collect();
    assert_eq!(offered, ["What it does", "How it works"]);
    assert!(
        detail["patch"]
            .as_str()
            .unwrap()
            .contains("+It holds the arithmetic")
    );

    let approved = h
        .post(&format!("/v1/repos/{id}/proposals/{pid}/approve"), None)
        .await;
    assert_eq!(approved["status"], "approved");
    let after = h.get(&format!("/v1/repos/{id}/note?path={NOTE}")).await;
    let text = after["text"].as_str().unwrap();
    assert!(text.contains("It holds the arithmetic") && text.contains("wraps around in"));
    assert_eq!(after["pictures"].as_array().unwrap().len(), 2);
    // The proposal sent one section and named no file it read: the other
    // sections were written from src/lib.rs, which changed since, so the
    // note is behind at once, as the next sync says too.
    assert_eq!(after["info"]["explanation"], "behind");
    assert_eq!(after["info"]["state"], "human_edited");
}

#[tokio::test]
async fn the_local_servers_are_offered_with_their_addresses() {
    let h = Harness::new();
    let settings = h.get("/v1/settings").await;
    let options: Vec<&str> = settings["embed"]["provider"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o.as_str().unwrap())
        .collect();
    let wanted = [
        "local",
        "lmstudio",
        "ollama",
        "llamacpp",
        "lemonade",
        "mistralrs",
        "openai",
        "none",
    ];
    assert_eq!(options, wanted);
    assert_eq!(
        settings["lmstudio"]["url"]["default"],
        "http://127.0.0.1:1234"
    );
    assert_eq!(settings["lmstudio"]["api_key"]["state"], "unset");
    assert_eq!(
        settings["llamacpp"]["url"]["default"],
        "http://127.0.0.1:9931"
    );
    assert_eq!(
        settings["lemonade"]["url"]["default"],
        "http://127.0.0.1:13305"
    );
    assert_eq!(
        settings["mistralrs"]["url"]["default"],
        "http://127.0.0.1:1234"
    );
}

#[tokio::test]
async fn an_address_must_be_http() {
    let h = Harness::new();
    let (status, error) = h.refused(json!({ "lmstudio": { "url": "ftp://x" } })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(error.contains("lmstudio.url"), "{error}");
    let settings = h
        .put(
            "/v1/settings",
            json!({ "lmstudio": { "url": "http://h:1/" } }),
        )
        .await;
    assert_eq!(settings["lmstudio"]["url"]["value"], "http://h:1");
}

#[tokio::test]
async fn a_change_of_embedder_clears_the_model_unless_it_names_one() {
    let h = Harness::new();
    h.put(
        "/v1/settings",
        json!({
            "embed": { "provider": "ollama", "model": "m" },
            "ollama": { "host": closed_port() },
            "lmstudio": { "url": closed_port() },
        }),
    )
    .await;
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "lmstudio" } }),
        )
        .await;
    assert_eq!(settings["embed"]["model"]["value"], Value::Null);
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "lmstudio", "model": "x" } }),
        )
        .await;
    assert_eq!(settings["embed"]["model"]["value"], "x");
    // A model the environment gives is left alone.
    let h = Harness::with_config(Some(SECRET), true, model_from_env);
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "lmstudio" }, "lmstudio": { "url": closed_port() } }),
        )
        .await;
    assert_eq!(settings["embed"]["model"]["value"], "env-model");
}

#[tokio::test]
async fn a_local_server_without_a_model_says_to_choose_one() {
    let h = Harness::new();
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "lmstudio" }, "lmstudio": { "url": closed_port() } }),
        )
        .await;
    let problem = settings["embed"]["problem"].as_str().unwrap();
    assert!(problem.contains("choose a model"), "{problem}");
}

#[tokio::test]
async fn the_model_list_comes_from_the_chosen_server() {
    let h = Harness::new();
    let (status, _) = h.call("GET", "/v1/settings/embed/models", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let server = stand_in(
        200,
        json!({ "data": [
            { "id": "nomic-embed-text-v1.5", "type": "embeddings", "state": "loaded" },
            { "id": "qwen3-8b", "type": "llm", "state": "not-loaded" }
        ] }),
    );
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": "lmstudio" }, "lmstudio": { "url": server } }),
    )
    .await;
    let list = h.get("/v1/settings/embed/models").await;
    assert_eq!(list["provider"], "lmstudio");
    assert_eq!(list["reachable"], true, "{list}");
    assert_eq!(list["problem"], Value::Null);
    let models = list["models"].as_array().unwrap();
    assert_eq!(models.iter().filter(|m| m["embedding"] == true).count(), 1);
    assert_eq!(
        models[0],
        json!({ "id": "nomic-embed-text-v1.5", "embedding": true, "loaded": true })
    );
}

#[tokio::test]
async fn the_model_list_says_when_the_server_does_not_answer() {
    let h = Harness::new();
    let closed = closed_port();
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": "lmstudio" }, "lmstudio": { "url": closed } }),
    )
    .await;
    let list = h.get("/v1/settings/embed/models").await;
    assert_eq!(list["reachable"], false, "{list}");
    assert_eq!(list["models"], Value::Null);
    let problem = list["problem"].as_str().unwrap();
    assert!(problem.contains("LM Studio"), "{problem}");
}

#[tokio::test]
async fn local_lists_no_models() {
    let h = Harness::new();
    let list = h.get("/v1/settings/embed/models").await;
    assert_eq!(list["provider"], "local");
    assert_eq!(list["reachable"], true);
    assert_eq!(list["models"], Value::Null);
    assert_eq!(list["problem"], Value::Null);
}

/// A registered, explained repository with three pending proposals: two that
/// can be approved, on notes the wiki wrote, and one on a new note that is
/// written by hand afterwards, which supersedes it.
async fn repo_with_proposals(h: &Harness) -> (String, Vec<String>) {
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let vault = h.repo.path().join("obsidian");
    let meta = cw_vault::VaultMeta::load(&vault).unwrap();
    let mut ids = Vec::new();
    for (n, (note_id, entry)) in meta.notes.iter().take(2).enumerate() {
        let current = fs::read_to_string(vault.join(&entry.path)).unwrap();
        let proposed = format!("{current}\nZebrafish {n} wrote this.\n");
        let p = cw_vault::proposal::create(
            &vault,
            note_id,
            &entry.path,
            &current,
            &proposed,
            &format!("inputhash{n:04}"),
            "test",
        )
        .unwrap();
        ids.push(p.id);
    }
    assert_eq!(ids.len(), 2, "the wiki wrote at least two notes");
    let p = cw_vault::proposal::create(
        &vault,
        "extra",
        "01-Core/Extra.md",
        "",
        "# Extra\n",
        "inputhash0009",
        "test",
    )
    .unwrap();
    write(&vault, "01-Core/Extra.md", "# Extra\n\nWritten by hand.\n");
    ids.push(p.id);
    (id, ids)
}

#[tokio::test]
async fn the_status_counts_pending_proposals_per_repository() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let status = h.get("/v1/status").await;
    assert_eq!(status["proposals"][&id], 3, "{status}");
    // And which they are, in the order of the queue.
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(status["pending"][&id], json!(sorted), "{status}");

    h.post(&format!("/v1/repos/{id}/proposals/{}/reject", ids[0]), None)
        .await;
    let status = h.get("/v1/status").await;
    assert_eq!(status["proposals"][&id], 2);
    sorted.retain(|known| known != &ids[0]);
    assert_eq!(status["pending"][&id], json!(sorted), "{status}");
}

/// A proposal that takes the place of a pending one for the same note leaves
/// the count as it was. The ids tell the app that there is news.
#[tokio::test]
async fn the_status_names_a_proposal_that_replaced_another() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let before = h.get("/v1/status").await;
    assert_eq!(before["proposals"][&id], 3);

    let vault = h.repo.path().join("obsidian");
    let old = cw_vault::proposal::get(&vault, &ids[0]).unwrap();
    let current = fs::read_to_string(vault.join(&old.note_path)).unwrap();
    let newer = cw_vault::proposal::create(
        &vault,
        &old.note_id,
        &old.note_path,
        &current,
        &format!("{current}\nA newer text.\n"),
        "replacement0001",
        "test",
    )
    .unwrap();
    assert_ne!(newer.id, ids[0]);

    let after = h.get("/v1/status").await;
    assert_eq!(after["proposals"][&id], 3, "{after}");
    let pending: Vec<&str> = after["pending"][&id]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(pending.contains(&newer.id.as_str()), "{after}");
    assert!(!pending.contains(&ids[0].as_str()), "{after}");
    assert_ne!(after["pending"], before["pending"]);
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

#[tokio::test]
async fn a_linked_worktree_is_filed_under_its_repository_and_forgotten_when_gone() {
    let h = Harness::new();
    let main = h.repo.path();
    git(main, &["init", "-q", "-b", "main"]);
    git(main, &["add", "-A"]);
    git(main, &["commit", "-q", "-m", "first"]);
    let (main_id, _) = h.register(main).await;

    let side = tempfile::tempdir().unwrap();
    let linked = side.path().join("ui-port");
    git(
        main,
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    // As when an agent that works in the worktree calls a tool.
    let entry = h
        .post(
            "/v1/repos",
            Some(json!({ "path": linked.to_string_lossy() })),
        )
        .await;
    assert_eq!(entry["worktree_of"], json!(main_id), "{entry}");
    let id = entry["id"].as_str().unwrap().to_string();
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let index = h.data.path().join("index").join(format!("{id}.db"));
    assert!(index.exists());

    let listed = h.get("/v1/repos").await;
    let of = |listed: &Value, id: &str| {
        listed
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .cloned()
    };
    assert_eq!(of(&listed, &id).unwrap()["worktree_of"], json!(main_id));
    // The repository itself is no worktree, and says nothing of one.
    assert!(of(&listed, &main_id).unwrap().get("worktree_of").is_none());

    // The worktree is removed: its entry and its index go with it.
    fs::remove_dir_all(&linked).unwrap();
    let listed = h.get("/v1/repos").await;
    assert!(of(&listed, &id).is_none(), "{listed}");
    assert!(of(&listed, &main_id).is_some());
    // The index goes as soon as nothing holds it open: the job that embeds
    // after an update may still, for a moment. Each listing tries again.
    for _ in 0..100 {
        if !index.exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        h.get("/v1/repos").await;
    }
    assert!(!index.exists());
    let (status, _) = h
        .call("GET", &format!("/v1/repos/{id}"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_retire_proposal_is_approved_with_notes_left_out() {
    let h = Harness::new();
    let root = h.repo.path();
    let vault = root.join("obsidian");
    for name in ["Quokka", "Wombat"] {
        write(
            root,
            &format!("legacy/{name}.cfg"),
            "mode = old\nretries = 3\n",
        );
        write(
            &vault,
            &format!("06-Notes/{name} Settings.md"),
            &format!(
                "---\ntags: [notes]\n---\n\n# {name} Settings\n\n> Mine, about the {name}.\n\n## Source\n\n- `legacy/{name}.cfg`\n"
            ),
        );
    }
    let (id, _) = h.register(root).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "code and wiki"]);
    fs::remove_dir_all(root.join("legacy")).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "retire legacy"]);

    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(
        report["retire"],
        json!(["06-Notes/Quokka Settings.md", "06-Notes/Wombat Settings.md"]),
        "{report}"
    );
    let proposals = h.get(&format!("/v1/repos/{id}/proposals")).await;
    let retire: Vec<&Value> = proposals
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["kind"] == "retire")
        .collect();
    assert_eq!(retire.len(), 1, "{proposals}");
    assert_eq!(retire[0]["retire"].as_array().unwrap().len(), 2);
    let pid = retire[0]["id"].as_str().unwrap();
    let detail = h.get(&format!("/v1/repos/{id}/proposals/{pid}")).await;
    assert!(
        detail["proposed"]
            .as_str()
            .unwrap()
            .contains("`legacy/Quokka.cfg` is gone"),
        "{detail}"
    );

    // Only a retire proposal takes notes to keep.
    let done = h
        .post(
            &format!("/v1/repos/{id}/proposals/{pid}/approve"),
            Some(json!({ "keep": ["06-Notes/Wombat Settings.md"] })),
        )
        .await;
    assert_eq!(done["status"], "approved", "{done}");
    assert!(!vault.join("06-Notes/Quokka Settings.md").exists());
    assert!(vault.join("06-Notes/Wombat Settings.md").exists());
    // The index follows: the deleted note is found no more.
    let hits = h
        .get(&format!("/v1/repos/{id}/search?q=quokka&kind=note"))
        .await;
    assert!(hits.as_array().unwrap().is_empty(), "{hits}");
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);

    let (status, body) = h
        .call(
            "POST",
            &format!("/v1/repos/{id}/proposals/{pid}/approve"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn a_repository_whose_folder_is_gone_is_left_out_of_the_status() {
    let h = Harness::new();
    let gone = tempfile::tempdir().unwrap();
    let (id, _) = h.register(gone.path()).await;
    let status = h.get("/v1/status").await;
    assert_eq!(status["proposals"][&id], 0);
    assert_eq!(status["pending"][&id], json!([]));
    drop(gone);
    let (status, body) = h.call("GET", "/v1/status", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["proposals"], json!({}));
    assert_eq!(body["pending"], json!({}));
}

#[tokio::test]
async fn deciding_several_proposals_approves_what_it_can() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let uri = format!("/v1/repos/{id}/proposals/decide");
    let answer = h
        .post(&uri, Some(json!({ "decision": "approve", "ids": ids })))
        .await;
    let results = answer["results"].as_array().unwrap();
    assert_eq!(results.len(), 3, "{answer}");
    for (result, wanted) in results.iter().zip(&ids) {
        assert_eq!(result["id"], json!(wanted));
    }
    assert_eq!(results[0]["ok"], true);
    assert_eq!(results[1]["ok"], true);
    assert!(results[0]["note_path"].as_str().unwrap().ends_with(".md"));
    assert_eq!(results[2]["ok"], false);
    assert!(
        results[2]["error"]
            .as_str()
            .unwrap()
            .contains("changed since"),
        "{answer}"
    );

    // The index was refreshed: the written text is found.
    let hits = h
        .get(&format!("/v1/repos/{id}/search?q=zebrafish&kind=note"))
        .await;
    assert!(!hits.as_array().unwrap().is_empty(), "{hits}");
    // All three are decided, the superseded one included.
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);

    // Deciding again gives a reason for each, not a failure.
    let again = h
        .post(&uri, Some(json!({ "decision": "reject", "ids": [ids[0]] })))
        .await;
    assert_eq!(again["results"][0]["ok"], false);
    assert!(
        again["results"][0]["error"]
            .as_str()
            .unwrap()
            .contains("not pending")
    );
}

#[tokio::test]
async fn deciding_several_proposals_rejects_them() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let mut named = ids.clone();
    named.push("no-such-proposal".into());
    let answer = h
        .post(
            &format!("/v1/repos/{id}/proposals/decide"),
            Some(json!({ "decision": "reject", "ids": named })),
        )
        .await;
    let ok: Vec<bool> = answer["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["ok"].as_bool().unwrap())
        .collect();
    // A rejection needs no note, so the superseded-to-be one goes through.
    assert_eq!(ok, [true, true, true, false], "{answer}");
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);
}

#[tokio::test]
async fn deciding_needs_ids_and_a_known_decision() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let uri = format!("/v1/repos/{id}/proposals/decide");
    for body in [
        json!({ "decision": "approve", "ids": [] }),
        json!({ "decision": "maybe", "ids": ids }),
    ] {
        let (status, answer) = h.call("POST", &uri, Some(TOKEN), Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
        assert!(answer["error"].is_string());
    }
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 3);
}

fn paths(queue: &Value) -> Vec<String> {
    queue["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["path"].as_str().unwrap().to_string())
        .collect()
}

async fn notes_rev(h: &Harness) -> u64 {
    h.get("/v1/status").await["notes_rev"].as_u64().unwrap()
}

#[tokio::test]
async fn a_listed_note_is_lent_to_one_agent() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let list = format!("/v1/repos/{id}/explanations");

    // An update changes what waits.
    let after_update = notes_rev(&h).await;
    assert!(after_update > 0);

    let a = h.get(&format!("{list}?agent=a&limit=2")).await;
    let b = h.get(&format!("{list}?agent=b&limit=2")).await;
    let (a_paths, b_paths) = (paths(&a), paths(&b));
    assert_eq!(a_paths.len(), 2, "{a}");
    assert!(!b_paths.is_empty(), "{b}");
    assert!(a_paths.iter().all(|p| !b_paths.contains(p)), "{a} {b}");
    assert_eq!(b["claimed"], 2, "{b}");
    assert!(notes_rev(&h).await > after_update);

    // The same agent asking again keeps its own notes.
    let again = h.get(&format!("{list}?agent=a&limit=2")).await;
    assert_eq!(paths(&again), a_paths);

    // Every waiting note is listed, held ones marked.
    let all = h.get(&format!("{list}?all=true")).await;
    let mut marked: Vec<String> = all["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["claimed"] == true)
        .map(|n| n["path"].as_str().unwrap().to_string())
        .collect();
    let mut held: Vec<String> = a_paths.iter().chain(&b_paths).cloned().collect();
    marked.sort();
    held.sort();
    assert_eq!(marked, held, "{all}");

    // Bad asks.
    for query in ["all=true&agent=x", "agent=", "agent=%20%20"] {
        let (status, _) = h
            .call("GET", &format!("{list}?{query}"), Some(TOKEN), None)
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
    }
    let long = "x".repeat(65);
    let (status, _) = h
        .call("GET", &format!("{list}?agent={long}"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_saved_note_frees_its_claim_and_moves_notes_rev() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let list = format!("/v1/repos/{id}/explanations");

    let a = h
        .get(&format!("{list}?agent=a&files=src/math.rs&limit=1"))
        .await;
    let path = paths(&a).remove(0);
    let encoded = path.replace(' ', "%20");
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={encoded}"))
        .await;
    let before = notes_rev(&h).await;
    let outcome = h
        .put(
            &format!("/v1/repos/{id}/explanation?path={encoded}&agent=a"),
            json!({
                "base": brief["base"],
                "sections": [
                    { "heading": "Gotchas", "text": "- A result above the largest number wraps in a release build." },
                ],
                "read": ["src/lib.rs"],
                "model": "claude-code",
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "saved", "{outcome}");
    assert!(notes_rev(&h).await > before);

    // The saved note waits no more, and no other note was held: no row is
    // marked. The release itself is `Claims::release`'s unit test; the test
    // below shows a claim that a submission keeps.
    let all = h.get(&format!("{list}?all=true")).await;
    assert!(!paths(&all).contains(&path), "{all}");
    assert!(
        all["notes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["claimed"].is_null()),
        "{all}"
    );
}

#[tokio::test]
async fn a_submission_with_faults_keeps_its_claim() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let list = format!("/v1/repos/{id}/explanations");

    let a = h
        .get(&format!("{list}?agent=a&files=src/math.rs&limit=1"))
        .await;
    let path = paths(&a).remove(0);
    let encoded = path.replace(' ', "%20");
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={encoded}"))
        .await;
    let outcome = h
        .put(
            &format!("/v1/repos/{id}/explanation?path={encoded}&agent=a"),
            json!({
                "base": brief["base"],
                "sections": [{ "heading": "Items", "text": "Mine." }],
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "issues", "{outcome}");

    // The note is still lent to the agent: marked in the full list, and left
    // out for another agent.
    let all = h.get(&format!("{list}?all=true")).await;
    let row = all["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["path"] == path.as_str())
        .unwrap_or_else(|| panic!("{path} waits: {all}"));
    assert_eq!(row["claimed"], true, "{all}");
    let b = h
        .get(&format!("{list}?agent=b&files=src/math.rs&limit=1"))
        .await;
    assert!(!paths(&b).contains(&path), "{b}");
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

/// The one pending proposal of a repository.
async fn the_pending_proposal(h: &Harness, id: &str) -> String {
    let proposals = h.get(&format!("/v1/repos/{id}/proposals")).await;
    let pending: Vec<&Value> = proposals
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["status"] == "pending")
        .collect();
    assert_eq!(pending.len(), 1, "{proposals}");
    pending[0]["id"].as_str().unwrap().to_string()
}
#[tokio::test]
async fn a_reviewer_holds_a_pending_proposal_and_it_stays_pending() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let uri = format!("/v1/repos/{id}/proposals/{pid}/review");

    // Every word is needed, and the reason is short.
    for body in [
        json!({ "decision": "hold", "by": "auto review (m)", "reason": "  " }),
        json!({ "decision": "hold", "by": "", "reason": "why" }),
        json!({ "decision": "hold", "by": "x".repeat(129), "reason": "why" }),
        json!({ "decision": "hold", "by": "auto review (m)", "reason": "x".repeat(501) }),
        json!({ "decision": "hold", "by": "auto review (m)" }),
        json!({ "decision": "reject", "by": "auto review (m)", "reason": "no" }),
        json!({ "by": "auto review (m)", "reason": "why" }),
    ] {
        let (status, answer) = h.call("POST", &uri, Some(TOKEN), Some(body.clone())).await;
        assert!(status.is_client_error(), "{body}: {status} {answer}");
    }
    let held = h.get(&format!("/v1/repos/{id}/proposals/{pid}")).await;
    assert!(held["proposal"]["held"].is_null(), "{held}");

    let held = h
        .post(
            &uri,
            Some(json!({
                "decision": "hold",
                "by": "auto review (m)",
                "reason": " drops a line the owner wrote ",
            })),
        )
        .await;
    assert_eq!(held["status"], "pending", "{held}");
    assert_eq!(held["held"]["by"], "auto review (m)");
    assert_eq!(held["held"]["reason"], "drops a line the owner wrote");
    assert!(held["held"]["at"].as_str().is_some_and(|at| !at.is_empty()));
    // The queue shows it, and the note is as the owner left it.
    let listed = h.get(&format!("/v1/repos/{id}/proposals")).await;
    assert_eq!(listed[0]["held"]["by"], "auto review (m)", "{listed}");
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    assert!(!note["text"].as_str().unwrap().contains("for the demo"));

    // A proposal that does not exist is not found; one that is decided
    // cannot be held.
    let (status, _) = h
        .call(
            "POST",
            &format!("/v1/repos/{id}/proposals/no-such-proposal/review"),
            Some(TOKEN),
            Some(json!({ "decision": "hold", "by": "me", "reason": "why" })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    h.post(&format!("/v1/repos/{id}/proposals/{pid}/reject"), None)
        .await;
    let (status, answer) = h
        .call(
            "POST",
            &uri,
            Some(TOKEN),
            Some(json!({ "decision": "hold", "by": "me", "reason": "why" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("not pending"));
}

#[tokio::test]
async fn a_reviewer_text_is_kept_on_one_line() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let held = h
        .post(
            &format!("/v1/repos/{id}/proposals/{pid}/review"),
            Some(json!({
                "decision": "hold",
                "by": "auto review (\nm\r\n)",
                "reason": "  first line\n\nsecond\tline  \r\nthird ",
            })),
        )
        .await;
    assert_eq!(held["held"]["by"], "auto review ( m )", "{held}");
    assert_eq!(held["held"]["reason"], "first line second line third");
    // Blanks collapse before the length check: 600 characters that are
    // mostly blanks still fit.
    let spaced = format!("a{}b", "\n".repeat(600));
    let held = h
        .post(
            &format!("/v1/repos/{id}/proposals/{pid}/review"),
            Some(json!({ "decision": "hold", "by": "m", "reason": spaced })),
        )
        .await;
    assert_eq!(held["held"]["reason"], "a b", "{held}");
}

#[tokio::test]
async fn a_reviewer_approval_records_who_decided() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let uri = format!("/v1/repos/{id}/proposals/{pid}/review");

    let (status, _) = h
        .call(
            "POST",
            &uri,
            Some(TOKEN),
            Some(json!({ "decision": "approve", "by": " " })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let approved = h
        .post(
            &uri,
            Some(json!({ "decision": "approve", "by": "auto review (m)" })),
        )
        .await;
    assert_eq!(approved["status"], "approved");
    assert_eq!(approved["decided_by"], "auto review (m)");
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    assert!(note["text"].as_str().unwrap().contains("for the demo"));
    // The search sees what the approval wrote.
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);
}

#[tokio::test]
async fn a_reviewer_cannot_approve_a_retire_proposal_and_the_notes_stay() {
    let h = Harness::new();
    let root = h.repo.path();
    let vault = root.join("obsidian");
    write(root, "legacy/Quokka.cfg", "mode = old\nretries = 3\n");
    write(
        &vault,
        "06-Notes/Quokka Settings.md",
        "---\ntags: [notes]\n---\n\n# Quokka Settings\n\n> Mine.\n\n## Source\n\n- `legacy/Quokka.cfg`\n",
    );
    let (id, _) = h.register(root).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "code and wiki"]);
    fs::remove_dir_all(root.join("legacy")).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "retire legacy"]);
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let uri = format!("/v1/repos/{id}/proposals/{pid}/review");

    let (status, answer) = h
        .call(
            "POST",
            &uri,
            Some(TOKEN),
            Some(json!({ "decision": "approve", "by": "auto review (m)" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("deletes notes; hold it for a person"),
        "{answer}"
    );
    // Nothing changed: the note is there and the proposal waits.
    assert!(vault.join("06-Notes/Quokka Settings.md").exists());
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 1);
    assert_eq!(the_pending_proposal(&h, &id).await, pid);

    // It may hold it, and a person may then approve it.
    let held = h
        .post(
            &uri,
            Some(
                json!({ "decision": "hold", "by": "auto review (m)", "reason": "deletes a note" }),
            ),
        )
        .await;
    assert_eq!(held["status"], "pending", "{held}");
    let done = h
        .post(&format!("/v1/repos/{id}/proposals/{pid}/approve"), None)
        .await;
    assert_eq!(done["status"], "approved", "{done}");
    assert!(!vault.join("06-Notes/Quokka Settings.md").exists());
}

#[tokio::test]
async fn the_hold_route_is_gone_and_a_person_s_approval_takes_no_by() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let (status, _) = h
        .call(
            "POST",
            &format!("/v1/repos/{id}/proposals/{pid}/hold"),
            Some(TOKEN),
            Some(json!({ "by": "me", "reason": "why" })),
        )
        .await;
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED,
        "{status}"
    );
    // A `by` on the person's route is not read: nobody is named.
    let approved = h
        .post(
            &format!("/v1/repos/{id}/proposals/{pid}/approve"),
            Some(json!({ "by": "auto review (m)" })),
        )
        .await;
    assert_eq!(approved["status"], "approved");
    assert!(approved["decided_by"].is_null(), "{approved}");
}

#[tokio::test]
async fn an_approval_by_a_person_names_nobody() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    // Without approve everything the report lists what waits, as before.
    assert_eq!(report["proposed"], json!(["01-Core/demo/Math Module.md"]));
    assert_eq!(report["approved"], json!([]), "{report}");
    let pid = the_pending_proposal(&h, &id).await;
    let approved = h
        .post(&format!("/v1/repos/{id}/proposals/{pid}/approve"), None)
        .await;
    assert_eq!(approved["status"], "approved");
    assert!(approved["decided_by"].is_null(), "{approved}");
}

#[tokio::test]
async fn approve_everything_approves_what_an_update_queues() {
    let h = Harness::new();
    cw_core::proposal_review::save_in(h.data.path(), cw_core::proposal_review::Mode::ApproveAll)
        .unwrap();
    let id = repo_with_a_hand_edited_note(&h).await;
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    // What was applied at once does not count as waiting.
    assert_eq!(report["proposed"], json!([]), "{report}");
    assert_eq!(
        report["approved"],
        json!(["01-Core/demo/Math Module.md"]),
        "{report}"
    );

    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);
    let proposals = h.get(&format!("/v1/repos/{id}/proposals")).await;
    assert_eq!(proposals[0]["status"], "approved", "{proposals}");
    assert_eq!(proposals[0]["decided_by"], "approve everything");
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    let text = note["text"].as_str().unwrap();
    assert!(
        text.contains("for the demo") && text.contains("Mine."),
        "{text}"
    );
    // The search sees what the approval wrote.
    let hits = h.get(&format!("/v1/repos/{id}/search?q=Gotchas")).await;
    assert!(
        hits.as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["key"] == "01-Core/demo/Math Module.md"),
        "{hits}"
    );
}

#[tokio::test]
async fn without_approve_everything_an_update_leaves_the_proposal_waiting() {
    for mode in [
        cw_core::proposal_review::Mode::Ask,
        cw_core::proposal_review::Mode::Auto,
    ] {
        let h = Harness::new();
        cw_core::proposal_review::save_in(h.data.path(), mode).unwrap();
        let id = repo_with_a_hand_edited_note(&h).await;
        h.post(&format!("/v1/repos/{id}/update"), None).await;
        assert_eq!(h.get("/v1/status").await["proposals"][&id], 1, "{mode:?}");
    }
}

#[tokio::test]
async fn an_agent_submission_that_waits_is_not_marked_approved() {
    for mode in [
        cw_core::proposal_review::Mode::Ask,
        cw_core::proposal_review::Mode::Auto,
    ] {
        let h = Harness::new();
        cw_core::proposal_review::save_in(h.data.path(), mode).unwrap();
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
        let brief = h
            .get(&format!("/v1/repos/{id}/explanation?path={MATH_NOTE}"))
            .await;
        let outcome = h
            .put(
                &format!("/v1/repos/{id}/explanation?path={MATH_NOTE}"),
                json!({
                    "base": brief["base"],
                    "sections": [{ "heading": "What it does", "text": "It holds the arithmetic the demo needs." }],
                    "model": "claude-code",
                }),
            )
            .await;
        assert_eq!(outcome["outcome"], "proposed", "{mode:?}: {outcome}");
        assert!(outcome["approved"].is_null(), "{mode:?}: {outcome}");
        assert_eq!(h.get("/v1/status").await["proposals"][&id], 1, "{mode:?}");
    }
}

#[tokio::test]
async fn approve_everything_approves_what_an_agent_proposes() {
    let h = Harness::new();
    cw_core::proposal_review::save_in(h.data.path(), cw_core::proposal_review::Mode::ApproveAll)
        .unwrap();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    // The owner edits the note: what an agent sends now is a proposal.
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    let edited = note["text"].as_str().unwrap().to_string() + "\n## Gotchas\n\n- Mine.\n";
    h.put(
        &format!("/v1/repos/{id}/note?path={MATH_NOTE}"),
        json!({ "text": edited }),
    )
    .await;
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={MATH_NOTE}"))
        .await;
    let outcome = h
        .put(
            &format!("/v1/repos/{id}/explanation?path={MATH_NOTE}"),
            json!({
                "base": brief["base"],
                "sections": [{ "heading": "What it does", "text": "It holds the arithmetic the demo needs." }],
                "model": "claude-code",
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "proposed", "{outcome}");
    // It says the proposal was applied at once, not that it waits.
    assert_eq!(outcome["approved"], true, "{outcome}");
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);
    let after = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    let text = after["text"].as_str().unwrap();
    assert!(
        text.contains("It holds the arithmetic") && text.contains("Mine."),
        "{text}"
    );
}
