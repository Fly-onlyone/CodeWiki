---
tags: [core, cw-server, module]
---

# Review Module (api)

> The proposals to change a note, and their review.

## What it does

A proposal is a change queued for a note that a person edited by hand, or that an agent wrote. This module holds the routes to list proposals, read one with its patch and the text it would write, approve or reject one, approve or reject several, and the route a reviewing agent uses to approve or hold. The desktop app's Review page uses them.

## Source

- `crates/cw-server/src/api/review.rs` — module `cw_server::api::review`

## How it works

`get_proposal` returns the proposal, its patch, the proposed text and the pictures an agent's proposal would add. `approve_proposal` takes the write lock, applies the proposal through `approve_keeping` (a retire proposal can keep chosen notes as history), re-indexes the notes and signals a change. `reject_proposal` records a rejection.

`review_proposal` is the one route a reviewing agent uses. `by` and `reason` are cut to one line and length checked, 128 and 500 characters. `hold` records who and why and writes nothing. `approve` is refused for a retire proposal, whoever asks, since deleting notes waits for a person. Otherwise it writes the text, records the reviewer and indexes. `decide_proposals` takes approve or reject for a list of ids, gives each its own result, and indexes when any approval worked.

## Items

- `pub(super) struct ProposalDetail` — internal struct; used by `get_proposal`.
- `list_proposals` — internal function, returns `Api<Vec<proposal::Proposal>>`; called by `routes`.
- `get_proposal` — internal function, returns `Api<ProposalDetail>`; called by `routes`.
- `pub(super) struct ApproveBody` — what an approval may say beside the proposal's id.
- `const MAX_BY_LEN: usize` — the longest `by` of a reviewer's decision.
- `const MAX_HOLD_REASON_LEN: usize` — the longest reason a reviewer gives for holding a proposal.
- `fn one_line(text: &str) -> String` — `text` on one line: every run of blanks, newlines included, becomes one space, and none is left at either end.
- `approve_proposal` — internal function, returns `Api<proposal::Proposal>`; called by `routes`.
- `reject_proposal` — internal function, returns `Api<proposal::Proposal>`; called by `routes`.
- `pub(super) struct ReviewBody` — what a reviewing agent decides about a pending proposal.
- `review_proposal` — A reviewer's decision about a pending proposal, the only route it uses. `approve` writes the proposed text into the note and records `by` as who decided; it is refused for a proposal that deletes notes, whichever client asks. `hold` leaves the proposal pending for a person and records `by` and `reason`; nothing is written to the notes.
- `pub(super) struct DecideBody` — internal struct; used by `decide_proposals`.
- `decide_proposals` — approve or reject several proposals at once. Each gets its own result, so one that cannot be decided does not stop the others.

## Depends on

- [[Proposal Module]] — uses `Proposal`, `get`, `list`, `now`
- [[Explanations Module]] — uses `approve_keeping`, `approve_keeping_by`, `decide_all`, `hold`
- [[Repo (api)]] — uses `index`, `open`, `vault`
- [[Api Module]] — uses `Api`, `blocking`
- [[cw-illustrate]] — uses `parse_pictures`
- [[Service Module]] — uses `index_notes`
- [[Error]] — uses `invalid`
- [[Picture]] — uses `Picture`

## Used by

- [[Api Module]] — from `routes`

## Tested by

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

The two listed test files do not reach the review routes. The full repository flow in `crates/cw-server/tests/api/repos.rs` edits a note, sees the update propose a change, reads the proposal with its patch and approves it through the plain approve route, and checks that the note then holds the text and that the next update proposes nothing. The embedding job tests are about another module.

Left unprotected in these files: the reviewer route (hold, the refusal to approve a proposal that deletes notes, the length limits of `by` and `reason`), rejection, `keep` on a retire proposal and the batch route. Check for tests of those in the other api test files before changing them.

## Gotchas

- A reviewer never rejects; it can only approve or hold.
- A line break in `by` or `reason` would break the Review page line, so both are flattened to one line before the length check.
- In `decide_proposals`, one failure does not stop the others; read each result.
- Index and write lock are taken only for approvals; rejection does not re-index.

## See also

- [[_index]]
- [[cw-server]]
