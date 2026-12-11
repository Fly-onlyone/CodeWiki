---
tags: [core, codewiki-mcp, module]
---

# Review Module (tools)

> The tools of the agent that reviews wiki proposals.

## Source

- `crates/codewiki-mcp/src/tools/review.rs` — module `codewiki_mcp::tools::review`

## How it works

1. `Bridge::decide_proposal` in [[codewiki-mcp]] calls `one_line`.
2. `Bridge::get_proposals` in [[codewiki-mcp]] calls `proposals_text`. `proposals_text` calls `pending_rows`, then `held_text`, then `field` in [[Format Module]], then `proposal_subject`. `held_text` calls `field` in [[Format Module]]. `proposal_subject` calls `field`, then `rows` (both in [[Format Module]]).
3. `Bridge::get_proposals` in [[codewiki-mcp]] calls `proposal_text`. `proposal_text` calls `field` in [[Format Module]], then `proposal_subject`, then `held_text`, then `rows` in [[Format Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[codewiki-mcp]] — from `decide_proposal`, `get_proposals`, `one_proposal_is_read_with_its_diff_cut_at_400_lines`, `the_pending_proposals_are_listed_one_line_each`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-mcp]]
