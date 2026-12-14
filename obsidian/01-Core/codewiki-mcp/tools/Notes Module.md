---
tags: [core, codewiki-mcp, module]
---

# Notes Module

> The tools that read the wiki and keep it, and the ones an agent explains notes with.

## What it does

This module holds the MCP tools for the wiki: `read_note`, `sync_wiki`, and the three tools an agent writes notes with, `list_waiting_notes`, `get_note_brief` and `submit_note`. It also decides what an agent is told when a note it asks for is gone.

## Source

- `crates/codewiki-mcp/src/tools/notes.rs` — module `codewiki_mcp::tools::notes`

## How it works

Each tool calls the backend through `Bridge::call` and turns the JSON answer into text with [[Format Module]].

`read_note` asks for the agent's cut of a note unless `full` is set. `sync_wiki` posts an update. `list_waiting_notes` builds a query from folder, files and limit. With `claim` set, it takes a fresh id from [[ClaimIds]], sends it as the agent, and records which notes came back under it. `get_note_brief` fetches the brief of one note. `submit_note` sends sections, pictures, read files and model, under the id the note was listed under, then lets [[ClaimIds]] forget a note that was saved or proposed.

`is_no_such_note` spots the backend's not found error for a note. In `get_note_brief` and `submit_note`, `no_such_note` turns it into a plain answer: skip it and go on. It is not an error, since a sync removes a note when its code is gone.

## Items

- `pub(crate) fn is_no_such_note(error: &McpError) -> bool` — whether a call failed because the wiki has no note of the name given.
- `pub(crate) fn no_such_note(note: &str) -> String` — what an agent is told of a note that is not in the wiki. It is no failure of the agent's: a sync removes a note when what it describes is gone from the repository, and a list of waiting notes may be older than that sync.

## Used by

- [[codewiki-mcp]] — from `get_note_brief`, `submit_note`

## Tested by

No test reaches this code.

## Gotchas

- The not-found check matches on the text of the error message, so a change in the backend's wording would turn the answer back into an error.
- A note missing from the wiki is told to the agent as a normal result, so it is easy to skip but never fails the run.
- `read_note` leaves out a rule-made walk-through by default; only `full: true` shows it.

## See also

- [[_index]]
- [[codewiki-mcp]]
