---
tags: [integration]
---

# axum

> axum is the web framework behind the CodeLore backend.

## What it does

axum is the web framework behind the CodeLore backend. It maps each HTTP route to a handler function, passes shared state to the handlers, and wraps routes in middleware. The backend serves data only, as JSON. The app, the MCP bridge and a git host are its clients.

## Used for

Imported by 5 source files. Main users:

- [[cl-server]] — imports `Router`, `body::Body`, `http::Request`, `http::StatusCode`
- [[Api Module]] — imports `Json`, `Router`, `body::Body`, `body::Bytes` and 16 more

## Configuration

- `crates/cl-server/Cargo.toml` — declares the dependency: version `0.8.9`, locked `0.8.9`

## Wire-up

`routes` in the API module builds the `Router`. Handlers are plain async functions. They take extractors such as `State`, `Path`, `Query`, `Json` and `Bytes`. Errors become JSON `{ "error": ... }` with a status chosen by `ApiError`: 404 for not found, 400 for invalid input, 429 for busy, 500 otherwise. A 500 is also logged at error level. The text sent is the error's `user_message`, so a 400 or 429 carries the bare reason.

The router has two parts.

- A protected router holds `/repos`, `/repos/{id}/...`, `/workspace`, `/status`, `/settings`, `/embed/...` and `/shutdown`. The `require_token` middleware wraps it, and it is nested under `/v1`.
- The outer router holds `/v1/health` and `/v1/hooks/git`, which sit outside the token layer. The hook route has its own body limit.

Two more layers wrap the outer router: `log_request`, and outside it `trace_request`, so what the log reports joins the trace. `with_state` hands the shared [[AppState]] to all of it.

`router` returns the `Router` without a socket. The tests call it through `tower`'s `oneshot`. The tests that drive the whole API first set the process's embedder to empty settings, so that no model server is called, and their `Host` replaces `configure_embedder` with a function that does nothing, because tests run in parallel in one process. The tests inside the API module build `routes` from a state of their own with no embedder. The embedding job tests use stand-in embedders in a test program of their own.

`serve` binds a TCP listener and publishes the bound address. It then configures semantic search, marks linked worktrees and forgets those whose folder is gone, resumes the background embedding job and runs `axum::serve` with a graceful shutdown that ends on the caller's signal or on `POST /v1/shutdown`. Slow work goes through `blocking`, which uses `spawn_blocking`.

## Auth mode

Every protected route needs the header `Authorization: Bearer <token>`. `require_token` compares it with the configured token using `constant_time_eq`. A mismatch gets HTTP 401. The token comes from the server config, never from this code.

The MCP bridge also names itself in a client header. The middleware accepts the current header and the legacy one that bridges of CodeWiki send, and counts a call as the bridge's only after the token passed.

The git webhook cannot send that token. It is signed instead. `webhook_signed` accepts GitHub's `X-Hub-Signature-256` (an HMAC of the raw body) or GitLab's `X-Gitlab-Token`, both checked against the webhook secret, which the environment variable `CODELORE_WEBHOOK_SECRET` can supply. Without a secret in the config, the route answers 404.

## Gotchas

- A route added outside the protected router has no token check. Add new routes to the protected one unless a signature replaces the token.
- The bridge call is counted only after the token passes. Anyone can send the client header.
- The request log and trace never record the query, headers or body. The trace uses the matched route (with `{id}`), not the real path. `/v1/health` and `/v1/status` are not traced, because clients poll them.
- Log levels: server errors are warnings, health checks stay at debug, refused or slow requests (one second or more) are info.
- The webhook answers 202 and runs the update afterwards. Without a webhook secret it answers 404, not 401.
- Updates and note writes share one write lock. A second update waits, yet is already counted as running.
- The routes for waiting notes answer 429 when no place comes free in time. See [[Gate Module]].
- Adding a project that is already listed does not wait for the write lock.
- `/v1/status` never waits long. It looks at each vault's manifest file and counts the pending proposals, each within one time limit. What is not done in time finishes in the background.
- When `settings_writable` is false, the embed job routes answer 403.
- The note route answers 404 for an unknown note, a path that tries to leave the vault, and a note whose file was deleted outside the app. A bad `view` value is 400.
- A test that updates a wiki through the router should not reach a real model server: configure the embedder first, or give the `Host` a stand-in.

## See also

- [[_index]]
