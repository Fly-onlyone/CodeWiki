---
tags: [core, codelore-mcp]
---

# ClaimIds

> The agent ids this bridge lists notes under.

## What it does

When agents ask for waiting notes with a claim, the backend keeps those notes for the asker. `ClaimIds` gives every claiming listing its own id and remembers which note was listed under which id. The main agent, its background note writer and a writer started after `/clear` all share one bridge. With one id for all of them, a second batch was handed the notes the first still held.

## Source

- `crates/codelore-mcp/src/claims.rs` — definition of `ClaimIds`

## How it works

`next` makes a fresh id for a listing: the bridge's process id, a start time, and a counter. `hold` records, for each note in a listing, the pair of repository and note path with that id. When the agent submits a note, `agent_for` finds the id the note was listed under, matching by exact path or by note name, and falls back to the bridge's own id for a note not claimed here. `settle` forgets a note once the answer says it was saved or proposed, since the backend freed it then. The table is behind a mutex, and a poisoned lock is still used.

## Items

Declared as `pub(crate) struct ClaimIds`.

Members:

- `pub(crate) fn next(&self) -> String` — A new id for one listing: `<pid>-<start nanos>-<count>`, some 50 characters at the most, within the backend's 64.
- `pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(String, String), String>>` — internal method, returns `std::sync::MutexGuard<'_, HashMap<(String, String), String>>`; called by `ClaimIds::agent_for`, `ClaimIds::hold`, `ClaimIds::settle`.
- `pub(crate) fn hold(&self, repo: &str, agent: &str, queue: &Value)` — note that the notes `queue` lists in `repo` were listed under `agent`.
- `pub(crate) fn agent_for(&self, repo: &str, note: &str) -> String` — the id to submit `note` under: the id of the listing that claimed it, or the bridge's own when it was not claimed through this bridge.
- `pub(crate) fn settle(&self, repo: &str, note: &str, outcome: &Value)` — forget the note an answer saved or proposed: the backend freed it.

## Depends on

- [[Claims Module (codelore-mcp)]] — uses `agent_id`, `held_key`
- [[Format Module]] — uses `field`, `rows`

## Used by

- [[Bridge]] — from `Bridge`

## Tested by

- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp tests::texts::
```

## What the tests protect

The tests use a fresh `ClaimIds` with made-up listings. Each listing gets a different id, which starts with the bridge's own id and fits the backend's limit of 64 characters. A note is submitted under the id of the listing that claimed it, whether it is named by its path or by its name in any case. A note not claimed here, or claimed in another repository, goes with the bridge's own id. A saved or proposed note is forgotten, and one refused with faults stays held.

The tests do not cover two listings that hold the same note, two notes with the same name in one repository, or use from several threads at once. They also do not run `list_waiting_notes` and `submit_note`, so whether those tools call `hold` and `settle` is not checked there.

## Gotchas

- Ids stay within the backend's 64-character limit.
- Name matching ignores case and a trailing `.md`, because that is how the backend reads a note name.
- A note that failed to save stays held, so the writer can try again under the same id.
- The table lives only in this process; a restarted bridge starts with an empty one.

## See also

- [[_index]]
- [[Claims Module (codelore-mcp)]]
