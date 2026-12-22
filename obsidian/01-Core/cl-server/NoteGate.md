---
tags: [core, cl-server]
---

# NoteGate

> `NoteGate` struct defined in `cl_server::gate` with 6 methods.

## Source

- `crates/cl-server/src/gate.rs` — definition of `NoteGate`

## How it works

1. `state` in [[cl-server]] calls `default`. `default` calls `with_patience`.

## Items

Declared as `pub(crate) struct NoteGate`.

Members:

- `fn default() -> Self` — public method, returns `Self`; called by `state`.
- `pub fn with_patience(patience: Duration) -> Self` — public method, returns `Self`; called by `NoteGate::default`.
- `pub async fn read(&self) -> Result<Place>` — A place for a call that lists or reads waiting notes.
- `pub async fn write(&self) -> Result<Place>` — A place for a call that writes one; then `Place::lock`.
- `pub fn report(&self) -> Value` — the calls that wait for a place, for `GET /v1/status`.

And 1 more private item with no comment.

## Depends on

- [[Gate Module]] — uses `PATIENCE`, `Place`, `READERS`, `Waits`
- [[Error Module]] — uses `Result`

## Used by

- [[cl-server]] — from `state`
- [[Api Module]] — from `fixture`
- [[Inner]] — from `Inner`

## Tested by

3 tests inline in `crates/cl-server/src/gate.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --lib gate::
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## See also

- [[_index]]
- [[Gate Module]]
