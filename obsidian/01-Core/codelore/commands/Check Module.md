---
tags: [core, codelore, module]
---

# Check Module

> `codelore check`: every analysis, for CI.

## What it does

`codelore check` runs every analysis in one go and turns the findings into a report that a CI system can read, then fails the build when findings reach a chosen severity. This module is the command's handler: it parses the options, calls the analysis in `cw-wiki`, writes the report and decides the exit result.

## Source

- `crates/codelore/src/commands/check.rs` — module `codelore::commands::check`

## How it works

`check` first reads `--fail-on`. The value `never` means no threshold. Anything else must parse as a level (note, warning or error), or the command stops with an invalid-input error before any work is done.

It opens the index and runs `ci::check` to get all findings. The report format comes from `--format`: `text`, `sarif` (pretty JSON) or `junit`. Any other value is an error. For JUnit, the gate level is the threshold, or error when the threshold is `never`.

The report goes to the file named by `--output`, or to standard output. A failed file write is an io error that names the path. Last, if a threshold is set and `ci::fails` says some finding is at or above it, the command returns an invalid-input error `check failed: findings at or above ...`, which makes the process exit with failure. The report is written before that decision, so CI always gets its artifact.

## Items

- `check` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Ci Module]] — uses `check`, `fails`, `to_junit`, `to_sarif`
- [[Error]] — uses `invalid`, `io`
- [[Error Module]] — uses `Result`
- [[Service Module]] — uses `open_index`
- [[Level]] — uses `parse`

## Used by

- [[Commands Module (codelore)]] — from `run`

## Tested by

No test reaches this code.

## Gotchas

- With `--fail-on never` the command always succeeds, even with errors in the report.
- The format is checked after the analysis ran, so a wrong `--format` costs the whole analysis before it fails.
- SARIF output ignores a serialization failure and writes an empty string.
- No test reaches this module.

## See also

- [[_index]]
- [[codelore]]
