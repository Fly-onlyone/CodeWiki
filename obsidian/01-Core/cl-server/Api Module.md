---
tags: [core, cl-server, module]
---

# Api Module

> Routes and handlers.

## What it does

This is the HTTP face of the backend. `routes` builds one axum router with every `/v1` endpoint: repositories, notes, search, graph, risk, health, proposals, settings and embedding jobs. The app, the MCP bridge and the git webhook all call it. Each handler opens the repository, does the work and returns JSON.

## Source

- `crates/cl-server/src/api.rs` — module `cl_server::api`

## How it works

`routes` makes two groups. The protected group sits under `/v1` behind `require_token`, which wants an `Authorization: Bearer` token and compares it in constant time. A request that also carries the MCP client header, under its current or its legacy name, counts as a bridge call, and only after the token passed. Outside that layer sit `/v1/health` and `/v1/hooks/git`. The webhook proves itself by signature instead.

The whole router is wrapped by `log_request` and `trace_request`. The log shows method, path, status and time, never the query, headers or body. `request_level` picks the level: a server error is Warn, a refused or slow request (1 second or more) is Info, the rest is Debug. The trace is a Sentry transaction, only while error reports are on, named by method and route. It skips `/v1/health` and `/v1/status`.

Handlers do blocking work through `blocking`, which uses `spawn_blocking`. An error becomes JSON `{error}` through `ApiError`: not found is 404, invalid data is 400, busy is 429, anything else is 500 and is logged at Error.

Writes take the shared write lock. The note writers' calls first take a place in the gate (see [[Gate Module]]) and are answered busy when none comes free in time. The app's own list of all waiting notes takes no place. A client's common reads do not wait for a sync: adding a project that is already listed answers without the lock, and the repository list only tidies gone worktrees when the lock is free.

`backend_status` answers `/v1/status`. It expires claims that ran out without waiting for their lock, looks at the manifest file of every registered vault under a timeout of `pending::WAIT`, then adds the embedding job, `note_calls` and the pending proposals per repository. See [[Claims]] and [[Activity]].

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
- [[Notes Module (api)]] — uses `list_explanations`, `list_notes`, `place_folder`, `read_explanation`
- [[Query Module (api)]] — uses `ask`, `context`, `dependency_path`, `find_symbols`
- [[Settings Module (api)]] — uses `cancel_embed_job`, `embed_models`, `read_embed_job`, `read_settings`
- [[Review Module (api)]] — uses `approve_proposal`, `decide_proposals`, `get_proposal`, `list_proposals`
- [[cl-core]] — uses `CLIENT_HEADER`, `LEGACY_CLIENT_HEADER`, `MCP_CLIENT`, `VAULT_DIR`
- [[Error]] — uses `Error`, `external`, `user_message`

## Used by

- [[Analysis Module (api)]] — from `blast_radius`, `change_risk`, `coverage`, `create_decision`
- [[Repos Module (api)]] — from `add_repo`, `get_repo`, `git_hook`, `hook_error`
- [[Notes Module (api)]] — from `list_explanations`, `list_notes`, `place_folder`, `read_explanation`
- [[Query Module (api)]] — from `ask`, `context`, `dependency_path`, `find_symbols`
- [[Settings Module (api)]] — from `cancel_embed_job`, `embed_closed`, `embed_models`, `read_embed_job`
- [[Review Module (api)]] — from `approve_proposal`, `decide_proposals`, `get_proposal`, `list_proposals`
- [[cl-server]] — from `router`, `serve`

## Tested by

8 tests in `crates/cl-server/src/api/tests.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --lib api::tests::
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

Small tests in `crates/cl-server/src/api/tests.rs` pin the log level of a request, the trace name (route, never path, no trace for polls), and that the outer layer sees the full route of a nested request. Its flood tests hold that a writer holding the lock does not delay a listed project being found, a missing folder being refused, or the repository list. A submission that cannot run is answered 429 and changes nothing, and syncs that waited together run once.

The rest are end to end: [[Tests of cl-server (api.rs)]] and [[Tests of cl-server]] send requests to the router with temporary repositories. They hold in place what the API promises:

- Only `/v1/health` is open. It answers the status, the name `codelore` and the version. Every other route needs the token, and the status counts only bridge calls made with it, an old CodeWiki bridge included. The shutdown route ends a running `serve`.
- The status lists an update only while it runs, and leaves a repository whose folder is gone out of the proposals.
- A backend that listens beyond this machine answers no embedding job route (403).
- The repository flow works end to end: listing, reading notes whole or cut for an agent, search, an edited note proposed and approved, linked worktrees.
- The webhook is off without a secret and refuses bad signatures.
- The embedding job runs one at a time, can be cancelled and reports why it failed.

Unprotected: the lock order, the constant-time token comparison and the webhook size limit.

## Gotchas

- Lock order matters. A gate place comes first, then the write lock, and the claims lock only inside it, briefly.
- Never add the query, headers or body to `log_request` or `trace_request`. They hold search text, notes and the bearer token.
- A 400 or 429 answer has no prefix such as `invalid data:`, so a client that matches on it will not find it. A 500 keeps the full text of its error.
- A busy answer (429) is not a failure: it is not logged at Error and nothing was changed, so the call can be made again.
- `backend_status` uses `try_lock` on the claims, so it never waits. If a lister holds them, expiry is skipped.
- `/v1/status` never fails and never waits long. A slow look at the vaults or a slow proposal count is cut off at `pending::WAIT` and goes on in the background.
- The backend's own writes can move `notes_rev` twice, so a client reads its list once more.
- `write_explanation` answers 200 for every outcome, even a list of faults, because a client keeps only one line of an error.
- The embedding routes answer 403 when settings are not writable here, meaning the backend listens beyond this machine.
- Without a webhook secret, the hook answers 404 as if it did not exist.

## See also

- [[_index]]
- [[cl-server]]
