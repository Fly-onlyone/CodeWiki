---
tags: [core, codewiki-mcp, module]
---

# Bridge Module

> The bridge: its backend connection, the check that runs before every tool call, and the answers it gives to a refused one.

## Source

- `crates/codewiki-mcp/src/bridge.rs` — module `codewiki_mcp::bridge`

## How it works

1. `Bridge::list_repos` in [[codewiki-mcp]] and `get_visible` in [[Projects Module]] call `visible_repos`. `visible_repos` calls `hide_repos` in [[Guard Module]].
2. `Bridge::call` and `Bridge::call_global` in [[Bridge]], and 1 more, call `connected`. `connected` calls `Backend::connect` in [[Backend]].
3. `Bridge::get_answer` and `Bridge::get_architecture` in [[codewiki-mcp]], and 24 more, call `text`.
4. `Bridge::get_blast_radius` and `Bridge::get_context` in [[codewiki-mcp]], and 3 more, call `pretty`. `pretty` calls `text`.
5. `Bridge::call` in [[Bridge]] calls `open_off`.

5 more entry points: `unchecked`, `refused`, `answered`, `listed_folders`, `failed`.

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

## See also

- [[_index]]
- [[codewiki-mcp]]
