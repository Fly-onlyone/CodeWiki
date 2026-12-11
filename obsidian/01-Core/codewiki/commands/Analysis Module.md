---
tags: [core, codewiki, module]
---

# Analysis Module

> The analyses that print findings: dead code, documentation drift, health, hotspots, risk, security and refactoring.

## Source

- `crates/codewiki/src/commands/analysis.rs` — module `codewiki::commands::analysis`

## How it works

1. `run` in [[Commands Module (codewiki)]] calls `dead_code`. `dead_code` calls `open_index` in [[Service Module]], then `dead_code` in [[Health Module]].
2. `run` in [[Commands Module (codewiki)]] calls `doc_drift`. `doc_drift` calls `open_index` in [[Service Module]], then `doc_drift` in [[Health Module]].
3. `run` in [[Commands Module (codewiki)]] calls `health`. `health` calls `open_index` in [[Service Module]], then `file_health` in [[Health Module]].
4. `run` in [[Commands Module (codewiki)]] calls `hotspots`. `hotspots` calls `open_index` in [[Service Module]], then `load`, then `hotspots` (both in [[Gitintel Module]]).
5. `run` in [[Commands Module (codewiki)]] calls `risk`. `risk` calls `open_index` in [[Service Module]], then `load`, then `file_risk`, then `working_tree_changes`, then `change_risk` (all in [[Gitintel Module]]).

2 more entry points: `security`, `refactor`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn dead_code(root: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn doc_drift(root: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn health(root: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn hotspots(root: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn risk(root: &Path, file: Option<String>) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn security(root: &Path, json: bool, level: String) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn refactor(root: &Path, json: bool, limit: usize) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Gitintel Module]] — uses `change_risk`, `file_risk`, `hotspots`, `load`
- [[Health Module]] — uses `dead_code`, `doc_drift`, `file_health`
- [[Commands Module (codewiki)]] — uses `print_json`
- [[Error Module]] — uses `Result`
- [[Refactor Module]] — uses `plan`
- [[Security Module]] — uses `scan`
- [[Service Module]] — uses `open_index`
- [[Error]] — uses `invalid`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
