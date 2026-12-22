---
tags: [core, cl-server, module]
---

# Gate Module

> How much work for note writers runs at once.

## What it does

A flood of agents that explain notes must slow down, not take the backend from every other client (issue 36). A call that lists, reads or writes a waiting note takes a place here first, and waits for it without a thread. One that gets none within `NoteGate::patience` is answered as busy: it did nothing, so its client can make it again. Without that limit a call waited until its client gave up, and its work was still done afterwards, for nobody, while the agent already sent it a second time.

## Source

- `crates/cl-server/src/gate.rs` — module `cl_server::gate`

## How it works

1. `NoteGate::enter` in [[NoteGate]] calls `busy`.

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

## See also

- [[_index]]
- [[cl-server]]
