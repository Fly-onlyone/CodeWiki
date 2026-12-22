---
tags: [core, codelore, module]
---

# Commands Module (codelore)

> One handler for each subcommand that works on a repository, and the dispatch to them.

## What it does

This module is the dispatch of the `codelore` command line. It takes the parsed command and calls the one handler for it. The handlers live in the submodules, grouped by what they do: analysis, check, decisions, index, proposals, testing, update, vault and workspace.

## Source

- `crates/codelore/src/commands.rs` — module `codelore::commands`

## How it works

`run` first handles `serve` and `migrate-vault`, which need no resolved repository (`migrate-vault` takes its own path, or the repository argument). For every other command it resolves the repository path to a full path and finds its vault folder. It then loads the settings the backend keeps (the data folder, under the environment) and configures the semantic search, so the embedder chosen in the app is the one the command line uses. Then it matches the command and calls its handler with the root, the vault, and the JSON flag where one applies.

`print_json` is the shared way to print a result as pretty JSON. An encoding failure becomes an external error.

## Items

- `fn print_json(encoded: serde_json::Result<String>) -> Result<()>` — print a result encoded with `serde_json::to_string_pretty`.
- `pub(crate) fn run(cli: Cli) -> Result<()>` — run the subcommand of `cli`.

Submodules: [[Analysis Module]], [[Check Module]], [[Decisions Module (commands)]], [[Commands Module (commands)]], [[Proposals Module]], [[Testing Module]], [[Update Module (commands)]], [[Vault Module]], [[Workspace Module (commands)]].

## Depends on

- [[Analysis Module]] — uses `dead_code`, `doc_drift`, `health`, `hotspots`
- [[Commands Module (commands)]] — uses `reindex`, `search`, `status`, `symbol`
- [[Decisions Module (commands)]] — uses `agent_docs`, `decisions`, `why`
- [[Proposals Module]] — uses `approve`, `proposals`, `reject`
- [[Testing Module]] — uses `coverage`, `impacted_tests`, `tests`
- [[Workspace Module (commands)]] — uses `all_contracts`, `contracts`, `workspace`
- [[Error]] — uses `external`, `io`
- [[cl-core]] — uses `VAULT_DIR`

## Used by

- [[Testing Module]] — from `coverage`, `impacted_tests`, `tests`
- [[Workspace Module (commands)]] — from `all_contracts`, `contracts`, `workspace`
- [[Analysis Module]] — from `refactor`, `security`
- [[codelore]] — from `main`

## Tested by

No test reaches this code.

## Gotchas

- Hook, SentryTest, Agents, Serve and MigrateVault are handled before this point. They reach the unreachable branches only if the main function changes.
- A missing repository path fails here with an io error before any handler runs.
- `init` and `update` run the same handler.

## See also

- [[_index]]
- [[codelore]]
