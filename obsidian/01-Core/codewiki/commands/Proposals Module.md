---
tags: [core, codewiki, module]
---

# Proposals Module

> `proposals`, `approve` and `reject`.

## Source

- `crates/codewiki/src/commands/proposals.rs` — module `codewiki::commands::proposals`

## How it works

1. `run` in [[Commands Module (codewiki)]] calls `proposals`. `proposals` calls `list` in [[Proposal Module]].
2. `run` in [[Commands Module (codewiki)]] calls `approve`. `approve` calls `approve_keeping` in [[Explanations Module]].
3. `run` in [[Commands Module (codewiki)]] calls `reject`. `reject` calls `reject` in [[Explanations Module]].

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

## See also

- [[_index]]
- [[codewiki]]
