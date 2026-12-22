---
tags: [core, cl-server, module]
---

# Claims Module

> Which waiting notes an agent holds.

## What it does

Several coding agents may explain wiki notes at once. This module lets the backend lend each waiting note to one agent for a fixed time (`CLAIM_MINUTES`), so two agents never write the same note. The state is in memory only. A new backend starts with no claims, and an expired claim frees itself.

## Source

- `crates/cl-server/src/claims.rs` — module `cl_server::claims`

## How it works

[[Claims]] keeps a map from (repository id, note path) to (agent id, deadline). `period` turns `CLAIM_MINUTES` into a `Duration`. `claim` and `renew` use it to set a new deadline. `expire` removes entries whose deadline has passed.

## Items

- [[Claims]] — struct
- `fn period() -> Duration` — private function, returns `Duration`; called by `Claims::claim`, `Claims::renew`.

## Depends on

- [[cl-core]] — uses `CLAIM_MINUTES`

## Used by

- [[Claims]] — from `claim`, `renew`

## Tested by

4 tests inline in `crates/cl-server/src/claims.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --lib claims::
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The inline tests in `crates/cl-server/src/claims.rs` drive `Claims` with a fixed clock, so no test waits for real time. The API tests drive it through the explanation routes, in the agents test file of the API suite.

They hold in place:

- Notes held by another agent are left out of an agent's list, its own are kept, and claiming what it already holds reports no change. Claims of another repository do not mix.
- A claim lasts exactly the period: one second before the deadline it stays, at the deadline it goes, and a second `expire` reports nothing.
- `renew` extends only the claims of that agent in that repository.
- `release` frees a held note and says false for one that was not held.
- Over HTTP: two agents asking get different notes, the same agent asking again keeps its own, `?all=true` marks the held ones, and bad `agent` values are refused. A saved note frees its claim and moves `notes_rev`. A submission with faults keeps its claim.

The tests in `crates/cl-server/tests/api/repos.rs` and `crates/cl-server/tests/embed_job.rs` only read `/v1/status`, which tries to expire claims without waiting for the lock, so they run this module without asserting on it.

Left unprotected: nothing checks that claims vanish at a restart, since they are memory only. Expiry through a real request, a stale claim freeing a note for another agent, is held only by the unit test. `renew` is not checked as part of a listing request.

## Gotchas

- The period is one value for all claims. Renewing pushes every claim of that agent in that repository to a full period from now.
- Claims are not saved. After a restart every note looks free.

## See also

- [[_index]]
- [[cl-server]]
