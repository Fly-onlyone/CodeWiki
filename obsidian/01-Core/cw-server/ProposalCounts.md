---
tags: [core, cw-server]
---

# ProposalCounts

> The count that runs, if one does.

## What it does

`ProposalCounts` holds the one running count of pending proposals for `GET /v1/status`. Counting reads every proposal of every registered repository, which can take seconds on a network share or a sleeping disk. The app polls every 5 s and treats an answer slower than 3 s as a lost backend. So the status waits for a count only for [[Pending Module]]'s `WAIT` (1 s), and a slower count keeps going in the background.

## Source

- `crates/cw-server/src/pending.rs` — definition of `ProposalCounts`

## How it works

`get` calls `start`. `start` locks the slot. If a count already runs, the caller joins it and subscribes to its `over` signal. If not, it makes a new `Count`, stores it in the slot, and runs the caller's `count` closure on a blocking thread (`spawn_blocking`). The closure reports each repository through a callback, which stores the result with the time it was found.

`get` then waits for `over` with a timeout of `wait`. Whether the count finished or the time ran out, it answers with `fresh`: only what was found at or after the moment the question was asked, minus repositories reported as `None` (folder gone, vault unreadable).

A small guard, `End`, is moved into the counting thread. When it drops, even after a panic, it empties the slot and sets `over`, so the next question starts a new count. What the failed count found before the panic is still shown.

What is stored per repository is the list of pending proposal ids, not just a number, so a proposal that replaces another is noticed.

## Items

Declared as `pub(crate) struct ProposalCounts<T = usize>`.

Members:

- `fn clone(&self) -> Self` — A handle to the same count slot, not a new one.
- `fn default() -> Self` — A slot with no count running.
- `get` — the repositories counted within `wait` from now. `count` counts every repository and tells each one it found; it runs on a thread of its own, and only when no count runs yet.
- `start` — the count that runs, or a new one when none does.

## Depends on

- [[Pending Module]] — uses `Count`, `Counts`, `End`, `fresh`

## Used by

- [[cw-server]] — from `state`
- [[Pending Module]] — from `End`
- [[Inner]] — from `Inner`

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

The inline tests drive `ProposalCounts` with stand-in counting closures and hold these promises:

- `get` answers only what was counted at or after the question, and leaves out repositories reported as `None`.
- A question asked while a count runs joins it and starts nothing; its closure is never called. Once the count ends, the next question starts a new one.
- When the wait runs out, the answer holds only what the count had found by then, and the count goes on.
- A count that panics frees the slot through `End`. What it found before the panic is shown, and the next count runs.

The API suite adds the end-to-end view through `GET /v1/status`: the number and the ids of pending proposals per repository, a replacing proposal changing the ids, and a repository whose folder is deleted dropping out of both the counts and the ids. The embedding job tests read the status but not these fields.

Unprotected: that `Clone` shares the slot is only used, not asserted by itself, and no test measures the real wait against the app's timeout.

## Gotchas

- A question that joins a running count gets only what is found after it asked. Older results are dropped on purpose: they may predate what the app has loaded, and the app would read the difference as news.
- A repository missing from an answer is not an error. It was not counted yet, or it was left out. The app compares it at the next answer.
- Only one count runs at a time. The `count` closure of a joining caller is never run.
- `Clone` shares the same slot; it does not copy the state.
- Locks recover from poisoning, so a panic in one count does not block later ones.

## See also

- [[_index]]
- [[Pending Module]]
