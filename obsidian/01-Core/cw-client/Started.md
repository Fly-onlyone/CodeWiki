---
tags: [core, cw-client]
---

# Started

> A backend this process started.

## What it does

`Started` is this program's record of one backend it launched. It holds the `Child` handle of the process and, once the backend has begun to listen, its address and token. With those a quit can ask the backend to stop politely; without them the program can only end the process.

## Source

- `crates/cw-client/src/local.rs` — definition of `Started`

## How it works

`spawn_claimed` in [[Local Module]] makes a `Started` with `new` right after the program starts, and pushes it onto the list kept by [[Starts]]. The `published` pair is empty at first. `Starts::notice_published` fills it when `backend.json` names this child's process id with a URL and a token.

`runs` asks the child with `try_wait` whether it is still alive. The start logic, the quit logic and the prune of ended backends all use it.

On quit, `stop_started_in` asks every running child that has a `published` pair to stop through the backend's shutdown request. A child with no pair never listened and serves nobody, so it is killed and waited for.

## Items

Declared as `pub(crate) struct Started`.

Members:

- `pub(crate) fn new(child: Child) -> Self` — internal method, returns `Self`; called by `spawn_claimed`.
- `fn runs(&mut self) -> bool` — private method, returns `bool`; called by `Starts::child_alive`, `Starts::step`.

## Used by

- [[Starts]] — from `Starts`, `child_alive`, `end_child`, `prune`
- [[Local Module]] — from `quit_stops_every_backend_this_program_started`, `spawn_claimed`, `started_last`, `stop_started_in`

## Tested by

17 tests inline in `crates/cw-client/src/local.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cw-client --lib local::tests::
cargo test -p codelore --test plugins
```

## What the tests protect

The tests of the local module use `Started` throughout. They check that a start waits for the backend this program is starting, and that its `published` pair is filled once the backend names its process. They also check that quit asks the backend that listened to stop with its token, and ends the one that never listened. Nothing tests `runs` alone, or a child whose status cannot be read.

## Gotchas

- `published` stays empty until `backend.json` names this exact process id. A backend that listens but writes no id is treated as never listening at quit, and killed.
- `Started` only tracks processes this program started. A backend started by another program is known only through its lock.

## See also

- [[_index]]
- [[Local Module]]
