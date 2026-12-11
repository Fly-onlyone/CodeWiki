---
tags: [core, codewiki, module]
---

# Testing Module

> `tests`, `impacted-tests` and `coverage`.

## Source

- `crates/codewiki/src/commands/testing.rs` — module `codewiki::commands::testing`

## How it works

1. `run` in [[Commands Module (codewiki)]] calls `impacted_tests`. `impacted_tests` calls `open_index` in [[Service Module]], then `working_tree_changes` in [[Gitintel Module]], then `impacted_tests` in [[Testmap Module]], then `VaultMeta::load` in [[VaultMeta]], then `name_notes` in [[Suites Module]], then `print_json` in [[Commands Module (codewiki)]].
2. `run` in [[Commands Module (codewiki)]] calls `coverage`. `coverage` calls `open_index` in [[Service Module]], then `import`, then `save`, then `load` (all in [[Coverage Module]]), then `Error::not_found` in [[Error]], then `report` in [[Coverage Module]], and 1 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `impacted_tests` — internal function, returns `Result<()>`; called by `run`.
- `coverage` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Coverage Module]] — uses `import`, `load`, `report`, `save`
- [[Testmap Module]] — uses `impacted_tests`, `test_map`
- [[Commands Module (codewiki)]] — uses `print_json`
- [[Error Module]] — uses `Result`
- [[Gitintel Module]] — uses `working_tree_changes`
- [[Service Module]] — uses `open_index`
- [[Suites Module]] — uses `name_notes`
- [[Error]] — uses `not_found`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
