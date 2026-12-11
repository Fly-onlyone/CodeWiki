---
tags: [core, codewiki-mcp, module]
---

# Notes Module

> The tools that read the wiki and keep it, and the ones an agent explains notes with.

## Source

- `crates/codewiki-mcp/src/tools/notes.rs` — module `codewiki_mcp::tools::notes`

## How it works

1. `Bridge::get_note_brief` and `Bridge::submit_note` in [[codewiki-mcp]] call `is_no_such_note`.
2. `Bridge::get_note_brief` and `Bridge::submit_note` in [[codewiki-mcp]] call `no_such_note`.

## Items

- `pub(crate) fn is_no_such_note(error: &McpError) -> bool` — whether a call failed because the wiki has no note of the name given.
- `pub(crate) fn no_such_note(note: &str) -> String` — what an agent is told of a note that is not in the wiki. It is no failure of the agent's: a sync removes a note when what it describes is gone from the repository, and a list of waiting notes may be older than that sync.

## Used by

- [[codewiki-mcp]] — from `get_note_brief`, `submit_note`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki-mcp]]
