//! Routes and handlers.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, MatchedPath, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use cl_core::hash::{constant_time_eq, hmac_sha256};
use cl_core::proposal_review::{self, Mode};
use cl_core::{Error, Result, VAULT_DIR};
use cl_index::Index;
use cl_telemetry::sentry::{self, SentryFutureExt as _};
use cl_vault::proposal;
use cl_wiki::{explanations, service};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{AppState, embed_job, pending, workspace};

mod analysis;
mod features;
mod notes;
mod query;
mod repos;
mod review;
mod settings;
#[cfg(test)]
mod tests;

use self::{analysis::*, features::*, notes::*, query::*, repos::*, review::*, settings::*};

struct ApiError(Error);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            Error::NotFound(_) => StatusCode::NOT_FOUND,
            Error::Invalid(_) => StatusCode::BAD_REQUEST,
            // No failure of the backend: neither an error in the log nor an
            // error report.
            Error::Busy(_) => StatusCode::TOO_MANY_REQUESTS,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status.is_server_error() {
            // At Error, a failure of the backend is an error report too.
            log::error!("request failed: {}", self.0);
        }
        // A request refused for its data says why in words a user reads in
        // a banner.
        (status, Json(json!({ "error": self.0.user_message() }))).into_response()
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
            let from_bridge = [cl_core::CLIENT_HEADER, cl_core::LEGACY_CLIENT_HEADER]
                .into_iter()
                .filter_map(|name| request.headers().get(name))
                .any(|client| client.as_bytes() == cl_core::MCP_CLIENT.as_bytes());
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
        StatusCode::TOO_MANY_REQUESTS => SpanStatus::ResourceExhausted,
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
    let Some(name) = name.filter(|_| cl_telemetry::sending()) else {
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
    traced.bind_hub(cl_telemetry::task_hub()).await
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
        .route("/repos/{id}/backstage", put(place_folder))
        .route(
            "/repos/{id}/features",
            get(list_features).put(write_features),
        )
        .route("/repos/{id}/features/brief", get(features_brief))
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
    Json(json!({ "status": "ok", "name": "codelore", "version": cl_core::VERSION }))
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
    // A vault written without the backend (`codelore update` on the command
    // line, a `git pull`) moves no counter by itself, so look at each
    // manifest first. This runs before the report is built, so that the
    // answer already counts a change this very request found. The backend's
    // own writes change the file too: one of its changes can move the counter
    // twice, which only makes a client read its list once more. The file
    // system work is not waited for longer than `pending::WAIT`; on a timeout
    // it ends in the background and the next status counts it.
    let data_dir = state.0.config.data_dir.clone();
    let watched = state.clone();
    let check = tokio::task::spawn_blocking(move || {
        for entry in crate::repos::load(&data_dir).unwrap_or_default() {
            watched
                .0
                .activity
                .look_at_vault(&entry.id, &PathBuf::from(&entry.path));
        }
    });
    let _ = tokio::time::timeout(pending::WAIT, check).await;
    let mut report = state.0.activity.report();
    // The background embedding job that runs, or null. The field keeps its
    // old name, so that older and newer clients read it alike.
    report["model_job"] = state.0.jobs.status();
    // The calls of note writers that wait for their turn: a backend that has
    // some is busy, not broken.
    report["note_calls"] = state.0.notes.report();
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
    for entry in crate::repos::load(data_dir).unwrap_or_default() {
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
