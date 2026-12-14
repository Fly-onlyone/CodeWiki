---
tags: [core, codewiki-mcp, module]
---

# Bridge Module

> The bridge: its backend connection, the check that runs before every tool call, and the answers it gives to a refused one.

## What it does

The MCP bridge is the process an AI agent talks to. This module holds the pieces it shares: a lazy connection to the CodeWiki backend, the helpers that wrap results as tool answers, and the texts and errors used when the owner's settings forbid a call. The owner can keep folders from coding agents, and can switch off opening or closing projects. [[Bridge]] uses these pieces to enforce that.

## Source

- `crates/codewiki-mcp/src/bridge.rs` — module `codewiki_mcp::bridge`

## How it works

`connected` returns the backend kept in a shared slot. If the slot is empty, or the kept backend no longer answers, it connects anew and stores the result. The lock is held while connecting, so two parallel calls start only one backend. A failed start is not stored, so the next call retries.

`text` and `pretty` turn a string or JSON into a successful tool result.

Errors come in two kinds. `failed` logs and returns an internal error. `refused` returns an error that carries a marker in its data. `answered` turns a marked error into a normal result whose text is the refusal message, so the agent reads it as an answer and not as a crash. `OPEN_OFF`, `CLOSE_OFF`, `open_off` and `unchecked` hold the refusal texts.

`listed_folders` reads the list of kept folders. `visible_repos` fetches the repository list from the backend and drops the repositories that the kept folders cover, through `hide_repos` in [[Guard Module]].

## Items

- [[Bridge]] — struct
- `pub(crate) fn connected(slot: &Mutex<Option<Backend>>) -> Result<Backend, String>` — the backend in `slot`, connecting on first use. Only a success is kept: after a failed start the next tool call tries again, where a kept error disabled the bridge until the agent restarted it. A kept backend that no longer answers is dropped and a new one found: the app stops the backend when it installs an update, and the bridge outlives that. The lock is held while connecting, so two calls at once never start two backends.
- `pub(crate) fn text(body: impl Into<String>) -> Result<CallToolResult, McpError>` — internal function, returns `Result<CallToolResult, McpError>`; called by `Bridge::close_project`, `Bridge::decide_proposal`, `Bridge::get_answer`, `Bridge::get_architecture` and 27 more.
- `pub(crate) fn pretty(value: &Value) -> Result<CallToolResult, McpError>` — internal function, returns `Result<CallToolResult, McpError>`; called by `Bridge::get_blast_radius`, `Bridge::get_context`, `Bridge::get_symbol`, `Bridge::list_repos` and 1 more.
- `pub(crate) const OPEN_OFF: &str` — the answer to a call that would add a project to CodeWiki's list while the owner has not let agents do that.
- `pub(crate) const CLOSE_OFF: &str` — the answer to `close_project` while the owner has not let agents remove projects.
- `pub(crate) fn open_off(parent: Option<&str>) -> String` — `OPEN_OFF`, with one more clause when the folder is a linked git worktree of the listed project `parent`: a worktree is a project of its own.
- `pub(crate) fn unchecked(error: &str) -> String` — why a call that must check the repository it reaches cannot go ahead.
- `pub(crate) const REFUSED: &str` — marks an error that is a refusal, found once the backend has answered: `answered` gives the agent its text as a normal result.
- `pub(crate) fn refused(text: impl Into<String>) -> McpError` — A refusal that a tool's work returns as an error, to stop it there.
- `answered` — A tool call's response, with a refusal made the text an agent reads, as the refusals of `screen` are.
- `pub(crate) fn listed_folders() -> Result<Vec<PathBuf>, McpError>` — the folders on the list. A list that cannot be read refuses the call, as `screen` does: it never passes for an empty one.
- `visible_repos` — the `/v1/repos` listing without the repositories whose folders `entries` keep or that hold one of them, and their names.
- `pub(crate) fn failed(message: String) -> McpError` — A tool call that failed: logged, and returned to the agent as an error.

## Depends on

- [[Backend]] — uses `Backend`, `answers`, `connect`, `with_client`
- [[Agents Off Module]] — uses `file`, `load`, `unreadable`
- [[cw-core]] — uses `MCP_CLIENT`
- [[Guard Module]] — uses `hide_repos`
- [[Paths Module]] — uses `data_dir`

## Used by

- [[codewiki-mcp]] — from `a_refusal_from_the_work_reaches_the_agent_as_a_normal_result`, `a_sync_says_what_became_of_notes_of_code_that_is_gone`, `call_tool`, `close_project`
- [[Bridge]] — from `call`, `call_global`, `screen`
- [[Projects Module]] — from `close_listed`, `get_visible`
- [[Review Module (tools)]] — from `one_line`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- An unreadable kept-folder list is a refusal, never an empty list. Otherwise a broken file would let agents into folders the owner closed.
- `open_off` adds a note when the folder is a linked git worktree, since a worktree is a project of its own and a listed parent does not cover it.
- `answered` only converts errors that carry the refusal marker. Every other error stays an error.
- The backend is dropped and replaced when it stops answering, because the app stops the backend when it installs an update while the bridge keeps running.

## See also

- [[_index]]
- [[codewiki-mcp]]
