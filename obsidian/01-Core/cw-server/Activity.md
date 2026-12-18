---
tags: [core, cw-server]
---

# Activity

> `Activity` struct defined in `cw_server::activity` with 6 methods.

## What it does

`Activity` is the backend's in-memory status board. Other parts of the server tell it when a bridge calls, when notes change, and when an update starts. `GET /v1/status` reads it through `report`.

## Source

- `crates/cw-server/src/activity.rs` — definition of `Activity`

## How it works

Three kinds of state sit inside. `last_bridge_call` is an atomic time stamp, set by `bridge_called`. `notes` is an atomic counter that `notes_changed` raises by one. A client that sees the number move asks for the notes again. `updates` is a mutex-guarded list, filled by `begin_update`, which returns a guard. Dropping the guard removes the entry. `report` turns all of it into JSON with the version, the current time, the running updates, the last bridge call and `notes_rev`. See [[Activity Module]] for the guard and the clock helper.

## Items

Declared as `pub(crate) struct Activity`.

Members:

- `pub fn bridge_called(&self)` — record that an agent's MCP bridge called just now.
- `pub fn notes_changed(&self)` — record that a wiki's notes changed: a note was added, removed, written, claimed, freed or reviewed, or an update ran.
- `pub fn vault_seen(&self, repo: &str, stamp: Stamp)` — take the stamp of `repo`'s manifest file. The first stamp seen of a repository only starts the record. It is taken when a client reads the note list and at every status, so no list a client holds is older than the record. A later stamp that differs counts as a change to the notes, once, because the vault was written without the backend. The backend's own writes change the file too, so one of its changes can move the counter twice (here and by `notes_changed`); a client then only reads its list once more.
- `pub fn look_at_vault(&self, repo: &str, root: &Path)` — look at the manifest file of the vault of `repo`, whose folder is `root`, and take its stamp (`vault_seen`). This reads the file system: call it off the async runtime.
- `pub fn begin_update(&self, repo: &str) -> UpdateGuard<'_>` — record an update of `repo` as running, from now until the guard is dropped. An update that waits for another one counts as running.
- `pub fn report(&self) -> Value` — the body of `GET /v1/status`. `now` is this machine's clock, so that a client works with ages and its own clock does not matter.

## Depends on

- [[Activity Module]] — uses `RunningUpdate`, `Stamp`, `UpdateGuard`, `now`
- [[cw-core]] — uses `MANIFEST_DIR`, `VAULT_DIR`, `VERSION`

## Used by

- [[Notes Module (api)]] — from `list_explanations`, `list_notes`, `write_explanation`, `write_note`
- [[Review Module (api)]] — from `approve_proposal`, `reject_proposal`, `review_proposal`
- [[Api Module]] — from `backend_status`, `require_token`
- [[Activity Module]] — from `UpdateGuard`
- [[Repos Module (api)]] — from `run_update`
- [[Inner]] — from `Inner`

## Tested by

6 tests inline in `crates/cw-server/src/activity.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --lib activity::
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

The inline tests build an `Activity` by hand and read its `report`. The API tests then read the same report over HTTP.

They hold in place:

- A running update shows in the report until its guard is dropped, with one entry for each update, also for the same repository. Dropping a guard removes only that entry.
- A new `Activity` reports no updates and no bridge call. A bridge call sets `last_call` to a positive time that is not after `now`, and the report names the version.
- Over HTTP, `/v1/status` needs the token, and only a request that carries the bridge's client name and the right token counts as a bridge call: the app's own calls, a wrong token and the open health check do not.
- An update, even one that failed on an unknown repository, is no longer listed once it ended.
- `notes_rev` goes up when an update ran, when notes are claimed and when a note is saved.

The embedding job tests read `/v1/status` only for the `model_job` field, not for this struct.

Left unprotected: the counters use relaxed ordering and no test runs two threads against them. The loss of state at a restart is not tested. No test checks `notes_changed` for a review or a proposal, which the doc comment lists as causes.

## Gotchas

- Counters use relaxed atomic ordering. They are hints for clients, not a lock.
- `report` sends `now` so clients compute ages from the server clock, not their own.
- State is lost on restart.

## See also

- [[_index]]
- [[Activity Module]]
