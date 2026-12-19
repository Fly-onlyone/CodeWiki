---
tags: [core, codelore, module]
---

# Workspace Module (commands)

> `contracts` and `workspace`.

## What it does

This module holds the `codelore` handlers of three commands that look across projects: `contracts` lists the HTTP routes one repository provides and the URL paths it calls, `workspace` summarises every repository the backend manages, and the all-repositories form of `contracts` matches calls of one repository against routes of all.

## Source

- `crates/codelore/src/commands/workspace.rs` — module `codelore::commands::workspace`

## How it works

`contracts` opens the index of one repository and runs `contracts::scan`. It prints the provided routes (method, path, file and line) and the consumed paths, or JSON.

`all_contracts` and `workspace` do not use one repository's index. They read the data folder, where the list of registered repositories lives, and call `cw_server::workspace`. `all_contracts` prints, for each repository, how many routes it provides and consumes, the repositories that could not be read, the matched calls with the repositories that answer them, the calls no repository answers, and the routes nothing calls. `workspace` prints each repository's name and path with its files, symbols, notes, pending proposals and stale flag, its top hotspots, an error line when the repository could not be read, and finally the external packages shared by repositories. With no repository it says that none is registered.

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

## Gotchas

- Matching is lexical, as the scan is: a path built at run time is not seen, so it may show as unprovided or unconsumed.
- The cross-repository forms read the data folder, so they report on the repositories registered on this machine, not on the one given by `--repo`.
- A repository that fails to load is shown with an error and skipped rather than failing the whole command.
- No test reaches this module.

## See also

- [[_index]]
- [[codelore]]
