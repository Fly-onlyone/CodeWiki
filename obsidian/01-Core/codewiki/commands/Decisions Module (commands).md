---
tags: [core, codewiki, module]
---

# Decisions Module (commands)

> `decisions`, `why` and `agent-docs`.

## Source

- `crates/codewiki/src/commands/decisions.rs` — module `codewiki::commands::decisions`

## How it works

1. `run` in [[Commands Module (codewiki)]] calls `decisions`. `decisions` calls `create` in [[Decisions Module]], then `open_index` in [[Service Module]], then `list` in [[Decisions Module]].
2. `run` in [[Commands Module (codewiki)]] calls `why`. `why` calls `open_index` in [[Service Module]], then `why` in [[Decisions Module]].
3. `run` in [[Commands Module (codewiki)]] calls `agent_docs`. `agent_docs` calls `open_index` in [[Service Module]], then `apply` in [[Agentdocs Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn decisions(root: &Path, new: Option<String>) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn why(root: &Path, target: String) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn agent_docs(root: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Decisions Module]] — uses `create`, `list`, `why`
- [[cw-core]] — uses `VAULT_DIR`
- [[Error Module]] — uses `Result`
- [[Agentdocs Module]] — uses `apply`
- [[Service Module]] — uses `open_index`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
