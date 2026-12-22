---
tags: [core, cl-server, module]
---

# Activity Module

> What the backend is doing right now, for `GET /v1/status`.

## What it does

Keeps a small, in-memory record of what the backend is doing, so `GET /v1/status` can answer. A client such as the app cannot see this otherwise. It shows which wiki updates run now, when an agent's MCP bridge last called, and a counter, `notes_rev`, that tells clients when a wiki's notes changed.

The counter moves on every change to the notes, whoever made it: the backend, or a vault written without the backend, such as `codelore update` on the command line or a `git pull` that brings `obsidian/`.

Nothing is saved to disk. A new backend process starts with an empty record.

## Source

- `crates/cl-server/src/activity.rs` — module `cl_server::activity`

## How it works

[[Activity]] holds the record. Other code calls these methods on it.

- `begin_update` adds a running update for a repository and returns an `UpdateGuard`. While the guard lives, the update shows in the report. Its `Drop` code removes exactly that update, also on a panic.
- `bridge_called` stores the time of the latest bridge call.
- `notes_changed` adds one to the counter. The report shows it as `notes_rev`.
- `look_at_vault` reads the modification time and length of the `notes.jsonl` manifest in a repository's vault metadata folder and passes this stamp to `vault_seen`. Reading the file system, it must run off the async runtime.
- `vault_seen` keeps the last stamp of each repository. The first stamp only starts the record. A later stamp that differs calls `notes_changed`, once. A file that appears or vanishes counts as a change.
- `report` builds the JSON body: the version, the current time, the running updates, the last bridge call, and `notes_rev`.

The server calls `look_at_vault` for every registered repository before it builds a status report, and for one repository before it reads its note list. So no list a client holds is older than this record.

The report carries `now`, the server's own clock. A client works out ages from it, so its own clock does not matter.

## Items

- `fn now() -> u64` — seconds since the Unix epoch, on this machine's clock.
- [[Activity]] — struct
- `pub(crate) type Stamp = Option<(SystemTime, u64)>` — what a vault's manifest file looked like when last looked at: its modification time and length, or `None` when it is absent or cannot be read. A vault can be written without the backend (`codelore update` on the command line, a `git pull` that brings `obsidian/`), and every change to a wiki's set of notes rewrites that file, so a change of stamp tells it.
- `pub(crate) struct UpdateGuard<'a>` — marks an update as running until it is dropped, a panic included.

And 1 more private item with no comment.

## Depends on

- [[Activity]] — uses `Activity`

## Used by

- [[Activity]] — from `Activity`, `begin_update`, `bridge_called`, `report`

## Tested by

6 tests inline in `crates/cl-server/src/activity.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --lib activity::
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The inline tests hold the record itself, and the API tests hold how `GET /v1/status` shows it.

They hold in place:

- An update is listed from `begin_update` until its guard is dropped. Two updates of one repository are two entries, and dropping one guard removes only its own.
- The first stamp of a vault moves nothing, with or without a manifest. A different stamp moves `notes_rev` once, the same stamp again does not, and a manifest that appears or vanishes counts. Two repositories are told apart.
- With no bridge call, `last_call` is null. After `bridge_called` it is a positive time not later than `now`, and the report carries the program version.
- Through the HTTP routes: `/v1/status` needs the token, starts with no updates and no bridge call, and counts a bridge call only for a request with the bridge's client name and a valid token. A bridge of the old CodeWiki, which sends its old client header, is counted too. The open health check names `codelore` and the version. A finished update is no longer listed, even one that failed because the repository is unknown. A repository whose folder is gone is left out of the proposal counts.

The embedding job tests in `crates/cl-server/tests/embed_job.rs` read `/v1/status` only for the `model_job` field, not for this module.

Left unprotected: no test drops a guard during a panic. A poisoned lock, and the rule that the bridge time is never stored as 0, have no test. The tests here call `vault_seen` with made-up stamps; `look_at_vault` reading a real file is not checked in this module's own tests.

## Gotchas

- Each update has its own key. Two updates of one repository can run, or wait, at the same time. Dropping one guard removes only its own entry.
- An update that waits for another one counts as running.
- The bridge time 0 means never, and `report` shows it as null. So `bridge_called` stores at least 1.
- The backend's own write changes the manifest file too, so one change can move `notes_rev` twice (once by `notes_changed`, once by the stamp). A client then only reads its list once more.
- A poisoned lock does not stop the report. The code takes the data out of the lock and goes on.
- The record covers one process. A restart clears it, including the stamps: the first stamp after a restart changes nothing.

## See also

- [[_index]]
- [[cl-server]]
