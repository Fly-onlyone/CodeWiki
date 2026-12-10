//! Routes and handlers.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, MatchedPath, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use cw_core::hash::{constant_time_eq, hmac_sha256};
use cw_core::proposal_review::{self, Mode};
use cw_core::{Error, Result, VAULT_DIR};
use cw_index::Index;
use cw_telemetry::sentry::{self, SentryFutureExt as _};
use cw_vault::proposal;
use cw_wiki::{explanations, query, service};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{AppState, embed_job, pending, repos, settings, workspace};

struct ApiError(Error);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            Error::NotFound(_) => StatusCode::NOT_FOUND,
            Error::Invalid(_) => StatusCode::BAD_REQUEST,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status.is_server_error() {
            // At Error, a failure of the backend is an error report too.
            log::error!("request failed: {}", self.0);
        }
        (status, Json(json!({ "error": self.0.to_string() }))).into_response()
    }
}

type Api<T> = std::result::Result<Json<T>, ApiError>;

/// Run blocking work (SQLite, file I/O, parsing) off the async runtime.
async fn blocking<T, F>(work: F) -> Api<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(value)) => Ok(Json(value)),
        Ok(Err(e)) => Err(ApiError(e)),
        Err(e) => Err(ApiError(Error::external("running a request", e))),
    }
}

async fn require_token(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let presented = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    match presented {
        Some(token) if constant_time_eq(token.as_bytes(), state.0.config.token.as_bytes()) => {
            // Counted only with the token: anyone can send the header.
            let from_bridge = request
                .headers()
                .get(cw_core::CLIENT_HEADER)
                .is_some_and(|client| client.as_bytes() == cw_core::MCP_CLIENT.as_bytes());
            if from_bridge {
                state.0.activity.bridge_called();
            }
            next.run(request).await
        }
        _ => (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing or invalid bearer token" })),
        )
            .into_response(),
    }
}

/// A request that takes longer than this is logged at Info.
const SLOW_REQUEST: Duration = Duration::from_secs(1);

/// The level a finished request is logged at. Failures of the backend stand
/// out; refused and slow requests are kept; the rest, and the health checks
/// clients poll with, show only at Debug.
fn request_level(path: &str, status: StatusCode, elapsed: Duration) -> log::Level {
    if status.is_server_error() {
        log::Level::Warn
    } else if path == "/v1/health" {
        log::Level::Debug
    } else if status.is_client_error() || elapsed >= SLOW_REQUEST {
        log::Level::Info
    } else {
        log::Level::Debug
    }
}

/// Log each request: method, path, status and time. Never the query, the
/// headers or the body, which carry search text, notes and the token.
async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let started = Instant::now();
    let response = next.run(request).await;
    let elapsed = started.elapsed();
    let status = response.status();
    log::log!(
        request_level(&path, status, elapsed),
        "{method} {path} {} in {} ms",
        status.as_u16(),
        elapsed.as_millis()
    );
    response
}

/// Routes that clients poll every few seconds. Traced, they would bury the
/// requests worth looking at.
const UNTRACED: [&str; 2] = ["/v1/health", "/v1/status"];

/// The name a request is traced under: its method and its route, never its
/// path, which holds ids and names. `None` for a request that is not traced.
fn trace_name(method: &str, route: Option<&str>) -> Option<String> {
    let route = route.filter(|route| !UNTRACED.contains(route))?;
    Some(format!("{method} {route}"))
}

fn span_status(status: StatusCode) -> sentry::protocol::SpanStatus {
    use sentry::protocol::SpanStatus;
    match status {
        status if status.is_success() => SpanStatus::Ok,
        StatusCode::UNAUTHORIZED => SpanStatus::Unauthenticated,
        StatusCode::NOT_FOUND => SpanStatus::NotFound,
        status if status.is_client_error() => SpanStatus::InvalidArgument,
        status if status.is_server_error() => SpanStatus::InternalError,
        _ => SpanStatus::UnknownError,
    }
}

/// Trace each request in Sentry while error reports are on, as a
/// transaction named by `trace_name`. Like the log, it records no query,
/// headers or body; an error reported while the request runs is tied to it.
async fn trace_request(request: Request, next: Next) -> Response {
    let route = request.extensions().get::<MatchedPath>();
    let name = trace_name(request.method().as_str(), route.map(MatchedPath::as_str));
    let Some(name) = name.filter(|_| cw_telemetry::sending()) else {
        return next.run(request).await;
    };
    let traced = async move {
        let transaction =
            sentry::start_transaction(sentry::TransactionContext::new(&name, "http.server"));
        sentry::configure_scope(|scope| scope.set_span(Some(transaction.clone().into())));
        let response = next.run(request).await;
        transaction.set_status(span_status(response.status()));
        transaction.finish();
        response
    };
    traced.bind_hub(cw_telemetry::task_hub()).await
}

pub fn routes(state: AppState) -> Router {
    let protected = Router::new()
        .route("/repos", get(list_repos).post(add_repo))
        .route("/repos/{id}", get(get_repo).delete(remove_repo))
        .route("/repos/{id}/update", post(update_repo))
        .route("/repos/{id}/reindex", post(reindex_repo))
        .route("/repos/{id}/status", get(repo_status))
        .route("/repos/{id}/overview", get(repo_overview))
        .route("/repos/{id}/notes", get(list_notes))
        .route("/repos/{id}/note", get(read_note).put(write_note))
        .route("/repos/{id}/explanations", get(list_explanations))
        .route(
            "/repos/{id}/explanation",
            get(read_explanation).put(write_explanation),
        )
        .route("/repos/{id}/files", get(list_files))
        .route("/repos/{id}/symbols", get(find_symbols))
        .route("/repos/{id}/symbol", get(symbol_detail))
        .route("/repos/{id}/context", get(context))
        .route("/repos/{id}/path", get(dependency_path))
        .route("/repos/{id}/graph", get(graph))
        .route(
            "/repos/{id}/decisions",
            get(list_decisions).post(create_decision),
        )
        .route("/repos/{id}/why", get(why))
        .route("/repos/{id}/dead-code", get(dead_code))
        .route("/repos/{id}/doc-drift", get(doc_drift))
        .route("/repos/{id}/health", get(file_health))
        .route("/repos/{id}/hotspots", get(hotspots))
        .route("/repos/{id}/history", get(history))
        .route("/repos/{id}/risk", get(file_risk))
        .route("/repos/{id}/blast-radius", get(blast_radius))
        .route("/repos/{id}/change-risk", post(change_risk))
        .route("/repos/{id}/tests", get(test_map))
        .route("/repos/{id}/impacted-tests", post(impacted_tests))
        .route("/repos/{id}/coverage", get(coverage).post(import_coverage))
        .route("/repos/{id}/security", get(security))
        .route("/repos/{id}/refactor", get(refactor))
        .route("/repos/{id}/search", get(search))
        .route("/repos/{id}/ask", post(ask))
        .route("/repos/{id}/proposals", get(list_proposals))
        .route("/repos/{id}/proposals/{pid}", get(get_proposal))
        .route(
            "/repos/{id}/proposals/{pid}/approve",
            post(approve_proposal),
        )
        .route("/repos/{id}/proposals/{pid}/reject", post(reject_proposal))
        .route("/repos/{id}/proposals/{pid}/review", post(review_proposal))
        .route("/repos/{id}/proposals/decide", post(decide_proposals))
        .route("/repos/{id}/contracts", get(repo_contracts))
        .route("/workspace", get(workspace_view))
        .route("/workspace/contracts", get(workspace_contracts))
        .route("/status", get(backend_status))
        .route("/settings", get(read_settings).put(write_settings))
        .route("/settings/test/embed", post(test_embedder))
        .route("/settings/embed/models", get(embed_models))
        .route("/embed/job", get(read_embed_job))
        .route("/embed/reembed", post(reembed))
        .route("/embed/cancel", post(cancel_embed_job))
        .route("/shutdown", post(shutdown))
        .layer(middleware::from_fn_with_state(state.clone(), require_token));
    Router::new()
        .route("/v1/health", get(health))
        // Signed by the git host, so outside the bearer-token layer.
        .route(
            "/v1/hooks/git",
            post(git_hook).layer(DefaultBodyLimit::max(WEBHOOK_BODY_LIMIT)),
        )
        .nest("/v1", protected)
        .layer(middleware::from_fn(log_request))
        // Outside the log, so that what the log reports joins the trace.
        .layer(middleware::from_fn(trace_request))
        .with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "name": "codewiki", "version": cw_core::VERSION }))
}

/// The claims on waiting notes. Take it inside the write lock, never the
/// other way round, and hold it briefly.
fn lock_claims(state: &AppState) -> std::sync::MutexGuard<'_, crate::claims::Claims> {
    state
        .0
        .claims
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the backend is doing: the wiki updates that are running, whoever
/// started them, and when an agent's MCP bridge last called. The app shows it
/// in its tray icon. Unlike `/v1/health` it needs the token.
async fn backend_status(State(state): State<AppState>) -> Json<Value> {
    // A claim that ran out frees its note, which the count of waiting notes
    // shows. A lister holds the claims while it reads the vault, and expires
    // them itself; this async handler never waits for it.
    let expired = match state.0.claims.try_lock() {
        Ok(mut claims) => claims.expire(Instant::now()),
        Err(std::sync::TryLockError::Poisoned(poisoned)) => {
            poisoned.into_inner().expire(Instant::now())
        }
        Err(std::sync::TryLockError::WouldBlock) => false,
    };
    if expired {
        state.0.activity.notes_changed();
    }
    let mut report = state.0.activity.report();
    // The background embedding job that runs, or null. The field keeps its
    // old name, so that older and newer clients read it alike.
    report["model_job"] = state.0.jobs.status();
    // Proposals that wait, per repository. The answer never fails and never
    // waits long: the app takes a failing or slow status for a lost backend.
    // A repository whose vault cannot be read is left out, and so is one the
    // count has not reached within `pending::WAIT`: the count goes on in the
    // background, and the answer gives only what it counted meanwhile.
    let data_dir = state.0.config.data_dir.clone();
    let pending = state
        .0
        .proposals
        .get(pending::WAIT, move |found| {
            pending_proposals(&data_dir, found)
        })
        .await;
    // Their number, which every client reads, and their ids, by which a
    // newer client also sees a proposal that took the place of another.
    // Both are of one count, so they name the same repositories.
    let counts: std::collections::BTreeMap<&String, usize> =
        pending.iter().map(|(id, ids)| (id, ids.len())).collect();
    report["proposals"] = json!(counts);
    report["pending"] = json!(pending);
    Json(report)
}

/// Find the pending proposals of each registered repository, by repository
/// id, and tell their ids to `found`: `None` for one whose folder is gone or
/// whose vault cannot be read.
fn pending_proposals(
    data_dir: &std::path::Path,
    found: &mut dyn FnMut(String, pending::Found<Vec<String>>),
) {
    for entry in repos::load(data_dir).unwrap_or_default() {
        let root = PathBuf::from(&entry.path);
        let ids = root
            .is_dir()
            .then(|| proposal::pending_ids(&root.join(VAULT_DIR)).ok())
            .flatten();
        found(entry.id, ids);
    }
}

/// Stop the backend once the requests already running are done. The app calls
/// this before an update replaces the programs; a client that needs a backend
/// afterwards starts a new one.
async fn shutdown(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    log::info!("asked to stop; finishing the running requests");
    state.0.stop.notify_one();
    (StatusCode::ACCEPTED, Json(json!({ "status": "stopping" })))
}

/// The settings in effect: each with its value and where that comes from. No
/// secret is in it.
async fn read_settings(State(state): State<AppState>) -> Api<Value> {
    blocking(move || Ok(settings::describe(&state))).await
}

/// Change saved settings and answer with the new description. Refused by a
/// server that listens beyond this machine (`ServerConfig::settings_writable`).
async fn write_settings(State(state): State<AppState>, Json(body): Json<Value>) -> Response {
    if !state.0.config.settings_writable {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "this backend takes its settings from its own environment variables; they cannot be changed from another machine"
            })),
        )
            .into_response();
    }
    blocking(move || settings::change(&state, &body))
        .await
        .into_response()
}

/// Have the embedder of semantic search embed one word and report whether
/// it answered. Always 200: an embedder that refuses is reported in the body.
async fn test_embedder(State(state): State<AppState>) -> Api<Value> {
    blocking(move || Ok(settings::test_embedder(&state))).await
}

/// The models the chosen embedder's server offers. Always 200: a server that
/// does not answer is reported in the body.
async fn embed_models(State(state): State<AppState>) -> Api<Value> {
    blocking(move || Ok(settings::embed_models(&state))).await
}

/// The answer of every embedding job route on a backend that listens beyond
/// this machine. The job runs on the backend's machine and calls the model
/// server its settings name; like the settings, that is decided there.
fn embed_closed(state: &AppState) -> Option<Response> {
    (!state.0.config.settings_writable).then(|| {
        (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "this backend's embedding is managed on its own machine"
            })),
        )
            .into_response()
    })
}

/// The background embedding job that runs, or the last that ran.
async fn read_embed_job(State(state): State<AppState>) -> Response {
    if let Some(closed) = embed_closed(&state) {
        return closed;
    }
    Json(json!({ "job": state.0.jobs.snapshot() })).into_response()
}

/// Embed what waits, with the embedder in use. Answers 202 with the job as
/// it starts; its progress is in `GET /v1/embed/job`.
async fn reembed(State(state): State<AppState>) -> Response {
    if let Some(closed) = embed_closed(&state) {
        return closed;
    }
    match blocking(move || embed_job::start(&state)).await {
        Ok(job) => (StatusCode::ACCEPTED, job).into_response(),
        Err(error) => error.into_response(),
    }
}

/// Stop the running job. What it embedded stays, and the next job goes on
/// from there.
async fn cancel_embed_job(State(state): State<AppState>) -> Response {
    if let Some(closed) = embed_closed(&state) {
        return closed;
    }
    state.0.jobs.cancel();
    Json(json!({ "job": state.0.jobs.snapshot() })).into_response()
}

/// Resolved repository: its root folder and its index.
struct Repo {
    root: PathBuf,
    data_dir: PathBuf,
}

impl Repo {
    fn open(state: &AppState, id: &str) -> Result<Self> {
        let data_dir = state.0.config.data_dir.clone();
        let entry = repos::get(&data_dir, id)?;
        Ok(Self {
            root: PathBuf::from(entry.path),
            data_dir,
        })
    }

    fn index(&self) -> Result<Index> {
        service::open_index_in(&self.data_dir, &self.root)
    }

    fn vault(&self) -> PathBuf {
        self.root.join(VAULT_DIR)
    }
}

/// A registered repository as `GET /v1/repos` lists it. `present` is worked
/// out on each request, on this machine, where the paths are; it is never
/// written to `repos.json`.
#[derive(Serialize)]
struct ListedRepo {
    #[serde(flatten)]
    entry: repos::RepoEntry,
    /// Whether the repository's folder still exists.
    present: bool,
}

async fn list_repos(State(state): State<AppState>) -> Api<Vec<ListedRepo>> {
    blocking(move || {
        // A worktree whose folder went is no repository any more. Only
        // when there is one to forget does this write, under the lock.
        let data_dir = &state.0.config.data_dir;
        let stale = repos::load(data_dir)?
            .iter()
            .any(|e| e.worktree_of.is_some() && !std::path::Path::new(&e.path).is_dir());
        if stale {
            let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
            for entry in repos::prune_worktrees(data_dir)? {
                log::info!("forgot the worktree {}: its folder is gone", entry.name);
            }
        }
        // One that could not be forgotten yet, because its index is still
        // open, is no repository either: it is left out until it goes.
        Ok(repos::load(&state.0.config.data_dir)?
            .into_iter()
            .filter(|e| e.worktree_of.is_none() || std::path::Path::new(&e.path).is_dir())
            .collect::<Vec<_>>()
            .into_iter()
            .map(|entry| ListedRepo {
                present: std::path::Path::new(&entry.path).is_dir(),
                entry,
            })
            .collect())
    })
    .await
}

#[derive(Deserialize)]
struct AddRepo {
    path: String,
}

async fn add_repo(
    State(state): State<AppState>,
    Json(body): Json<AddRepo>,
) -> Api<repos::RepoEntry> {
    blocking(move || {
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        repos::add(&state.0.config.data_dir, &body.path)
    })
    .await
}

async fn get_repo(State(state): State<AppState>, Path(id): Path<String>) -> Api<repos::RepoEntry> {
    blocking(move || repos::get(&state.0.config.data_dir, &id)).await
}

async fn remove_repo(State(state): State<AppState>, Path(id): Path<String>) -> Api<Value> {
    blocking(move || {
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        repos::remove(&state.0.config.data_dir, &id)?;
        Ok(json!({ "removed": id }))
    })
    .await
}

/// When the review mode is [`Mode::ApproveAll`], approve every proposal of
/// the repository that waits, retire proposals included, and index the notes
/// they wrote. The caller holds the write lock. A proposal that cannot be
/// approved stays for a person, and so does any fault: this only logs, so it
/// never fails the request that made the proposals. Returns the proposals it
/// approved, so that the answer to the request can say they are applied and
/// do not wait.
fn approve_everything(state: &AppState, repo: &Repo) -> Vec<explanations::Decided> {
    if proposal_review::load_in(&state.0.config.data_dir) != Mode::ApproveAll {
        return Vec::new();
    }
    let results = explanations::approve_waiting(&repo.root, proposal_review::APPROVE_ALL_BY);
    for failed in results.iter().filter(|r| !r.ok) {
        log::warn!(
            "approve everything left proposal {} to a person: {}",
            failed.id,
            failed.error.as_deref().unwrap_or("it failed")
        );
    }
    let approved: Vec<explanations::Decided> = results.into_iter().filter(|r| r.ok).collect();
    if !approved.is_empty() {
        log::info!("approve everything approved {} proposals", approved.len());
        let indexed = repo
            .index()
            .and_then(|mut index| service::index_notes(&repo.root, &mut index));
        if let Err(e) = indexed {
            log::warn!("could not index the notes the approvals wrote: {e}");
        }
    }
    approved
}

/// Re-index a repository and bring its wiki up to date, holding the write
/// lock. Shared by the update route and the git webhook.
fn run_update(state: &AppState, id: &str) -> Result<cw_wiki::Report> {
    let repo = Repo::open(state, id)?;
    // Before the lock: an update that waits for another one is running too,
    // as far as whoever asked for it can tell.
    let _running = state.0.activity.begin_update(id);
    let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
    let mut report = service::update_in(&repo.data_dir, &repo.root);
    // Only after an update that succeeded, as the command line does. When it
    // failed halfway, what it queued waits for a person.
    if let Ok(report) = &mut report {
        let approved = approve_everything(state, &repo);
        // What was approved at once does not wait: the report says so.
        report.mark_approved(approved.into_iter().filter_map(|done| done.note_path));
    }
    // Still under the lock: a background embedding that stores next sees
    // that the documents changed.
    embed_job::after_update(state, &repo.root);
    // Notes may have come or gone, also when the update failed halfway.
    state.0.activity.notes_changed();
    report
}

async fn update_repo(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cw_wiki::Report> {
    blocking(move || run_update(&state, &id)).await
}

/// Largest webhook body accepted; GitHub caps push payloads at 25 MB.
const WEBHOOK_BODY_LIMIT: usize = 25 * 1024 * 1024;

/// True when the request proves knowledge of the webhook secret: GitHub's
/// `X-Hub-Signature-256` (HMAC-SHA256 of the raw body, hex) or GitLab's
/// `X-Gitlab-Token` (the secret itself).
fn webhook_signed(secret: &str, headers: &HeaderMap, body: &[u8]) -> bool {
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if let Some(signature) = header("x-hub-signature-256") {
        let expected: String = hmac_sha256(secret.as_bytes(), body)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        return signature.strip_prefix("sha256=").is_some_and(|hex| {
            constant_time_eq(hex.to_ascii_lowercase().as_bytes(), expected.as_bytes())
        });
    }
    header("x-gitlab-token")
        .is_some_and(|token| constant_time_eq(token.as_bytes(), secret.as_bytes()))
}

/// Folder names a push payload may refer to: GitHub's `repository.name` and
/// `repository.full_name`, GitLab's `project.name` and
/// `project.path_with_namespace`. Namespaced names contribute their last
/// segment.
fn pushed_names(payload: &Value) -> Vec<String> {
    [
        &payload["repository"]["name"],
        &payload["repository"]["full_name"],
        &payload["project"]["name"],
        &payload["project"]["path_with_namespace"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .filter_map(|name| name.rsplit('/').next())
    .filter(|name| !name.is_empty())
    .map(str::to_lowercase)
    .collect()
}

fn hook_error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

/// Push webhook from a git host: update the wiki of the registered repository
/// whose folder is named like the pushed one. The update runs after the
/// response is sent; a host waits only a few seconds for an answer.
async fn git_hook(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(secret) = state.0.config.webhook_secret.clone() else {
        return hook_error(StatusCode::NOT_FOUND, "webhooks are not enabled");
    };
    if !webhook_signed(&secret, &headers, &body) {
        return hook_error(StatusCode::UNAUTHORIZED, "missing or invalid signature");
    }
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return hook_error(StatusCode::BAD_REQUEST, "the body is not JSON");
    };
    let names = pushed_names(&payload);
    let data_dir = state.0.config.data_dir.clone();
    let matched = tokio::task::spawn_blocking(move || {
        Ok::<_, Error>(
            repos::load(&data_dir)?
                .into_iter()
                .find(|r| names.contains(&r.name.to_lowercase())),
        )
    })
    .await;
    let entry = match matched {
        Ok(Ok(Some(entry))) => entry,
        Ok(Ok(None)) => {
            return hook_error(
                StatusCode::NOT_FOUND,
                "no registered repository matches the pushed one",
            );
        }
        Ok(Err(e)) => return ApiError(e).into_response(),
        Err(e) => return ApiError(Error::external("running a request", e)).into_response(),
    };
    let id = entry.id.clone();
    // Detached on purpose: the outcome is visible in the repository's status.
    log::info!("a push to {id} starts an update");
    tokio::task::spawn_blocking(move || {
        if let Err(e) = run_update(&state, &id) {
            log::warn!("webhook update of {id} failed: {e}");
        }
    });
    (
        StatusCode::ACCEPTED,
        Json(json!({ "repo": entry.id, "status": "update started" })),
    )
        .into_response()
}

async fn workspace_view(State(state): State<AppState>) -> Api<workspace::Workspace> {
    blocking(move || workspace::workspace(&state.0.config.data_dir)).await
}

async fn workspace_contracts(
    State(state): State<AppState>,
) -> Api<workspace::WorkspaceContractsView> {
    blocking(move || workspace::workspace_contracts(&state.0.config.data_dir)).await
}

async fn repo_contracts(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cw_wiki::contracts::RepoContracts> {
    blocking(move || {
        let data_dir = &state.0.config.data_dir;
        workspace::repo_contracts(data_dir, &repos::get(data_dir, &id)?)
    })
    .await
}

async fn reindex_repo(State(state): State<AppState>, Path(id): Path<String>) -> Api<Value> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut index = repo.index()?;
        let facts = service::reindex(&repo.root, &mut index)?;
        Ok(json!({
            "files": facts.files.len(),
            "symbols": facts.symbols.len(),
            "edges": facts.edges.len(),
            "files_with_errors": facts.files_with_errors,
        }))
    })
    .await
}

async fn repo_status(State(state): State<AppState>, Path(id): Path<String>) -> Api<query::Status> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        query::status(&repo.root, &repo.index()?)
    })
    .await
}

async fn repo_overview(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<query::Overview> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        query::overview(&repo.root, &repo.index()?)
    })
    .await
}

async fn list_notes(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<query::NoteInfo>> {
    blocking(move || query::list_notes(&Repo::open(&state, &id)?.root)).await
}

#[derive(Deserialize)]
struct NoteQuery {
    path: String,
}

/// What a read of a note asks for. A write names the note alone.
#[derive(Deserialize)]
struct NoteReadQuery {
    path: String,
    /// `agent` for the view a coding agent gets; the whole note without it.
    /// The app saves what it read, so it must never be given less than the
    /// whole.
    #[serde(default)]
    view: Option<String>,
}

async fn read_note(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<NoteReadQuery>,
) -> Api<query::NoteContent> {
    blocking(move || {
        let view = match q.view.as_deref() {
            None => query::View::Whole,
            Some("agent") => query::View::Agent,
            Some(other) => {
                return Err(cw_core::Error::invalid(format!(
                    "unknown view '{other}'; the only one is 'agent'"
                )));
            }
        };
        query::read_note_as(&Repo::open(&state, &id)?.root, &q.path, view)
    })
    .await
}

#[derive(Deserialize)]
struct NoteBody {
    text: String,
}

async fn write_note(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<NoteQuery>,
    Json(body): Json<NoteBody>,
) -> Api<Value> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        query::write_note(&repo.root, &q.path, &body.text)?;
        service::index_notes(&repo.root, &mut repo.index()?)?;
        state.0.activity.notes_changed();
        Ok(json!({ "saved": q.path }))
    })
    .await
}

/// Which waiting notes a coding agent asks for.
#[derive(Deserialize)]
struct ExplanationsQuery {
    /// Only notes in this folder of the vault.
    #[serde(default)]
    folder: Option<String>,
    /// Only notes about one of these repository files, separated by commas.
    #[serde(default)]
    files: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
    /// Who asks. The notes listed are lent to this agent for a while, and
    /// notes other agents hold are left out.
    #[serde(default)]
    agent: Option<String>,
    /// List every waiting note, held ones marked, and lend none.
    #[serde(default)]
    all: bool,
}

/// The longest agent id accepted.
const MAX_AGENT_LEN: usize = 64;

/// The notes that wait for a coding agent to explain them.
async fn list_explanations(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<ExplanationsQuery>,
) -> Api<explanations::Queue> {
    blocking(move || {
        let agent = match q.agent.as_deref().map(str::trim) {
            None => None,
            Some(agent) if agent.is_empty() || agent.chars().count() > MAX_AGENT_LEN => {
                return Err(Error::invalid(format!(
                    "`agent` must be 1 to {MAX_AGENT_LEN} characters"
                )));
            }
            Some(agent) => Some(agent.to_string()),
        };
        if q.all && agent.is_some() {
            return Err(Error::invalid("`all` and `agent` cannot go together"));
        }
        let root = Repo::open(&state, &id)?.root;
        let mut scope = explanations::Scope {
            folder: q.folder,
            files: q
                .files
                .as_deref()
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|file| !file.is_empty())
                .map(str::to_string)
                .collect(),
            limit: q.limit,
            claimed: Vec::new(),
        };
        // List and lend under one lock, so that two agents never get the
        // same note.
        let mut claims = lock_claims(&state);
        let now = Instant::now();
        if claims.expire(now) {
            state.0.activity.notes_changed();
        }
        if q.all {
            return explanations::every(&root, &claims.others(&id, None));
        }
        scope.claimed = claims.others(&id, agent.as_deref());
        let queue = explanations::queue(&root, &scope)?;
        if let Some(agent) = &agent {
            let listed: Vec<String> = queue.notes.iter().map(|n| n.path.clone()).collect();
            if claims.claim(&id, agent, &listed, now) {
                state.0.activity.notes_changed();
            }
        }
        Ok(queue)
    })
    .await
}

/// What a coding agent needs to explain one note.
async fn read_explanation(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<NoteQuery>,
) -> Api<explanations::Brief> {
    blocking(move || explanations::brief(&Repo::open(&state, &id)?.root, &q.path)).await
}

/// Which note an agent writes, and who it is.
#[derive(Deserialize)]
struct WriteExplanationQuery {
    path: String,
    /// The agent that writes, so that its other claims are renewed.
    #[serde(default)]
    agent: Option<String>,
}

/// Take what a coding agent wrote for one note. Every outcome is an answer
/// with status 200, also the one that lists faults: a client keeps the body
/// of an answer and only one line of an error, and the agent must read each
/// fault to fix it.
async fn write_explanation(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<WriteExplanationQuery>,
    Json(body): Json<explanations::Submission>,
) -> Api<explanations::Outcome> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut outcome = explanations::submit(&repo.root, &q.path, &body)?;
        let indexed = if matches!(outcome, explanations::Outcome::Saved { .. }) {
            repo.index()
                .and_then(|mut index| service::index_notes(&repo.root, &mut index))
                .map(|_| ())
        } else {
            Ok(())
        };
        if let explanations::Outcome::Proposed {
            proposal, approved, ..
        } = &mut outcome
        {
            // Everything that waits is approved, this one included: say so,
            // so that the agent does not report a proposal that waits.
            let done = approve_everything(&state, &repo);
            *approved = done.iter().any(|done| done.id == *proposal);
        }
        // The note is written or queued whatever the index makes of it, so
        // its claim goes and `notes_rev` moves even when indexing failed.
        if let explanations::Outcome::Saved { path, .. }
        | explanations::Outcome::Proposed { path, .. } = &outcome
        {
            // The claims lock inside the write lock, as everywhere.
            let mut claims = lock_claims(&state);
            claims.release(&id, path);
            // A note an agent writes keeps its other claims alive.
            if let Some(agent) = q.agent.as_deref() {
                claims.renew(&id, agent.trim(), Instant::now());
            }
            drop(claims);
            state.0.activity.notes_changed();
        }
        indexed?;
        Ok(outcome)
    })
    .await
}

async fn list_files(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cw_core::FileRecord>> {
    blocking(move || Repo::open(&state, &id)?.index()?.files()).await
}

#[derive(Deserialize)]
struct SymbolsQuery {
    #[serde(default)]
    q: String,
    file: Option<String>,
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    50
}

async fn find_symbols(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<SymbolsQuery>,
) -> Api<Vec<cw_core::Symbol>> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        match &q.file {
            Some(file) => index.symbols_in_file(file),
            None => index.find_symbols(&q.q, q.limit.min(500)),
        }
    })
    .await
}

#[derive(Deserialize)]
struct NameQuery {
    name: String,
}

async fn symbol_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<NameQuery>,
) -> Api<query::SymbolDetail> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        query::symbol_detail(&repo.root, &repo.index()?, &q.name)
    })
    .await
}

#[derive(Deserialize)]
struct TargetQuery {
    target: String,
}

async fn context(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<TargetQuery>,
) -> Api<query::Context> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        query::context(&repo.root, &repo.index()?, &q.target)
    })
    .await
}

#[derive(Deserialize)]
struct PathQuery {
    from: String,
    to: String,
}

async fn dependency_path(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<PathQuery>,
) -> Api<Vec<String>> {
    blocking(move || query::dependency_path(&Repo::open(&state, &id)?.index()?, &q.from, &q.to))
        .await
}

#[derive(Serialize)]
struct GraphNode {
    id: String,
    name: String,
    kind: String,
    file: String,
    x: f32,
    y: f32,
    rank: f64,
    community: usize,
}

#[derive(Serialize)]
struct GraphData {
    nodes: Vec<GraphNode>,
    /// `[source index, target index]` pairs into `nodes`.
    edges: Vec<[u32; 2]>,
}

async fn graph(State(state): State<AppState>, Path(id): Path<String>) -> Api<GraphData> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        let symbols: std::collections::HashMap<String, cw_core::Symbol> = index
            .symbols()?
            .into_iter()
            .map(|s| (s.qualified.clone(), s))
            .collect();
        let mut position = std::collections::HashMap::new();
        let mut nodes = Vec::new();
        for (node, m) in index.metrics()? {
            let Some(symbol) = symbols.get(&node) else {
                continue;
            };
            position.insert(node.clone(), nodes.len() as u32);
            nodes.push(GraphNode {
                id: node,
                name: symbol.name.clone(),
                kind: symbol.kind.as_str().to_string(),
                file: symbol.file.clone(),
                x: m.x,
                y: m.y,
                rank: m.pagerank,
                community: m.community,
            });
        }
        let mut edges: Vec<[u32; 2]> = index
            .edges()?
            .iter()
            .filter(|e| cw_wiki::analyze::DEPENDENCY_KINDS.contains(&e.kind))
            .filter_map(|e| Some([*position.get(&e.src)?, *position.get(&e.dst)?]))
            .collect();
        edges.sort_unstable();
        edges.dedup();
        Ok(GraphData { nodes, edges })
    })
    .await
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    kind: Option<String>,
    #[serde(default = "default_search_limit")]
    limit: usize,
    /// `text` searches the words alone and sends nothing to the embedder:
    /// fast enough to ask again at each pause in typing. Anything else, or
    /// nothing, merges in the embedder's matches.
    #[serde(default)]
    mode: Option<String>,
}

fn default_search_limit() -> usize {
    20
}

async fn search(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<SearchQuery>,
) -> Api<Vec<cw_index::Hit>> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        let (kind, limit) = (q.kind.as_deref(), q.limit.min(100));
        if q.mode.as_deref() == Some("text") {
            cw_wiki::semantic::search_with(&index, None, &q.q, kind, limit)
        } else {
            cw_wiki::semantic::search(&index, &q.q, kind, limit)
        }
    })
    .await
}

#[derive(Deserialize)]
struct AskBody {
    question: String,
}

async fn ask(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AskBody>,
) -> Api<query::Answer> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let index = repo.index()?;
        // The summaries of the notes that match best. Whoever asks is an
        // agent, which reads on from there.
        query::answer(&repo.root, &index, &body.question)
    })
    .await
}

#[derive(Serialize)]
struct ProposalDetail {
    proposal: proposal::Proposal,
    patch: String,
    proposed: String,
    /// The pictures the note would get, for an agent's proposal.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pictures: Vec<cw_illustrate::Picture>,
}

async fn list_proposals(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<proposal::Proposal>> {
    blocking(move || proposal::list(&Repo::open(&state, &id)?.vault())).await
}

async fn get_proposal(
    State(state): State<AppState>,
    Path((id, pid)): Path<(String, String)>,
) -> Api<ProposalDetail> {
    blocking(move || {
        let vault = Repo::open(&state, &id)?.vault();
        Ok(ProposalDetail {
            proposal: proposal::get(&vault, &pid)?,
            patch: proposal::patch_text(&vault, &pid)?,
            proposed: proposal::proposed_text(&vault, &pid)?,
            pictures: cw_illustrate::parse_pictures(&proposal::pictures_text(&vault, &pid)?),
        })
    })
    .await
}

/// What an approval may say beside the proposal's id.
#[derive(Deserialize, Default)]
struct ApproveBody {
    /// For a retire proposal: vault paths of the notes to keep, as history.
    /// The others are deleted.
    #[serde(default)]
    keep: Vec<String>,
}

/// The longest `by` of a reviewer's decision.
const MAX_BY_LEN: usize = 128;

/// The longest reason a reviewer gives for holding a proposal.
const MAX_HOLD_REASON_LEN: usize = 500;

/// `text` on one line: every run of blanks, newlines included, becomes one
/// space, and none is left at either end.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn approve_proposal(
    State(state): State<AppState>,
    Path((id, pid)): Path<(String, String)>,
    body: Option<Json<ApproveBody>>,
) -> Api<proposal::Proposal> {
    blocking(move || {
        let body = body.map(|body| body.0).unwrap_or_default();
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let done = explanations::approve_keeping(&repo.root, &pid, &body.keep)?;
        service::index_notes(&repo.root, &mut repo.index()?)?;
        state.0.activity.notes_changed();
        Ok(done)
    })
    .await
}

async fn reject_proposal(
    State(state): State<AppState>,
    Path((id, pid)): Path<(String, String)>,
) -> Api<proposal::Proposal> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let done = explanations::reject_by(&repo.root, &pid, None)?;
        state.0.activity.notes_changed();
        Ok(done)
    })
    .await
}

/// What a reviewing agent decides about a pending proposal.
#[derive(Deserialize)]
struct ReviewBody {
    /// `approve` or `hold`. A reviewer never rejects.
    decision: String,
    /// Who decides, as `decided_by` names a reviewer.
    by: String,
    /// Why a person has to decide. Required for `hold`.
    #[serde(default)]
    reason: Option<String>,
}

/// A reviewer's decision about a pending proposal, the only route it uses.
/// `approve` writes the proposed text into the note and records `by` as who
/// decided; it is refused for a proposal that deletes notes, whichever client
/// asks. `hold` leaves the proposal pending for a person and records `by`
/// and `reason`; nothing is written to the notes.
async fn review_proposal(
    State(state): State<AppState>,
    Path((id, pid)): Path<(String, String)>,
    Json(body): Json<ReviewBody>,
) -> Api<proposal::Proposal> {
    blocking(move || {
        // One line each, before the length checks: a newline in either would
        // break the line of the Review page that shows it.
        let by = one_line(&body.by);
        if by.is_empty() || by.chars().count() > MAX_BY_LEN {
            return Err(Error::invalid(format!(
                "`by` must be 1 to {MAX_BY_LEN} characters"
            )));
        }
        let hold_reason = match body.decision.as_str() {
            "approve" => None,
            "hold" => {
                let reason = one_line(body.reason.as_deref().unwrap_or(""));
                if reason.is_empty() || reason.chars().count() > MAX_HOLD_REASON_LEN {
                    return Err(Error::invalid(format!(
                        "`reason` must be 1 to {MAX_HOLD_REASON_LEN} characters"
                    )));
                }
                Some(reason)
            }
            other => {
                return Err(Error::invalid(format!(
                    "unknown decision '{other}'; a reviewer uses 'approve' or 'hold'"
                )));
            }
        };
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let done = match hold_reason {
            Some(reason) => {
                explanations::hold(&repo.root, &pid, proposal::Held::now(&by, &reason))?
            }
            None => {
                let pending = proposal::get(&repo.vault(), &pid)?;
                if pending.kind == proposal::ProposalKind::Retire {
                    return Err(Error::invalid(
                        "a reviewer cannot approve a proposal that deletes notes; hold it for a person",
                    ));
                }
                let done = explanations::approve_keeping_by(&repo.root, &pid, &[], Some(&by))?;
                service::index_notes(&repo.root, &mut repo.index()?)?;
                done
            }
        };
        state.0.activity.notes_changed();
        Ok(done)
    })
    .await
}

#[derive(Deserialize)]
struct DecideBody {
    decision: String,
    ids: Vec<String>,
}

/// Approve or reject several proposals at once. Each gets its own result, so
/// one that cannot be decided does not stop the others.
async fn decide_proposals(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<DecideBody>,
) -> Api<Value> {
    blocking(move || {
        let decision = match body.decision.as_str() {
            "approve" => explanations::Decision::Approve,
            "reject" => explanations::Decision::Reject,
            other => {
                return Err(Error::invalid(format!(
                    "unknown decision '{other}'; use 'approve' or 'reject'"
                )));
            }
        };
        if body.ids.is_empty() {
            return Err(Error::invalid("no proposals named"));
        }
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let results = explanations::decide_all(&repo.root, decision, &body.ids);
        if decision == explanations::Decision::Approve && results.iter().any(|r| r.ok) {
            service::index_notes(&repo.root, &mut repo.index()?)?;
        }
        Ok(json!({ "results": results }))
    })
    .await
}

/// Commit history per file: authors, bus factor and change partners.
async fn history(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cw_wiki::gitintel::GitIntel> {
    blocking(move || cw_wiki::gitintel::load(&Repo::open(&state, &id)?.index()?)).await
}

#[derive(Deserialize)]
struct LimitQuery {
    #[serde(default = "default_search_limit")]
    limit: usize,
}

async fn hotspots(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<LimitQuery>,
) -> Api<Vec<cw_wiki::gitintel::Hotspot>> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        let intel = cw_wiki::gitintel::load(&index)?;
        cw_wiki::gitintel::hotspots(&index, &intel, q.limit.min(200))
    })
    .await
}

#[derive(Deserialize)]
struct FileQuery {
    path: String,
}

async fn file_risk(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<FileQuery>,
) -> Api<cw_wiki::gitintel::FileRisk> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        let intel = cw_wiki::gitintel::load(&index)?;
        cw_wiki::gitintel::file_risk(&index, &intel, &q.path.replace('\\', "/"))
    })
    .await
}

async fn blast_radius(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<FileQuery>,
) -> Api<cw_wiki::gitintel::BlastRadius> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        cw_wiki::gitintel::blast_radius(&index, &q.path.replace('\\', "/"))
    })
    .await
}

#[derive(Deserialize, Default)]
struct ChangeBody {
    /// Changed files; when empty, the working tree's changes are used.
    #[serde(default)]
    files: Vec<String>,
}

async fn change_risk(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<ChangeBody>>,
) -> Api<cw_wiki::gitintel::ChangeRisk> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let index = repo.index()?;
        let intel = cw_wiki::gitintel::load(&index)?;
        let mut files = body.map(|b| b.0.files).unwrap_or_default();
        if files.is_empty() {
            files = cw_wiki::gitintel::working_tree_changes(&repo.root);
        }
        let files: Vec<String> = files.iter().map(|f| f.replace('\\', "/")).collect();
        cw_wiki::gitintel::change_risk(&index, &intel, &files)
    })
    .await
}

async fn dead_code(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cw_wiki::health::DeadSymbol>> {
    blocking(move || cw_wiki::health::dead_code(&Repo::open(&state, &id)?.index()?)).await
}

async fn doc_drift(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cw_wiki::health::DocReport> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cw_wiki::health::doc_drift(&repo.root, &repo.index()?)
    })
    .await
}

async fn file_health(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cw_wiki::health::FileHealth>> {
    blocking(move || cw_wiki::health::file_health(&Repo::open(&state, &id)?.index()?)).await
}

async fn list_decisions(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cw_wiki::decisions::Decision>> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cw_wiki::decisions::list(&repo.root, &repo.index()?)
    })
    .await
}

#[derive(Deserialize)]
struct NewDecision {
    title: String,
}

async fn create_decision(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<NewDecision>,
) -> Api<Value> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let path = cw_wiki::decisions::create(&repo.root, &body.title)?;
        Ok(json!({ "path": path }))
    })
    .await
}

async fn why(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<TargetQuery>,
) -> Api<cw_wiki::decisions::Why> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cw_wiki::decisions::why(&repo.root, &repo.index()?, &q.target)
    })
    .await
}

async fn test_map(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cw_wiki::testmap::TestMap> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let mut map = cw_wiki::testmap::test_map(&repo.root, &repo.index()?)?;
        // A vault that cannot be read leaves the files without a note.
        if let Ok(meta) = cw_vault::VaultMeta::load(&repo.vault()) {
            cw_wiki::suites::name_notes(&meta, &mut map.test_files, &mut []);
        }
        Ok(map)
    })
    .await
}

async fn impacted_tests(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<ChangeBody>>,
) -> Api<cw_wiki::testmap::Impact> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let mut files = body.map(|b| b.0.files).unwrap_or_default();
        if files.is_empty() {
            files = cw_wiki::gitintel::working_tree_changes(&repo.root);
        }
        let mut impact = cw_wiki::testmap::impacted_tests(&repo.root, &repo.index()?, &files)?;
        if let Ok(meta) = cw_vault::VaultMeta::load(&repo.vault()) {
            cw_wiki::suites::name_notes(&meta, &mut [], &mut impact.test_files);
        }
        Ok(impact)
    })
    .await
}

/// Coverage imported earlier; without one, a report found in a conventional
/// place in the repository is read but not stored.
async fn coverage(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<LimitQuery>,
) -> Api<cw_wiki::coverage::CoverageReport> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let index = repo.index()?;
        let data = match cw_wiki::coverage::load(&index)? {
            Some(data) => data,
            None => cw_wiki::coverage::import(&repo.root, &index, None)?,
        };
        cw_wiki::coverage::report(&index, &data, q.limit.min(200))
    })
    .await
}

#[derive(Deserialize, Default)]
struct CoverageBody {
    /// Report path relative to the repository root. When neither this nor
    /// `text` is given, conventional locations are tried.
    report: Option<String>,
    /// Report content, for a backend that cannot see the file.
    text: Option<String>,
    #[serde(default = "default_search_limit")]
    limit: usize,
}

async fn import_coverage(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<CoverageBody>>,
) -> Api<cw_wiki::coverage::CoverageReport> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let body = body.map(|b| b.0).unwrap_or_default();
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let index = repo.index()?;
        let data = match (&body.text, &body.report) {
            (Some(text), _) => cw_wiki::coverage::import_text(&index, text, "inline")?,
            (None, Some(report)) => {
                // The API reads files inside the repository only.
                let rel = std::path::Path::new(report);
                let inside = rel.components().all(|c| {
                    matches!(
                        c,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                });
                if !inside {
                    return Err(Error::invalid(
                        "`report` must be a path inside the repository",
                    ));
                }
                cw_wiki::coverage::import(&repo.root, &index, Some(rel))?
            }
            (None, None) => cw_wiki::coverage::import(&repo.root, &index, None)?,
        };
        cw_wiki::coverage::save(&index, &data)?;
        cw_wiki::coverage::report(&index, &data, body.limit.min(200))
    })
    .await
}

#[derive(Deserialize)]
struct SecurityQuery {
    /// Lowest level to return: `note`, `warning` or `error`.
    level: Option<String>,
}

async fn security(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<SecurityQuery>,
) -> Api<Vec<cw_wiki::security::SecurityFinding>> {
    blocking(move || {
        let floor = match q.level.as_deref() {
            None | Some("") => cw_wiki::ci::Level::Note,
            Some(text) => cw_wiki::ci::Level::parse(text).ok_or_else(|| {
                Error::invalid(format!(
                    "unknown level '{text}'; use note, warning or error"
                ))
            })?,
        };
        let repo = Repo::open(&state, &id)?;
        let mut findings = cw_wiki::security::scan(&repo.root, &repo.index()?)?;
        findings.retain(|f| f.level >= floor);
        Ok(findings)
    })
    .await
}

async fn refactor(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<LimitQuery>,
) -> Api<Vec<cw_wiki::refactor::Suggestion>> {
    blocking(move || {
        let mut plan = cw_wiki::refactor::plan(&Repo::open(&state, &id)?.index()?)?;
        plan.truncate(q.limit.min(200));
        Ok(plan)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: Duration = Duration::from_millis(5);

    #[test]
    fn failures_stand_out_and_routine_requests_stay_quiet() {
        assert_eq!(
            request_level(
                "/v1/repos/a1/update",
                StatusCode::INTERNAL_SERVER_ERROR,
                FAST
            ),
            log::Level::Warn
        );
        assert_eq!(
            request_level("/v1/repos", StatusCode::UNAUTHORIZED, FAST),
            log::Level::Info
        );
        assert_eq!(
            request_level("/v1/repos/a1/update", StatusCode::OK, SLOW_REQUEST),
            log::Level::Info
        );
        assert_eq!(
            request_level("/v1/repos/a1/notes", StatusCode::OK, FAST),
            log::Level::Debug
        );
        // Clients poll the health check; even a slow one is routine.
        assert_eq!(
            request_level("/v1/health", StatusCode::OK, SLOW_REQUEST),
            log::Level::Debug
        );
        assert_eq!(
            request_level("/v1/health", StatusCode::SERVICE_UNAVAILABLE, FAST),
            log::Level::Warn
        );
    }

    #[test]
    fn a_request_is_traced_by_its_route_and_polls_are_not() {
        assert_eq!(
            trace_name("GET", Some("/v1/repos/{id}/search")).as_deref(),
            Some("GET /v1/repos/{id}/search")
        );
        assert_eq!(trace_name("GET", Some("/v1/status")), None);
        assert_eq!(trace_name("GET", Some("/v1/health")), None);
        // A request no route matched.
        assert_eq!(trace_name("GET", None), None);
    }

    /// The trace layer sits on the outer router, which has the token-guarded
    /// routes nested under `/v1`: it must see their whole route, not the
    /// nest's.
    #[tokio::test]
    async fn the_outer_layer_sees_the_route_of_a_nested_request() {
        use std::sync::{Arc, Mutex};
        use tower::ServiceExt as _;

        let seen = Arc::new(Mutex::new(None::<String>));
        let record = {
            let seen = seen.clone();
            move |request: Request, next: Next| {
                let seen = seen.clone();
                async move {
                    *seen.lock().unwrap() = request
                        .extensions()
                        .get::<MatchedPath>()
                        .map(|path| path.as_str().to_string());
                    next.run(request).await
                }
            }
        };
        let inner = Router::new().route("/repos/{id}/notes", get(|| async { "ok" }));
        let app = Router::new()
            .route("/v1/health", get(|| async { "ok" }))
            .nest("/v1", inner)
            .layer(middleware::from_fn(record));

        let request = axum::http::Request::get("/v1/repos/a1/notes?name=secret")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            seen.lock().unwrap().as_deref(),
            Some("/v1/repos/{id}/notes")
        );
    }
}
