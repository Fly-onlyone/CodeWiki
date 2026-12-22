---
tags: [core, cl-server]
---

# Inner

> `Inner` struct defined in `cl_server`.

## What it does

`Inner` is the shared state of the whole backend: the config and every lock, counter and job that handlers must share. One `Inner` exists per server. Handlers reach it through [[AppState]].

## Source

- `crates/cl-server/src/lib.rs` — definition of `Inner`

## How it works

`state` builds one `Inner` from a `ServerConfig` and wraps it in an `Arc`. Fields:

- `config` is what the server was started with: data folder, bearer token, optional webhook secret, whether settings are writable, the environment reader and the `Host` hooks that tests replace.
- `write_lock` serializes writers: repository list changes, note writes and wiki updates. Startup also takes it to tidy worktree entries.
- `settings_lock` serializes settings changes. It is separate because an update holds `write_lock` for minutes.
- `stop` is woken by `POST /v1/shutdown`, and `serve` then ends.
- `activity` is the live status board: running updates, the last bridge call, `notes_rev`, and the stamp of each vault's manifest file. See [[Activity]].
- `claims` lends waiting notes to agents, see [[Claims]].
- `jobs` is the background embedding job, see [[Jobs (cl-server)]].
- `proposals` caches the pending proposal counts, see [[Pending Module]].
- `updates` counts finished wiki updates. A background embedding that sees it change starts its repository over.

## Items

Declared as `pub(crate) struct Inner`.

## Depends on

- [[ServerConfig]] — uses `ServerConfig`
- [[Activity]] — uses `Activity`
- [[Claims]] — uses `Claims`
- [[Jobs (cl-server)]] — uses `Jobs`
- [[NoteGate]] — uses `NoteGate`
- [[ProposalCounts]] — uses `ProposalCounts`
- [[Report]] — uses `Report`

## Used by

- [[cl-server]] — from `state`
- [[AppState]] — from `AppState`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

No test names `Inner`. It is built by `state` whenever a test starts the backend, so every API and embedding job test runs on it.

What the tests hold through it:

- `config`: the bearer token is required on every route except health, a settings change is refused when the backend listens beyond this machine, and a setting given by the environment cannot be changed. Tests replace the environment reader and the `Host` hooks, which is what those fields are for; the job tests give the host a stand-in embedder.
- `stop`: `POST /v1/shutdown` needs the token and ends `serve`.
- `activity`, `claims`: status shows an update only while it runs, a call counts as a bridge call only with the right token and client name (a bridge of the old CodeWiki name counts through its old header), and notes lend as designed.
- `jobs`: one embedding job at a time, with cancel, failure and a retry; a backend that starts behind tries once.
- `write_lock`: updates, note writes and repository changes run through the same handle, and a full repository flow passes, with a linked worktree filed under its repository and forgotten when its folder is gone.

Left unprotected: no test takes the locks in the wrong order or races two writers, so the lock rules rest on review. Nothing shows a settings change goes through while an update runs. The startup tidy of worktree entries in `serve` is not driven by a test that starts with stale entries. The `updates` counter has no direct check, and nothing checks that the `proposals` count stays right after a restart.

## Gotchas

- Lock order: take `write_lock` first and `claims` inside it, briefly. Never the other way round, or two requests can deadlock.
- Do not put settings changes under `write_lock`. A setting would then wait for a long update.

## See also

- [[_index]]
- [[cl-server]]
