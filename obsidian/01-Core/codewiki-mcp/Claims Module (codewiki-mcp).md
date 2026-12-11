---
tags: [core, codewiki-mcp, module]
---

# Claims Module (codewiki-mcp)

> The ids this bridge lists notes under, and the notes each id holds.

## Source

- `crates/codewiki-mcp/src/claims.rs` — module `codewiki_mcp::claims`

## How it works

1. `ClaimIds::agent_for` and `ClaimIds::settle` in [[ClaimIds]] call `held_key`.
2. `ClaimIds::agent_for` and `ClaimIds::next` in [[ClaimIds]] call `agent_id`.

## Items

- [[ClaimIds]] — the agent ids this bridge lists notes under.
- `held_key` — the key of the note that `note` names in `repo`, read as the backend reads it: a vault path, or a note's name, which is its file name without `.md` in any case.
- `pub(crate) fn agent_id() -> &'static str` — names this bridge process to the backend, so it can keep notes for it. Made once. A listing that claims adds a count to it (`ClaimIds::next`); a note not claimed through this bridge is submitted under it alone.

## Used by

- [[codewiki-mcp]] — from `a_saved_or_proposed_note_is_forgotten_and_a_fault_keeps_it`, `each_claiming_listing_has_an_id_of_its_own`, `the_agent_id_is_made_once`
- [[ClaimIds]] — from `agent_for`, `next`, `settle`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-mcp]]
