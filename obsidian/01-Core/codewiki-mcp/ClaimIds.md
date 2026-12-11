---
tags: [core, codewiki-mcp]
---

# ClaimIds

> The agent ids this bridge lists notes under.

## What it does

Every listing that claims gets an id of its own: the main agent, its background note writer and a note writer launched after `/clear` all run through one bridge, and with one id for all of them a second batch was handed the notes the first still held. A submission sends the id its note was listed under.

## Source

- `crates/codewiki-mcp/src/claims.rs` — definition of `ClaimIds`

## How it works

What the functions of this type call:

1. `next` calls `agent_id` in [[Claims Module (codewiki-mcp)]].
2. `hold` calls `lock`, then `rows`, then `field` (both in [[Format Module]]).
3. `agent_for` calls `lock`, then `held_key`, then `agent_id` (both in [[Claims Module (codewiki-mcp)]]).
4. `settle` calls `field` in [[Format Module]], then `lock`, then `held_key` in [[Claims Module (codewiki-mcp)]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

Declared as `pub(crate) struct ClaimIds`.

Members:

- `pub(crate) fn next(&self) -> String` — A new id for one listing: `<pid>-<start nanos>-<count>`, some 50 characters at the most, within the backend's 64.
- `pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(String, String), String>>` — internal method, returns `std::sync::MutexGuard<'_, HashMap<(String, String), String>>`; called by `ClaimIds::agent_for`, `ClaimIds::hold`, `ClaimIds::settle`.
- `pub(crate) fn hold(&self, repo: &str, agent: &str, queue: &Value)` — note that the notes `queue` lists in `repo` were listed under `agent`.
- `pub(crate) fn agent_for(&self, repo: &str, note: &str) -> String` — the id to submit `note` under: the id of the listing that claimed it, or the bridge's own when it was not claimed through this bridge.
- `pub(crate) fn settle(&self, repo: &str, note: &str, outcome: &Value)` — forget the note an answer saved or proposed: the backend freed it.

## Depends on

- [[Claims Module (codewiki-mcp)]] — uses `agent_id`, `held_key`
- [[Format Module]] — uses `field`, `rows`

## Used by

- [[codewiki-mcp]] — from `a_saved_or_proposed_note_is_forgotten_and_a_fault_keeps_it`, `each_claiming_listing_has_an_id_of_its_own`, `list_waiting_notes`, `submit_note`
- [[Bridge]] — from `Bridge`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[Claims Module (codewiki-mcp)]]
