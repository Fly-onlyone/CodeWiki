---
tags: [core, codelore, module]
---

# Testing Module

> `tests`, `impacted-tests` and `coverage`.

## What it does

This module serves the three `codelore` commands about tests: `tests` shows which source files tests reach, `impacted-tests` says which tests to run after a change, and `coverage` reads a coverage report and ranks the files that are least covered. It helps a developer or an agent decide what to run and where to add tests.

## Source

- `crates/codelore/src/commands/testing.rs` — module `codelore::commands::testing`

## How it works

`tests` builds the test map from the index and, if the vault loads, names the suite note of each test file. It prints the total, one row for each file that has unit tests or is reached directly or indirectly, an `untested` line for each file no test reaches, and a `suite` line for each test file with a note. The indirect column is the count in `indirect_total`, not the length of the `indirect` list, which holds only the first 8 names. `--json` prints the whole map, with both the names and the count.

`impacted_tests` takes the files given on the command line, or the uncommitted changes of the working tree when none are given. It prints how many tests the change reaches, each test file with its distance in hops, test count and suite note, each changed file no test reaches, and the commands to run.

`coverage` has three steps. With `--report <path>` it imports that file, making the path absolute from where the command runs. Without it, it tries a report at a conventional place. A fresh report is saved in the index. When none is found, it loads the last saved one, or fails with a `not found` error that says to pass `--report`. Then it prints the total percentage, the least covered files with score, percentage and uncovered lines, and the files missing from the report.

## Items

- `impacted_tests` — internal function, returns `Result<()>`; called by `run`.
- `coverage` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Coverage Module]] — uses `import`, `load`, `report`, `save`
- [[Testmap Module]] — uses `impacted_tests`, `test_map`
- [[Error Module]] — uses `Result`
- [[Gitintel Module]] — uses `working_tree_changes`
- [[Service Module]] — uses `open_index`
- [[Suites Module]] — uses `name_notes`
- [[Commands Module (codelore)]] — uses `print_json`
- [[Error]] — uses `not_found`

## Used by

- [[Commands Module (codelore)]] — from `run`

## Tested by

No test reaches this code.

## Gotchas

- A relative `--report` path is relative to the current folder, not to `--repo`.
- A missing conventional report is not an error when an older one was saved; the old numbers are then shown again.
- Suite note names are optional: when the vault cannot be loaded, the commands still work, only without the names.
- In the `tests` listing the indirect number is the true count, while the JSON names at most 8 indirect test files for a file.
- The test map says a file is reached, not that it is well checked.
- No test reaches this module.

## See also

- [[_index]]
- [[codelore]]
