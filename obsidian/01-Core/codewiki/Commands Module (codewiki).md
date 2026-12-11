---
tags: [core, codewiki, module]
---

# Commands Module (codewiki)

> One handler for each subcommand that works on a repository, and the dispatch to them.

## Source

- `crates/codewiki/src/commands.rs` — module `codewiki::commands`

## How it works

1. `refactor` and `security` in [[Analysis Module]], and 5 more, call `print_json`. `print_json` calls `Error::external` in [[Error]].
2. `main` in [[codewiki]] calls `run`. `run` calls `run` in [[Serve Module]], then `Error::io` in [[Error]], then `Resolved::load` in [[Resolved]], then `data_dir` in [[Paths Module]], then `configure` in [[Semantic Module]], then `run` in [[Update Module (commands)]], and 23 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `fn print_json(encoded: serde_json::Result<String>) -> Result<()>` — print a result encoded with `serde_json::to_string_pretty`.
- `pub(crate) fn run(cli: Cli) -> Result<()>` — run the subcommand of `cli`.

Submodules: [[Analysis Module]], [[Check Module]], [[Decisions Module (commands)]], [[Commands Module (commands)]], [[Proposals Module]], [[Testing Module]], [[Update Module (commands)]], [[Workspace Module (commands)]].

## Depends on

- [[Analysis Module]] — uses `dead_code`, `doc_drift`, `health`, `hotspots`
- [[Commands Module (commands)]] — uses `reindex`, `search`, `status`, `symbol`
- [[Decisions Module (commands)]] — uses `agent_docs`, `decisions`, `why`
- [[Proposals Module]] — uses `approve`, `proposals`, `reject`
- [[Testing Module]] — uses `coverage`, `impacted_tests`, `tests`
- [[Workspace Module (commands)]] — uses `all_contracts`, `contracts`, `workspace`
- [[Error]] — uses `external`, `io`
- [[codewiki]] — uses `Cli`

## Used by

- [[Testing Module]] — from `coverage`, `impacted_tests`, `tests`
- [[Workspace Module (commands)]] — from `all_contracts`, `contracts`, `workspace`
- [[Analysis Module]] — from `refactor`, `security`
- [[codewiki]] — from `main`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
