---
tags: [core, cl-server, module]
---

# Gate Module

> How much work for note writers runs at once.

## What it does

This module limits how much work for note writers the backend runs at once. Note writers are agents that list, read and write wiki notes that wait for an explanation. When many of them call together, they must wait their turn and must not take the backend from the app and other clients (issue 36).

A call that cannot start in time is answered as busy. It did nothing, so the client can safely make it again. Without this limit a client gave up on a slow call, the backend did the work anyway, and the agent sent it a second time.

## Source

- `crates/cl-server/src/gate.rs` — module `cl_server::gate`

## How it works

[[NoteGate]] has two sets of places. Four places (`READERS`) are for calls that list waiting notes or read a brief, because each such call holds a whole vault manifest in memory. One place is for calls that write a note, because writers follow each other anyway.

A handler calls `read` or `write` before it starts blocking work. The wait is async, so a waiting call holds no thread. The wait lasts at most `PATIENCE`, 60 seconds. On success the handler gets a `Place`, which gives the place back when it is dropped.

A writer also needs the backend's write lock, which a wiki sync can hold for minutes. It takes it through `Place::lock`, which looks at the lock every 20 milliseconds until the patience of this place is over. That is one limit for both waits together, counted from the start of the call.

Both ways of giving up return the busy error. The HTTP layer turns it into status 429, which is not logged as a backend failure.

`report` says how many calls wait for a place, and `GET /v1/status` shows it as `note_calls`.

## Items

- `const READERS: usize` — lists and briefs read at once. Each holds the whole manifest of its vault in memory.
- `const PATIENCE: Duration` — how long a call waits for its place. Well below the ten minutes a client waits for an answer (`cl_client`).
- `const LOOK_AGAIN: Duration` — how long to sleep between two looks at a lock another writer holds.
- [[NoteGate]] — struct
- `pub(crate) struct Place` — A place in the gate, held until the work is done: move it into the work, which goes on when its client hangs up.
- `struct Waits<'a>` — counts a call as waiting until it is dropped, also when its client went.
- `fn busy() -> Error` — private function, returns `Error`; called by `NoteGate::enter`, `Place::lock`.

## Depends on

- [[Error Module]] — uses `Result`
- [[Error]] — uses `Error`

## Used by

- [[NoteGate]] — from `default`, `enter`, `read`, `with_patience`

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

The tests inside the module check that a call beyond the places is told the backend is busy, that writers have a place separate from readers, and that a place given back is taken again. They check that a call whose client went away is no longer counted as waiting. They check that a writer gives up on a held lock after its patience, and still takes a free lock after the patience is over.

A route test in `crates/cl-server/src/api/tests.rs` checks that a submission that cannot get the lock is answered with status 429, says nothing was changed, and leaves no call counted as waiting.

The tests in `crates/cl-server/tests/api/repos.rs` and `crates/cl-server/tests/embed_job.rs` reach the gate only through `/v1/status` and assert nothing about it.

Left unprotected: a poisoned write lock, which `Place::lock` takes anyway, a read route answered as busy, and the app's own full list, which skips the gate.

## Gotchas

- Move the `Place` into the blocking work. The work goes on when the client hangs up, so the place must be held until the work ends.
- `Place::lock` blocks the thread. Call it only off the async runtime.
- The patience limits only the wait. Work that has started runs to its end.
- The list the app asks for with `all=true` takes no place.
- `PATIENCE` must stay well below the time a client waits for an answer, ten minutes in `cl_client`.

## See also

- [[_index]]
- [[cl-server]]
