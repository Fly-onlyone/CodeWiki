---
tags: [core, cl-server]
---

# AppState

> `AppState` struct defined in `cl_server`.

## What it does

The shared state of the HTTP server. It is a clonable handle to one `Inner` value. Every route handler gets a clone, so all requests see the same config, locks and counters. The background embedding job and the settings code take the same handle.

## Source

- `crates/cl-server/src/lib.rs` — definition of `AppState`

## How it works

`AppState` wraps an `Arc` of [[Inner]], so a clone is cheap and points at the same data. `state` builds it from a `ServerConfig` when the server starts. `router` and `serve` both call it.

`Inner` holds:

- the config, which carries the `Host` hooks;
- `write_lock`, which serializes repository list changes and vault updates;
- `settings_lock`, a second lock for settings changes;
- `stop`, a `Notify` that `POST /v1/shutdown` fires;
- `activity`, for `GET /v1/status`;
- `claims`, the waiting notes lent to agents;
- `notes`, the gate that makes calls of note writers wait their turn, see [[NoteGate]];
- `synced`, the last finished update of each repository, which answers a sync that waited for it;
- `jobs`, the background embedding job;
- `proposals`, the pending proposals per repository;
- `updates`, a counter of finished wiki updates.

`serve` binds the port, publishes it through `on_bound`, and makes the settings in effect the embedder of semantic search through `Host::configure_embedder`, with a one second inline embedding budget. Then, on a blocking task, it takes `write_lock`, marks linked worktrees, forgets those whose folder is gone, and calls `embed_job::resume`. When the stop signal comes it calls `jobs.close()` so a background job does not keep the process alive. Requests already running are finished first. `router` does none of the start-up steps.

## Items

Declared as `pub(crate) struct AppState`.

## Depends on

- [[Inner]] — uses `Inner`

## Used by

- [[Analysis Module (api)]] — from `blast_radius`, `change_risk`, `coverage`, `create_decision`
- [[Repos Module (api)]] — from `add_repo`, `approve_everything`, `get_repo`, `git_hook`
- [[Notes Module (api)]] — from `list_explanations`, `list_notes`, `read_explanation`, `read_note`
- [[Query Module (api)]] — from `ask`, `context`, `dependency_path`, `find_symbols`
- [[Settings Module (api)]] — from `cancel_embed_job`, `embed_closed`, `embed_models`, `read_embed_job`
- [[Api Module]] — from `Fixture`, `backend_status`, `lock_claims`, `require_token`
- [[Review Module (api)]] — from `approve_proposal`, `decide_proposals`, `get_proposal`, `list_proposals`
- [[Embed Job Module]] — from `after_update`, `embed_all`, `embed_repo`, `resume`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The integration tests build an `AppState` through `router` or `serve` and drive the backend with real requests, so they hold what the shared state makes possible:

- Every route except health needs the token.
- A registered repository is seen by the next request, and an update shows in the status only while it runs.
- `POST /v1/shutdown` ends `serve`, through the `stop` signal.
- The job state in `jobs`: one job at a time, cancel, a failure with its reason, a retry after a successful Test, one try at start, and a note saved while a job runs.

Tests in `crates/cl-server/src/api/tests.rs` build the state directly and replace the gate's patience. They check that a submission which cannot run is answered busy, that a listed project is found, a missing folder refused and the repository list answered while the write lock is held, and that syncs which wait together run once.

Left unprotected: the lock order between `write_lock` and `claims` and the separate `settings_lock`, since a wrong order would only show as a rare hang. The `updates` counter is checked only as a count of syncs, not for restarting a running embedding. The tidying `serve` does at start and its inline budget are not asserted by a test.

## Gotchas

- Lock order matters. A gate place is taken first, then `write_lock`, and `claims` inside it, held briefly. Nothing may take them the other way round.
- `settings_lock` is separate on purpose. An update holds `write_lock` for minutes, and a settings change must not wait for it.
- `updates` lets a running background embedding notice that a wiki update finished, so it starts its repository over.
- `router` builds a fresh state each call. Tests use it to drive the API without a socket.

## See also

- [[_index]]
- [[cl-server]]
