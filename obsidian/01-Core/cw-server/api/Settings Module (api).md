---
tags: [core, cw-server, module]
---

# Settings Module (api)

> Settings and the embedding job.

## Source

- `crates/cw-server/src/api/settings.rs` — module `cw_server::api::settings`

## How it works

What the functions of this module call:

1. `read_settings` calls `blocking` in [[Api Module]], then `describe` in [[Settings Module (cw-server)]].
2. `write_settings` calls `blocking` in [[Api Module]], then `change` in [[Settings Module (cw-server)]].
3. `test_embedder` calls `blocking` in [[Api Module]], then `test_embedder` in [[Settings Module (cw-server)]].
4. `embed_models` calls `blocking` in [[Api Module]], then `embed_models` in [[Settings Module (cw-server)]].
5. `read_embed_job` calls `embed_closed`.

2 more entry points: `reembed`, `cancel_embed_job`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

## See also

- [[_index]]
- [[cw-server]]
