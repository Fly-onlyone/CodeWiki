---
tags: [core, codewiki, module]
---

# Proposals Module

> `proposals`, `approve` and `reject`.

## What it does

When a person edits a wiki note by hand, CodeWiki stops overwriting it and queues its own changes as proposals for review. This module is the command line way to see and decide them: `proposals` lists them, `approve` applies one to its note, and `reject` drops one.

## Source

- `crates/codewiki/src/commands/proposals.rs` — module `codewiki::commands::proposals`

## How it works

`proposals` reads the proposal files of the vault and prints one line for each: id, status, note path and the reason. It prints every proposal, including those already decided.

`approve` calls `explanations::approve_keeping` with the id and a list of parts to keep. The comment in the code says retire proposals and an agent's text follow the same steps as the backend does, so the command line and the app give the same result. It prints `applied <id> to <note>`.

`reject` calls `explanations::reject` and prints `rejected <id>`. An unknown id comes back as an error from the called function.

## Items

- `pub(super) fn proposals(vault: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn approve(root: &Path, id: String, keep: Vec<String>) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn reject(root: &Path, id: String) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Explanations Module]] — uses `approve_keeping`, `reject`
- [[Error Module]] — uses `Result`
- [[Proposal Module]] — uses `list`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

No test reaches this code.

## Gotchas

- `approve` changes a note in the wiki; for retire proposals, it deletes notes. Read the proposal first.
- The project rules say that sync-kind proposals which only refresh generated facts may be approved here, but any other proposal is the owner's to decide. An agent must not approve them.
- `proposals` lists decided ones too, so check the status column.
- No test reaches this module directly.

## See also

- [[_index]]
- [[codewiki]]
