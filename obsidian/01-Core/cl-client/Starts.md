---
tags: [core, cl-client]
---

# Starts

> The backends this process starts.

## What it does

`Starts` is the shared state behind every start of a backend in one program. It lists the backends this program started, says whether a start is under way, and holds a switch that forbids new starts. One global value of it, behind a mutex, lets the app's two attempts (its own and the user's "Try again") never launch two backends.

## Source

- `crates/cl-client/src/local.rs` — definition of `Starts`

## How it works

`step` is the decision for one round of a start. In order it says: wait if another call is spawning; note a published address with `notice_published`; drop ended children with `prune`, keeping the last one so its exit status can tell a failed start; wait if any child still runs; report failure if the child this call started ended for any reason except a held lock; wait if another process holds the data folder's lock; otherwise `claim` the start.

`claim` refuses while starts are held (an update replaces the programs), removes the stale `backend.json` and sets `spawning`. `child_alive` and `end_child` find a child by process id, and say nothing for a process this program did not start.

## Items

Declared as `pub(crate) struct Starts`.

Members:

- `pub(crate) fn notice_published(&mut self, data_dir: &Path)` — note the address and token of a backend started here once `backend.json` in `data_dir` names its process.
- `fn child_alive(&mut self, pid: u32) -> Option<bool>` — whether the backend started here with process `pid` still runs; `None` when this process did not start it.
- `fn end_child(&mut self, pid: u32) -> bool` — end the backend started here with process `pid`. False when this process did not start it.
- `fn prune(&mut self)` — forget the backends that ended, but the last one: how it ended tells a start whether it failed.
- `fn step(&mut self, data_dir: &Path, mine: Option<u32>) -> Result<Step, String>` — what a start for `data_dir` does now. `mine` is the process of the backend this call started, if it started one.
- `pub(crate) fn claim(&mut self, data_dir: &Path) -> Result<(), String>` — take a start on: delete `backend.json` in `data_dir` and mark the start under way, for `spawn_claimed` to make. Refused while starts are held.

## Depends on

- [[Local Module]] — uses `Step`, `backend_file`, `found_lock_held`
- [[Started]] — uses `Started`, `runs`
- [[cl-client]] — uses `BACKEND_FILE`
- [[Backend Lock Module]] — uses `held`

## Used by

- [[Local Module]] — from `STARTS`, `a_replacement_stops_the_hung_backend_first`, `end`, `ends_soon`
- [[cl-client]] — from `alive_in`, `connect_local`, `probe_in`, `replace_in`

## Tested by

20 tests inline in `crates/cl-client/src/local.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cl-client --lib local::tests::
cargo test -p codelore --test plugins
```

## What the tests protect

The tests of the local module drive `Starts` through `start_in`, `connect_local` and `replace_in`. They hold: no second backend beside one that runs or is starting, however long it takes; a backend that ended unanswered is replaced once, even when two starts wait for it; a held lock means adopt, not start; the stale file is removed before a new start; no start while starts are held; a backend that finds the lock held hands over to the holder; a hung child of this program is ended before its replacement starts. They do not test `prune` on its own or many children at once.

## Gotchas

- The last child is kept after it ends on purpose; do not prune it away.
- A poisoned mutex is recovered, so one panicking caller does not lock every later start.
- `spawning` stays set until `spawn_claimed` returns, so a slow program start blocks other callers' decisions, not the mutex.
- `step` sees only this process's children and the data folder's lock. A backend of another program that holds no lock yet is not seen.

## See also

- [[_index]]
- [[Local Module]]
