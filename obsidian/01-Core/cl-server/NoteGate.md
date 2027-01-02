---
tags: [core, cl-server]
---

# NoteGate

> `NoteGate` is the waiting line in front of the backend's work for note writers, the agents that explain wiki notes.

## What it does

`NoteGate` is the waiting line in front of the backend's work for note writers, the agents that explain wiki notes. It lets only a few such calls run at once, so that many agents together do not take the backend from other clients. A call that waits too long is refused as busy. The backend holds one gate, in the `notes` field of [[Inner]].

## Source

- `crates/cl-server/src/gate.rs` — definition of `NoteGate`

## How it works

`default` builds the gate with a patience of 60 seconds. `with_patience` takes another one, which tests use. It creates a semaphore with four places for readers and one with a single place for a writer.

`read` and `write` both call `enter`. It notes the deadline, counts the call as waiting, and waits for a place under a timeout. The count goes down when the wait ends, also when the client dropped the call. With a place, the caller gets a `Place` that carries the deadline. Without one it gets a busy error.

A writer then calls `Place::lock` to take the write lock before the same deadline. See [[Gate Module]] for that part.

`report` returns the number of waiting calls, which the status route shows as `note_calls`.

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

## What the tests protect

Tests inside the module check that reads and writes are refused as busy once their places are taken, that a full set of readers does not stop a writer, and that a returned place is used again. They check that the waiting count drops when a waiting call is dropped. A route test in `crates/cl-server/src/api/tests.rs` shortens the patience and checks that a write which cannot run is answered as busy and leaves the count at zero.

The tests in `crates/cl-server/tests/api/repos.rs` and `crates/cl-server/tests/embed_job.rs` only build the gate as part of the server and assert nothing about it.

No test checks the default patience of 60 seconds, that a waiting call is served in the order it came, or that the app's list of all waiting notes takes no place.

## Gotchas

- `waiting` counts only calls that wait for a place. A writer that already has its place and waits for the write lock is not counted.
- The deadline is set when the call starts to wait, so time spent for a place shortens the time left for the lock.

## See also

- [[_index]]
- [[Gate Module]]
