---
tags: [core, codewiki, module]
---

# Workspace Module (commands)

> `contracts` and `workspace`.

## Source

- `crates/codewiki/src/commands/workspace.rs` — module `codewiki::commands::workspace`

## How it works

1. `run` in [[Commands Module (codewiki)]] calls `all_contracts`. `all_contracts` calls `workspace_contracts` in [[Workspace Module (cw-server)]], then `data_dir` in [[Paths Module]], then `print_json` in [[Commands Module (codewiki)]].
2. `run` in [[Commands Module (codewiki)]] calls `contracts`. `contracts` calls `open_index` in [[Service Module]], then `scan` in [[Contracts Module]], then `print_json` in [[Commands Module (codewiki)]].
3. `run` in [[Commands Module (codewiki)]] calls `workspace`. `workspace` calls `workspace` in [[Workspace Module (cw-server)]], then `data_dir` in [[Paths Module]], then `print_json` in [[Commands Module (codewiki)]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn all_contracts(json: bool) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn contracts(root: &Path, json: bool) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn workspace(json: bool) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Workspace Module (cw-server)]] — uses `workspace`, `workspace_contracts`
- [[Commands Module (codewiki)]] — uses `print_json`
- [[Error Module]] — uses `Result`
- [[Paths Module]] — uses `data_dir`
- [[Contracts Module]] — uses `scan`
- [[Service Module]] — uses `open_index`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
