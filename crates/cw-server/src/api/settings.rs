//! Settings and the embedding job.

use super::*;

/// The settings in effect: each with its value and where that comes from. No
/// secret is in it.
pub(super) async fn read_settings(State(state): State<AppState>) -> Api<Value> {
    blocking(move || Ok(crate::settings::describe(&state))).await
}

/// Change saved settings and answer with the new description. Refused by a
/// server that listens beyond this machine (`ServerConfig::settings_writable`).
pub(super) async fn write_settings(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Response {
    if !state.0.config.settings_writable {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "this backend takes its settings from its own environment variables; they cannot be changed from another machine"
            })),
        )
            .into_response();
    }
    blocking(move || crate::settings::change(&state, &body))
        .await
        .into_response()
}

/// Have the embedder of semantic search embed one word and report whether
/// it answered. Always 200: an embedder that refuses is reported in the body.
pub(super) async fn test_embedder(State(state): State<AppState>) -> Api<Value> {
    blocking(move || Ok(crate::settings::test_embedder(&state))).await
}

/// The models the chosen embedder's server offers. Always 200: a server that
/// does not answer is reported in the body.
pub(super) async fn embed_models(State(state): State<AppState>) -> Api<Value> {
    blocking(move || Ok(crate::settings::embed_models(&state))).await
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
pub(super) async fn read_embed_job(State(state): State<AppState>) -> Response {
    if let Some(closed) = embed_closed(&state) {
        return closed;
    }
    Json(json!({ "job": state.0.jobs.snapshot() })).into_response()
}

/// Embed what waits, with the embedder in use. Answers 202 with the job as
/// it starts; its progress is in `GET /v1/embed/job`.
pub(super) async fn reembed(State(state): State<AppState>) -> Response {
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
pub(super) async fn cancel_embed_job(State(state): State<AppState>) -> Response {
    if let Some(closed) = embed_closed(&state) {
        return closed;
    }
    state.0.jobs.cancel();
    Json(json!({ "job": state.0.jobs.snapshot() })).into_response()
}
