---
tags: [core, cw-server, module]
---

# Pending Module

> How many proposals wait in each repository, for `GET /v1/status`.

## What it does

The app polls `GET /v1/status` every 5 seconds and treats an answer slower than 3 seconds as a lost backend. Finding the pending proposals reads every registered repository, and a network share or a sleeping disk can take seconds. This module does the counting in the background and lets the status wait only `WAIT` (one second) for the result. A slow count keeps going. One count runs at a time, and a new question joins it.

What a count finds for a repository is generic (`T`). In the backend it is the list of ids of the pending proposals, not their number, because the number does not change when one proposal replaces another and the app would miss the change.

## Source

- `crates/cw-server/src/pending.rs` — module `cw_server::pending`

## How it works

`ProposalCounts::get` calls `start`. If a count runs, `start` returns it and a watch channel. If none runs, it creates a `Count`, stores it in the slot and runs the counting closure on a blocking thread (`spawn_blocking`). That closure reports each repository through a callback, which saves what it found with the time it was found. `get` waits for the count to end or for `wait` to pass, then calls `fresh`, which keeps only repositories found at or after the moment of the question and drops those left out (`None`).

`End` moves into the counting thread. Its `Drop` clears the slot and signals the end, also after a panic, so the next question starts a new count. The mutex helper `lock` ignores poisoning, so what a count found before a panic can still be read.

## Items

- `pub(crate) type Counts<T = usize> = BTreeMap<String, T>` — what waits, by repository id.
- `pub(crate) type Found<T = usize> = Option<T>` — what a count found for one repository: what waits there, or `None` when it is left out (its folder is gone, its vault cannot be read).
- `pub(crate) const WAIT: Duration` — how long the status waits for a count.
- [[ProposalCounts]] — the count that runs, if one does.
- `struct Count<T>` — A count under way.
- `fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T>` — private function, returns `MutexGuard<'_, T>`; called by `End::drop`, `ProposalCounts::get`, `ProposalCounts::start`.
- `struct End<T>` — ends a count when it is dropped, a panic included, and lets the next one run.
- `fn fresh<T: Clone>(found: &BTreeMap<String, (Found<T>, Instant)>, asked: Instant) -> Counts<T>` — what a count found at or after `asked`, less the repositories it left out.

## Depends on

- [[ProposalCounts]] — uses `ProposalCounts`

## Used by

- [[ProposalCounts]] — from `ProposalCounts`, `get`, `start`
- [[Api Module]] — from `backend_status`, `pending_proposals`

## Tested by

4 tests inline in `crates/cw-server/src/pending.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --lib pending::
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

The inline tests hold the promises of the count itself, with stand-in counting closures:

- An answer holds only what was counted at or after the question. Older results and repositories left out (`None`) are dropped.
- A slow count answers with what it found while the question waited. A question asked meanwhile joins the running count and its own closure never runs. After the count ends, the next question counts anew.
- A count that panics still shows what it found before, and the next question can start a new count.

The API suite checks the same through `GET /v1/status`: the proposal count per repository, the ids in queue order, the count falling after a reject, a replacing proposal changing the ids while the number stays the same, and a repository whose folder is gone being left out of the status. The repository test file adds only that last case: a repository counts as zero while its folder is there, and drops out of both `proposals` and `pending` once the folder is deleted.

Left unprotected: the `WAIT` value of one second against the app's 3 second limit (tests pass their own waits), a count that runs long on a real slow disk, and a repository left out because its vault cannot be read, as against one whose folder is gone. The embedding job tests do not reach this code.

## Gotchas

- An answer holds only repositories counted after the question was asked. An older result could be older than what the app loaded since, and the app would show the difference as news. A repository missing from an answer is simply compared at the next one.
- A repository whose folder is gone or whose vault cannot be read gives `None` and is left out.
- A question that joins a running count starts no count of its own, so its closure never runs.
- What a count found before a panic is still shown.
- Changing what `T` holds back to a bare number would hide a proposal that replaces another.

## See also

- [[_index]]
- [[cw-server]]
