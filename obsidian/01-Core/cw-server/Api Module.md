---
tags: [core, cw-server, module]
---

# Api Module

> Routes and handlers.

## What it does

This is the HTTP face of the backend. `routes` builds one axum router with every `/v1` endpoint: repositories, notes, search, graph, risk, health, proposals, settings and embedding jobs. The app, the MCP bridge and the git webhook all call it. Each handler opens the repository, does the work and returns JSON.

## Source

- `crates/cw-server/src/api.rs` — module `cw_server::api`

## How it works

`routes` makes two groups. The protected group sits under `/v1` behind `require_token`, which wants an `Authorization: Bearer` token and compares it in constant time. A request that also carries the MCP client header counts as a bridge call, and only after the token passed. Outside that layer sit `/v1/health` and `/v1/hooks/git`. The webhook proves itself by signature instead.

The whole router is wrapped by `log_request` and `trace_request`. The log shows method, path, status and time, never the query, headers or body. `request_level` picks the level: a server error is Warn, a refused or slow request (1 second or more) is Info, and the rest, with `/v1/health`, is Debug. The trace is a Sentry transaction, started only while error reports are on. It is named by method and route, never by path, and skips `/v1/health` and `/v1/status`, which clients poll.

Handlers do blocking work (SQLite, files, parsing) through `blocking`, which uses `spawn_blocking`. Errors become JSON `{error}` with 404, 400 or 500.

Writes take the shared write lock. `run_update` registers a running update first, so a waiting update still shows as running, then takes the lock, updates, runs `embed_job::after_update`, and calls `notes_changed`. `list_repos` also forgets a linked worktree whose folder is gone.

`backend_status` answers `/v1/status`: the activity report, the embedding job as `model_job`, the pending proposals per repository, and `notes_rev`, a counter that tells a client when to list waiting notes again.

`git_hook` checks the secret (GitHub HMAC or GitLab token), matches the pushed repository name to a registered folder name, and answers 202. The update runs detached afterwards, because git hosts wait only seconds.

The explanation routes let agents list and write waiting notes. Listing and lending happen under one claims lock, so two agents never get the same note. See [[Claims]] and [[Activity]].

## Items

- `blocking` — run blocking work (SQLite, file I/O, parsing) off the async runtime.
- `const SLOW_REQUEST: Duration` — A request that takes longer than this is logged at Info.
- `fn request_level(path: &str, status: StatusCode, elapsed: Duration) -> log::Level` — the level a finished request is logged at. Failures of the backend stand out; refused and slow requests are kept; the rest, and the health checks clients poll with, show only at Debug.
- `async fn log_request(request: Request, next: Next) -> Response` — log each request: method, path, status and time. Never the query, the headers or the body, which carry search text, notes and the token.
- `const UNTRACED: [&str; 2]` — routes that clients poll every few seconds. Traced, they would bury the requests worth looking at.
- `fn trace_name(method: &str, route: Option<&str>) -> Option<String>` — the name a request is traced under: its method and its route, never its path, which holds ids and names. `None` for a request that is not traced.
- `async fn trace_request(request: Request, next: Next) -> Response` — trace each request in Sentry while error reports are on, as a transaction named by `trace_name`. Like the log, it records no query, headers or body; an error reported while the request runs is tied to it.
- `pub fn routes(state: AppState) -> Router` — public function, returns `Router`; called by `router`, `serve`.
- `fn lock_claims(state: &AppState) -> std::sync::MutexGuard<'_, crate::claims::Claims>` — the claims on waiting notes. Take it inside the write lock, never the other way round, and hold it briefly.
- `async fn backend_status(State(state): State<AppState>) -> Json<Value>` — what the backend is doing: the wiki updates that are running, whoever started them, and when an agent's MCP bridge last called. The app shows it in its tray icon. Unlike `/v1/health` it needs the token.
- `pending_proposals` — find the pending proposals of each registered repository, by repository id, and tell their ids to `found`: `None` for one whose folder is gone or whose vault cannot be read.
- `async fn shutdown(State(state): State<AppState>) -> (StatusCode, Json<Value>)` — stop the backend once the requests already running are done. The app calls this before an update replaces the programs; a client that needs a backend afterwards starts a new one.

And 5 more private items with no comment.

Submodules: [[Analysis Module (api)]], [[Notes Module (api)]], [[Query Module (api)]], [[Repos Module (api)]], [[Review Module (api)]], [[Settings Module (api)]].

## Depends on

- [[Analysis Module (api)]] — uses `blast_radius`, `change_risk`, `coverage`, `create_decision`
- [[Repos Module (api)]] — uses `WEBHOOK_BODY_LIMIT`, `add_repo`, `get_repo`, `git_hook`
- [[Notes Module (api)]] — uses `list_explanations`, `list_notes`, `read_explanation`, `read_note`
- [[Query Module (api)]] — uses `ask`, `context`, `dependency_path`, `find_symbols`
- [[Settings Module (api)]] — uses `cancel_embed_job`, `embed_models`, `read_embed_job`, `read_settings`
- [[Review Module (api)]] — uses `approve_proposal`, `decide_proposals`, `get_proposal`, `list_proposals`
- [[cw-core]] — uses `CLIENT_HEADER`, `MCP_CLIENT`, `VAULT_DIR`, `VERSION`
- [[Activity]] — uses `bridge_called`, `notes_changed`, `report`

## Used by

- [[Analysis Module (api)]] — from `blast_radius`, `change_risk`, `coverage`, `create_decision`
- [[Repos Module (api)]] — from `add_repo`, `get_repo`, `git_hook`, `hook_error`
- [[Notes Module (api)]] — from `list_explanations`, `list_notes`, `read_explanation`, `read_note`
- [[Query Module (api)]] — from `ask`, `context`, `dependency_path`, `find_symbols`
- [[Settings Module (api)]] — from `cancel_embed_job`, `embed_closed`, `embed_models`, `read_embed_job`
- [[Review Module (api)]] — from `approve_proposal`, `decide_proposals`, `get_proposal`, `list_proposals`
- [[cw-server]] — from `router`, `serve`

## Tested by

3 tests inline in `crates/cw-server/src/api.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --lib api::tests::
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

Small tests inside `crates/cw-server/src/api.rs` pin the log level of a request (failures loud, polled requests quiet) and the trace name (route, never path, no trace for polls). The rest are end to end: [[Tests of cw-server (api.rs)]] and [[Tests of cw-server]] send real HTTP requests to the router with temporary repositories.

They hold in place what the API promises:

- Only `/v1/health` is open. Every other route, shutdown included, needs the token, and the status counts only bridge calls made with the token. The shutdown route also ends a running `serve`.
- The status lists an update only while it runs, even one that failed, and leaves out a repository whose folder is gone.
- Settings start at their defaults, a saved setting takes effect, a key is never shown, and a server that listens beyond this machine takes no changes and answers no embedding job route.
- The repository flow works end to end: listing with a present flag, a missing note answers not found, a note from a newer version does not hide the others, a linked worktree is filed under its repository and forgotten when gone. A search with no kind answers with notes, symbols and files together, and the text typed as a note's title lists that note first.
- The git webhook is off without a secret and updates the matching repository when the signature is right.
- Agents are lent waiting notes one at a time. A saved note frees its claim and moves `notes_rev`.
- Proposals are counted per repository and approved or rejected in batches.
- The embedding job runs one at a time, can be cancelled, reports why it failed and starts again.

Unprotected: the lock order, the constant-time token comparison, the webhook size limit, the GitLab token path, and slow-request timing.

## Gotchas

- Lock order matters. Take the claims lock inside the write lock, never the other way round, and hold it briefly.
- Never add the query, headers or body to `log_request` or `trace_request`. They hold search text, notes and the bearer token.
- `backend_status` uses `try_lock` on the claims, so it never waits. If a lister holds them, expiry is skipped.
- `/v1/status` never fails and never waits long for the proposal count. A slow count is left out of that answer.
- `write_explanation` answers 200 for every outcome, even a list of faults, because a client keeps only one line of an error.
- The embedding routes answer 403 when settings are not writable here, meaning the backend listens beyond this machine.
- The webhook body is limited to 25 MB.
- Without a webhook secret, the hook answers 404 as if it did not exist.
- `present` in the repo list is worked out per request and never saved.

## See also

- [[_index]]
- [[cw-server]]
