---
tags: [core, cl-server]
---

# Inner

> `Inner` is the shared state of the whole backend: the config and every lock, counter and job that handlers must share.

## What it does

`Inner` is the shared state of the whole backend: the config and every lock, counter and job that handlers must share. One `Inner` exists per server. Handlers reach it through [[AppState]].

## Source

- `crates/cl-server/src/lib.rs` — definition of `Inner`

## How it works

`state` builds one `Inner` from a `ServerConfig` and wraps it in an `Arc`. Fields:

- `config` is what the server was started with: data folder, bearer token, optional webhook secret, whether settings are writable, the environment reader and the `Host` hooks that tests replace.
- `write_lock` serializes writers: repository list changes, note writes and wiki updates. Startup also takes it to tidy worktree entries. Adding a project that is already listed does not take it, and the repository list tidies gone worktrees only when it is free.
- `settings_lock` serializes settings changes. It is separate because an update holds `write_lock` for minutes.
- `stop` is woken by `POST /v1/shutdown`, and `serve` then ends.
- `activity` is the live status board: running updates, the last bridge call, `notes_rev` and vault stamps. See [[Activity]].
- `claims` lends waiting notes to agents, see [[Claims]].
- `notes` is the gate where calls of note writers wait for a place, see [[NoteGate]].
- `synced` holds, by repository id, when the last successful update began and what it reported. An update asked for before that is answered by it.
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

`Inner` is built by `state` whenever a test starts the backend, so every API and embedding job test runs on it. What the tests hold through it:

- `config`: the bearer token is required on every route except health, and the embedding job routes are refused when the backend listens beyond this machine. The job tests give the host a stand-in embedder.
- `stop`: `POST /v1/shutdown` needs the token and ends `serve`.
- `activity`, `claims`: the status shows an update only while it runs, a call counts as a bridge call only with the right token and client name, and notes are lent as designed.
- `jobs`: one embedding job at a time, with cancel, failure and retry.
- `notes`, `write_lock`, `synced`: tests in `crates/cl-server/src/api/tests.rs` check that a write that cannot get the lock is answered busy, that a listed project, a missing folder and the repository list are answered while a writer holds it, and that two waiting syncs run once while a later one runs again.

Left unprotected: no test takes the locks in the wrong order, so the lock order rests on review. Nothing shows a settings change goes through while an update runs. The startup tidy of worktree entries in `serve` is not driven by a test that starts with stale entries.

## Gotchas

- Lock order: a gate place first, then `write_lock`, and `claims` inside it, briefly. Never the other way round, or two requests can deadlock.
- Do not put settings changes under `write_lock`. A setting would then wait for a long update.

## See also

- [[_index]]
- [[cl-server]]
