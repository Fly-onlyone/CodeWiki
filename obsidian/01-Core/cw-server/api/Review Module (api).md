---
tags: [core, cw-server, module]
---

# Review Module (api)

> The proposals to change a note, and their review.

## Source

- `crates/cw-server/src/api/review.rs` — module `cw_server::api::review`

## How it works

What the functions of this module call:

1. `list_proposals` calls `blocking` in [[Api Module]], then `list` in [[Proposal Module]], then `Repo::open` in [[Repo (api)]].
2. `get_proposal` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `get`, then `patch_text`, then `proposed_text` (all in [[Proposal Module]]), then `parse_pictures` in [[cw-illustrate]], and 1 more.
3. `approve_proposal` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `approve_keeping` in [[Explanations Module]], then `index_notes` in [[Service Module]].
4. `reject_proposal` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `reject_by` in [[Explanations Module]].
5. `review_proposal` calls `blocking` in [[Api Module]], then `one_line`, then `Error::invalid` in [[Error]], then `Repo::open` in [[Repo (api)]], then `hold` in [[Explanations Module]], then `Held::now` in [[Proposal Module]], and 3 more.

1 more entry point: `decide_proposals`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

## See also

- [[_index]]
- [[cw-server]]
