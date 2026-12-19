---
tags: [core, cw-server, module]
---

# Settings Module (api)

> Settings and the embedding job.

## What it does

This module holds the HTTP routes for the backend's settings and for the background embedding job. The app's settings page reads and changes settings, tests whether the embedder answers, lists the models the embedder's server offers, and starts, watches or cancels an embedding job.

## Source

- `crates/cw-server/src/api/settings.rs` — module `cw_server::api::settings`

## How it works

`read_settings` returns the settings in effect with each value's origin and no secret. `write_settings` answers 403 when the server is not writable, otherwise calls `settings::change`. `test_embedder` and `embed_models` always answer 200: a failure is reported in the body, so the page can show it.

The three job routes, `read_embed_job`, `reembed` and `cancel_embed_job`, first call `embed_closed`, which answers 403 when settings are not writable. `reembed` calls `embed_job::start` and answers 202 with the job as it starts, and a refusal when a job already runs. `cancel_embed_job` asks the running job to stop and returns the snapshot. Stored vectors stay and the next job goes on from there.

## Items

- `pub(super) async fn read_settings(State(state): State<AppState>) -> Api<Value>` — the settings in effect: each with its value and where that comes from. No secret is in it.
- `write_settings` — change saved settings and answer with the new description. Refused by a server that listens beyond this machine (`ServerConfig::settings_writable`).
- `pub(super) async fn test_embedder(State(state): State<AppState>) -> Api<Value>` — have the embedder of semantic search embed one word and report whether it answered. Always 200: an embedder that refuses is reported in the body.
- `pub(super) async fn embed_models(State(state): State<AppState>) -> Api<Value>` — the models the chosen embedder's server offers. Always 200: a server that does not answer is reported in the body.
- `fn embed_closed(state: &AppState) -> Option<Response>` — the answer of every embedding job route on a backend that listens beyond this machine. The job runs on the backend's machine and calls the model server its settings name; like the settings, that is decided there.
- `pub(super) async fn read_embed_job(State(state): State<AppState>) -> Response` — the background embedding job that runs, or the last that ran.
- `pub(super) async fn reembed(State(state): State<AppState>) -> Response` — embed what waits, with the embedder in use. Answers 202 with the job as it starts; its progress is in `GET /v1/embed/job`.
- `pub(super) async fn cancel_embed_job(State(state): State<AppState>) -> Response` — stop the running job. What it embedded stays, and the next job goes on from there.

## Depends on

- [[Settings Module (cw-server)]] — uses `change`, `describe`, `embed_models`, `test_embedder`
- [[Api Module]] — uses `Api`, `blocking`, `into_response`
- [[Jobs (cw-server)]] — uses `cancel`, `snapshot`
- [[Embed Job Module]] — uses `start`
- [[AppState]] — uses `AppState`

## Used by

- [[Api Module]] — from `routes`

## Tested by

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

The embed job tests check that a backend that listens beyond this machine answers 403 on every job route and starts nothing, that a job can be started, cancelled and started again after a failure, that only one runs at a time, and that the job shows in the status only while it runs. They also check that a successful embedder Test starts the embedding again. `crates/cw-server/tests/api/repos.rs` does not touch these routes.

The settings routes are held by the settings file of the API suite: the token is needed, a change is saved or refused without side effects, a server that listens beyond this machine answers 403 to a change, the embedder Test and the model list report a failure in the body with status 200, and the model list route answers for a down server and for the local embedder. The settings written in that file are visible in the answers of these routes.

Left unprotected: that `cancel_embed_job` leaves the stored vectors in place is checked only by the job program, not by a direct test of the route.

## Gotchas

- A server that listens beyond this machine is read-only for settings and closed for the job routes, because both decide which model server the machine calls, and a holder of the token could otherwise redirect the API key.
- `test_embedder` and `embed_models` answer 200 even on failure; read the body, not the status.
- Cancelling keeps the vectors already stored.

## See also

- [[_index]]
- [[cw-server]]
