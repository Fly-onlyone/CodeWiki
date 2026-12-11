---
tags: [core, codewiki, module]
---

# Commands Module (commands)

> `reindex`, `status`, `search` and `symbol`: the index as it is.

## Source

- `crates/codewiki/src/commands/index.rs` — module `codewiki::commands::index`

## How it works

1. `run` in [[Commands Module (codewiki)]] calls `reindex`. `reindex` calls `open_index`, then `reindex` (both in [[Service Module]]).
2. `run` in [[Commands Module (codewiki)]] calls `status`. `status` calls `open_index` in [[Service Module]], then `VaultMeta::load` in [[VaultMeta]], then `list` in [[Proposal Module]], then `is_stale` in [[Service Module]].
3. `run` in [[Commands Module (codewiki)]] calls `search`. `search` calls `open_index` in [[Service Module]].
4. `run` in [[Commands Module (codewiki)]] calls `symbol`. `symbol` calls `open_index` in [[Service Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn reindex(root: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn status(root: &Path, vault: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `search` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn symbol(root: &Path, name: String) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Service Module]] — uses `is_stale`, `open_index`, `reindex`
- [[Index]] — uses `files`, `find_symbols`, `symbols`
- [[Error Module]] — uses `Result`
- [[Proposal Module]] — uses `list`
- [[VaultMeta]] — uses `load`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
