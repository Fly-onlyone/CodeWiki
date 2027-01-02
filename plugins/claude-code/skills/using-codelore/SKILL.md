---
name: using-codelore
description: This skill should be used when reading, changing or reviewing code in a repository that has a CodeLore wiki (an `obsidian/` folder with `_HOME.md`, or a session briefing that starts with "CodeLore:"), before exploring unfamiliar code, before editing a file or symbol, before and after a change, when judging risk, reasons, structure or code health, or when the user asks which CodeLore tool fits a task. Maps each task to the `codelore` MCP tool that answers it.
---

# Using CodeLore

CodeLore keeps a wiki of the repository in `obsidian/` and a structural index of the code. The `codelore` MCP tools answer from both. They are faster and more complete than reading files one by one, so call them before you explore by hand.

On Claude Code these tools are deferred: load the ones you need with one `ToolSearch` call, `select:` followed by their full names, which start with `mcp__plugin_codelore_codelore__` (for example `select:mcp__plugin_codelore_codelore__get_context,mcp__plugin_codelore_codelore__get_symbol`).

Every tool except `list_repos`, `get_workspace` and `close_project` takes an optional `repo` path. It defaults to the folder Claude Code runs in. `close_project` needs a `repo`.

## When to call which tool

| Moment | Call |
|---|---|
| Start of work in a repository you do not know | `get_overview`: the home note, what the software does by feature, the architecture map and whether the index is current. `get_architecture` gives the flow notes in full. |
| Looking for something | `search_codebase` for notes, symbols and files; `get_answer` for the notes that best answer a question in words; `read_note` for one note. It leaves out `How it works`, the walk-through of calls, which you read in the code; pass `full: true` when you want it too. |
| Before you edit a file or symbol | `get_context` on it: its notes, and the feature it belongs to. For a symbol, `get_symbol` gives its definition, members, dependencies and users. |
| The code looks deliberate and you want to change it | `get_why`: decision records that cite it, recorded rationale and recent commits. `list_decisions` lists the records. |
| Before you change a file others depend on | `get_risk` for one file, `get_blast_radius` for what a change in behaviour reaches, `get_dependency_path` for how two symbols connect. |
| After a change, before you finish | `get_change_risk` on the uncommitted changes, then `get_impacted_tests` for the tests to run. |
| Structure | `get_architecture`, `get_dependency_path`, `get_contracts` (the HTTP endpoints a repository provides and calls), `get_workspace`. |
| Code health questions | `get_hotspots`, `get_health`, `get_dead_code`, `get_coverage`, `get_security_findings`, `get_refactoring_plan`. |
| Asked what the software does, as a list of features | `get_feature_brief` gives what is needed to write or update the list, `submit_features` sends it. Use them through the `write-features` skill. |
| Several repositories | `list_repos`, `get_workspace`. `open_project` adds a folder to CodeLore's project list, `close_project` removes one; neither touches the folder. |

## Writing and refreshing the wiki

- **No wiki yet.** `get_overview` says so, and the session briefing says "no wiki has been generated". Call `sync_wiki`. It indexes the repository and writes the wiki into `obsidian/`.
- **Wiki behind the code.** The briefing says "The wiki is stale", or `get_overview` reports it. Call `sync_wiki` after substantial code changes, and before you rely on notes about code that just changed.
- `sync_wiki` never overwrites a note a person edited. It turns the change it wanted to make into a proposal that waits for review in the CodeLore app, or through `codelore proposals`, `codelore approve <id>` and `codelore reject <id>`. Do not approve proposals yourself unless the user asks; the exception is auto review, when the session briefing has the `codelore:proposal-reviewer` agent do it.
- To write the explanations of the notes that wait, use the `write-notes` skill (`/codelore:write-notes`).
- To write or update the list of what the software does, by feature, use the `write-features` skill (`/codelore:write-features`). `get_overview` says which features there are and how many notes are in none.

## Rules

- If a CodeLore tool answers that CodeLore is turned off for this project, stop using CodeLore's tools and the `codelore` command for the rest of this session. One exception: `open_project` with another folder in `repo` adds that folder to CodeLore's project list, when the user asks for it.
- If a CodeLore tool answers that CodeLore is turned off for that repository, do not call CodeLore tools for that repository again, and do not run the `codelore` command on it.
- Never edit `obsidian/.codelore/`. It holds CodeLore's manifest and proposals.
- To change a note by hand, read a neighbouring note first and keep its sections and style. A note you edit counts as edited by a person from then on: CodeLore proposes changes to it instead of rewriting it.
- To record a decision, run `codelore decisions --new "<title>"` and fill in the note it creates.
- A tool error that says the backend is not reachable usually means `codelore-mcp` could not start one. Tell the user, and do not work around it by editing the wiki's files.
