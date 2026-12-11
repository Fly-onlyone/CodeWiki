---
tags: [core, codewiki, module]
---

# Check Module

> `codewiki check`: every analysis, for CI.

## Source

- `crates/codewiki/src/commands/check.rs` — module `codewiki::commands::check`

## How it works

1. `run` in [[Commands Module (codewiki)]] calls `check`. `check` calls `Level::parse` in [[Level]], then `Error::invalid` in [[Error]], then `open_index` in [[Service Module]], then `check`, then `to_text`, then `to_sarif` (all in [[Ci Module]]), and 3 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `check` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Ci Module]] — uses `check`, `fails`, `to_junit`, `to_sarif`
- [[Error]] — uses `invalid`, `io`
- [[Error Module]] — uses `Result`
- [[Service Module]] — uses `open_index`
- [[Level]] — uses `parse`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
