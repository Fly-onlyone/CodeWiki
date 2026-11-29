---
tags: [core, cw-server]
---

# ProposalCounts

> The count that runs, if one does.

## Source

- `crates/cw-server/src/pending.rs` — definition of `ProposalCounts`

## How it works

1. `state` in [[cw-server]] calls `default`.

## Items

Declared as `pub(crate) struct ProposalCounts<T = usize>`.

Members:

- `fn clone(&self) -> Self` — public method, returns `Self`; called by `ProposalCounts::start`.
- `fn default() -> Self` — public method, returns `Self`; called by `state`.
- `get` — the repositories counted within `wait` from now. `count` counts every repository and tells each one it found; it runs on a thread of its own, and only when no count runs yet.
- `start` — the count that runs, or a new one when none does.

## Depends on

- [[Pending Module]] — uses `Count`, `Counts`, `End`, `fresh`

## Used by

- [[cw-server]] — from `state`
- [[Pending Module]] — from `End`
- [[Inner]] — from `Inner`

## See also

- [[_index]]
- [[Pending Module]]
