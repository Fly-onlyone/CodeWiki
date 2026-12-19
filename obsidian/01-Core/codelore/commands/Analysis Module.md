---
tags: [core, codelore, module]
---

# Analysis Module

> The analyses that print findings: dead code, documentation drift, health, hotspots, risk, security and refactoring.

## What it does

This module holds the command line handlers for the analysis commands of `codelore`: dead code, documentation drift, file health, hotspots, risk, security findings and the refactoring plan. Each one opens the index of the repository, asks the analysis code in `cw-wiki` for its result, and prints it for a person or, for two of them, as JSON. The analysis itself lives elsewhere; this file only chooses the output.

## Source

- `crates/codelore/src/commands/analysis.rs` — module `codelore::commands::analysis`

## How it works

Every handler starts with `service::open_index`, except `security`, which parses `--level` first. It then calls one analysis function and prints the rows.

- `dead_code` prints one line for each symbol: certainty, place, name, kind, size and reason.
- `doc_drift` prints the share of source files that a note cites, then each drift item, then each undocumented path.
- `health` prints a score out of ten with the detector messages, and skips files with no findings.
- `hotspots` loads the git statistics and prints the top 25 files with score, commits, lines and bus factor (how few people hold the knowledge).
- `risk` has two modes. With a file, it prints that file's level, score and reasons, and turns backslashes into slashes first. Without one, it takes the uncommitted changes of the working tree and prints the risk of the change as a whole: files that usually change together but are missing, and how many outside files depend on it.
- `security` scans, drops findings below the level, and prints them, as JSON when asked, with a count.
- `refactor` builds the plan, cuts it to `--limit`, and prints numbered suggestions with their evidence and steps, or `nothing to suggest`.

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
- [[cw-client]] — uses `replace`
- [[Commands Module (codewiki)]] — uses `print_json`
- [[Error Module]] — uses `Result`
- [[Refactor Module]] — uses `plan`
- [[Security Module]] — uses `scan`
- [[Service Module]] — uses `open_index`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

No test reaches this code.

## Gotchas

- Only `security` and `refactor` accept `--json`; the other handlers always print text.
- An unknown `--level` for `security` is an invalid-input error, raised before the index opens, so a typo fails fast.
- `hotspots` has a fixed limit of 25; `refactor` takes its limit from the caller.
- `risk` without a file reads the working tree, so its answer changes as soon as files change; with no changes it reports zero changed files.
- No test reaches this module.

## See also

- [[_index]]
- [[codelore]]
