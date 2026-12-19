---
tags: [core, codelore, module]
---

# Decisions Module (commands)

> `decisions`, `why` and `agent-docs`.

## What it does

This module holds the handlers of three `codelore` commands about the reasons behind the code. `decisions` lists the repository's decision records (or creates a new one), `why` explains one file or symbol with its decisions, rationale and recent commits, and `agent-docs` refreshes the CodeLore briefing block in the agent instruction files of the repository.

## Source

- `crates/codelore/src/commands/decisions.rs` — module `codelore::commands::decisions`

## How it works

`decisions` has two modes. With `--new <title>` it calls `decisions::create`, prints the path of the new note under the vault folder and does not open the index. Without it, it lists each decision with its status, path and title, marks it `STALE` when the code it cites changed after it, and prints the reasons.

`why` asks `decisions::why` for a target (a file path or a symbol) and prints, in order: the file, the decision records that cite it, the rationale sections found in wiki notes (such as Why, Gotchas, Don't) with the note they came from, and the latest commits with hash, date, author and subject.

`agent_docs` calls `agentdocs::apply`, which writes the briefing into the agent files. It prints `updated <file>` for each file it changed, or `briefing already up to date`.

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

- [[Commands Module (codelore)]] — from `run`

## Tested by

No test reaches this code.

## Gotchas

- `decisions --new` skips the index, so it works even when the index is missing or old.
- The stale mark depends on the index, so a decision listing is only as fresh as the last reindex.
- `agent_docs` changes files in the repository, unlike the wiki notes; run it knowingly.
- No test reaches this module.

## See also

- [[_index]]
- [[codelore]]
