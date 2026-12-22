---
tags: [core, cl-server]
---

# Claims

> `Claims` struct defined in `cl_server::claims` with 5 methods.

## What it does

`Claims` is the table of waiting notes that are lent to agents. When an agent asks for notes to explain, the server lists them and marks them as held by that agent, so other agents get different notes.

## Source

- `crates/cl-server/src/claims.rs` — definition of `Claims`

## How it works

`list_explanations` in [[Api Module]] calls `expire` to drop old claims, `others` to find notes held by other agents, and `claim` to lend the listed notes to the asker. `write_explanation` calls `release` for the note just written, and `renew` to keep that agent's other claims alive. A claim lasts one period, set in [[Claims Module]]. `claim` and `expire` return true when something changed, so the caller can raise the notes counter that clients watch.

## Items

Declared as `pub(crate) struct Claims`.

Members:

- `pub fn expire(&mut self, now: Instant) -> bool` — drop the claims that ran out. True when any went.
- `pub fn others(&self, repo: &str, agent: Option<&str>) -> Vec<String>` — the notes of `repo` held by an agent other than `agent`; with `None`, every held note.
- `pub fn claim(&mut self, repo: &str, agent: &str, notes: &[String], now: Instant) -> bool` — lend `notes` to `agent`. True when anything changed.
- `pub fn renew(&mut self, repo: &str, agent: &str, now: Instant)` — push every claim `agent` holds in `repo` to a full period from now.
- `pub fn release(&mut self, repo: &str, note: &str) -> bool` — free one note. True when it was held.

## Depends on

- [[Claims Module]] — uses `period`

## Used by

- [[Api Module]] — from `backend_status`, `lock_claims`
- [[Notes Module (api)]] — from `list_explanations`, `write_explanation`
- [[Inner]] — from `Inner`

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

The inline tests in `crates/cl-server/src/claims.rs` call each method of `Claims` with a fixed clock, and the agents tests of the API suite drive it through the explanation routes.

They hold in place:

- `others` leaves out notes held by another agent and keeps the agent's own, keeps repositories apart, and with no agent lists every held note, sorted. `claim` reports a change only when the holder is new.
- `expire` drops a claim exactly at its deadline, not a second before, and reports a change only when something went.
- `renew` moves only the claims of that agent in that repository.
- `release` frees a held note and reports false for one that was not held.
- Over HTTP: two agents get different notes, the same agent asking again keeps its own, and `all=true` marks held notes. Bad `agent` values are refused. A saved note frees its claim and raises `notes_rev`, and a refused submission keeps the claim.

The tests in `crates/cl-server/tests/api/repos.rs` and `crates/cl-server/tests/embed_job.rs` reach `Claims` only through `/v1/status`, which tries to expire claims without waiting for the lock, and assert nothing about it.

Left unprotected: the rule "claim and list under one lock" has no concurrency test, so two agents racing for the same note are not tried. `renew` is not checked through a save of a different note. Expiry through a real listing request has no API test.

## Gotchas

- Claim and list under one lock, or two agents can get the same note.
- Asking again with the same agent id keeps its own notes in the list. `others` leaves out only other agents' notes.
- With `None` as agent, `others` returns every held note.

## See also

- [[_index]]
- [[Claims Module]]
