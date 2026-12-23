---
tags: [core, codelore-mcp, module]
---

# Review Module (tools)

> The tools of the agent that reviews wiki proposals.

## What it does

A proposal is a change to a note that its owner edited by hand, which waits for review instead of being written. When the user turns on auto review, an agent may decide those proposals. This module holds the two tools for that agent: `get_proposals` to list or read proposals, and `decide_proposal` to approve one or hold it for the user. It also holds the text builders for their answers.

## Source

- `crates/codelore-mcp/src/tools/review.rs` — module `codelore_mcp::tools::review`

## How it works

`get_proposals` without an id lists the pending proposals, one line each: id, kind, the note, and the reason. Proposals a reviewer already held come last, marked to skip. With an id it shows the proposal in full: what a retire proposal would delete, who wrote it, and the diff, cut at 400 lines.

`decide_proposal` reads the owner's switch at every call, so a change in the app reaches a reviewer that is running. If auto review is not on, it answers that the user decides. It requires the agent's own model id, trims it to one line and 80 characters, and records the decision as auto review with that id.

On approve, it first reads the proposal. A retire proposal (which deletes notes) is never approved: the agent is told to hold it. Otherwise it asks the backend to approve, which writes the text into the note. On hold, a one-line reason is required, and the user reads it later. Any other decision word is refused: a reviewer never rejects.

## Items

- `pub(crate) const REVIEW_OFF: &str` — what `decide_proposal` answers while auto review is not on.
- `pub(crate) const RETIRE_HELD: &str` — what `decide_proposal` answers to an approval of a proposal that deletes notes.
- `pub(crate) const MAX_MODEL_LEN: usize` — the longest model name `decide_proposal` records.
- `pub(crate) fn one_line(text: &str) -> String` — `text` on one line: every run of blanks, newlines included, becomes one space, and none is left at either end.
- `pub(crate) const MAX_DIFF_LINES: usize` — the most lines of a diff that `get_proposals` shows.
- `pub(crate) fn pending_rows(listing: &Value) -> Vec<&Value>` — the pending proposals of a listing, in the order the backend gave.
- `pub(crate) fn held_text(proposal: &Value) -> Option<String>` — what a reviewer needs to know of a hold: who held it and why.
- `pub(crate) fn proposal_subject(proposal: &Value) -> String` — the note a proposal is about, or what a retire proposal deletes.
- `pub(crate) fn proposals_text(listing: &Value) -> String` — one line for each pending proposal: those no reviewer held first, then the held ones, each marked `(held: skip)` with who held it and why.
- `pub(crate) fn proposal_text(id: &str, found: &Value) -> String` — one proposal in full: what it is, what it would delete, and its diff.

## Depends on

- [[Format Module]] — uses `field`, `rows`
- [[Bridge Module]] — uses `text`

## Used by

- [[codelore-mcp]] — from `decide_proposal`, `get_proposals`, `one_proposal_is_read_with_its_diff_cut_at_400_lines`, `the_pending_proposals_are_listed_one_line_each`

## Tested by

- `crates/codelore-mcp/src/tests/review.rs`

```sh
cargo test -p codelore-mcp tests::review::
```

## Gotchas

- Refusals are normal text, not errors, so the agent reads them and goes on.
- Deleting notes always waits for the user, even with auto review on.
- Held proposals still count as pending, but the list tells the agent to skip them.
- A proposal with no kind is shown as the sync kind.

## See also

- [[_index]]
- [[codelore-mcp]]
