---
tags: [core, codelore-mcp, module]
---

# Claims Module (codelore-mcp)

> The ids this bridge lists notes under, and the notes each id holds.

## What it does

This module lets the bridge name itself to the backend, and track which wiki notes each of its listings claimed. [[ClaimIds]] holds the table; `agent_id` is the bridge's own name; `held_key` finds a note in the table.

## Source

- `crates/codelore-mcp/src/claims.rs` — module `codelore_mcp::claims`

## How it works

`agent_id` is made once per process from the process id and the time, and kept in a `OnceLock`. `ClaimIds::next` adds a count to it for each claiming listing. `held_key` looks for a note first by the exact key. If that fails, it compares the last path part of every held note of the same repository with the wanted name, ignoring case and `.md`.

## Items

- [[ClaimIds]] — the agent ids this bridge lists notes under.
- `held_key` — the key of the note that `note` names in `repo`, read as the backend reads it: a vault path, or a note's name, which is its file name without `.md` in any case.
- `pub(crate) fn agent_id() -> &'static str` — names this bridge process to the backend, so it can keep notes for it. Made once. A listing that claims adds a count to it (`ClaimIds::next`); a note not claimed through this bridge is submitted under it alone.

## Used by

- [[ClaimIds]] — from `agent_for`, `next`, `settle`

## Tested by

- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp tests::texts::
```

## What the tests protect

The tests promise that the bridge names itself once per process: the id starts with the process id and stays the same. Each claiming listing gets a different id that builds on it and fits in the backend's limit of 64 characters.

A claimed note is submitted under the id of the listing that claimed it, whether it is named by its vault path or by its name in any case, with or without `.md`. A note that was not claimed, or that belongs to another repository, goes under the bridge's own id. A submission that was saved or proposed frees the note. A submission with faults keeps it.

The tests call the table directly. No test in this crate checks that the listing and submit tools call it. No test has two notes with the same file name, so which one a bare name picks is open.

## Gotchas

- `agent_id` stays the same for the whole process; do not use it to tell two listings apart. Use the counted ids.
- Name matching returns the first match, so two notes with the same file name in different folders of one repository could be confused.

## See also

- [[_index]]
- [[codelore-mcp]]
