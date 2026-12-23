---
tags: [core, codelore-mcp, module]
---

# Bridge Module

> The bridge: its backend connection, the check that runs before every tool call, and the answers it gives to a refused one.

## What it does

The MCP bridge is the process an AI agent talks to. This module holds the pieces it shares: a lazy connection to the CodeLore backend, the helpers that wrap results as tool answers, and the texts and errors used when the owner's settings forbid a call. The owner can keep folders from coding agents, and can switch off opening or closing projects. [[Bridge]] uses these pieces to enforce that.

## Source

- `crates/codelore-mcp/src/bridge.rs` — module `codelore_mcp::bridge`

## How it works

`connected` returns the backend kept in a shared slot. It asks the kept backend whether it answers. If it answers, or is only busy (the call then waits for it), the same backend is used. If it is gone, it is dropped, retired on a background thread when it is not a remote one, and `connect` finds or starts a new one. The lock is held while connecting, so two parallel calls start only one backend. A failed start is not stored, so the next call retries.

`text` and `pretty` turn a string or JSON into a successful tool result.

Errors come in two kinds. `failed` logs and returns an internal error. `refused` returns an error that carries the marker `REFUSED` in its data. `answered` turns a marked error into a normal result whose text is the refusal message, so the agent reads it as an answer and not as a crash. `OPEN_OFF`, `CLOSE_OFF`, `open_off` and `unchecked` hold the refusal texts.

`listed_folders` reads the list of kept folders. `visible_repos` fetches the repository list from the backend and drops the repositories that the kept folders cover, through `hide_repos` in [[Guard Module]].

## Items

- [[Bridge]] — struct
- `pub(crate) fn connected(slot: &Mutex<Option<Backend>>) -> Result<Backend, String>` — the backend in `slot`, connecting on first use. Only a success is kept: after a failed start the next tool call tries again, where a kept error disabled the bridge until the agent restarted it. A kept backend that is busy (its process runs and its port is open, as on a starved machine) is kept, and the call waits for it: `connect` would only find it again, and never starts one beside it. One that is gone is dropped, asked to stop in case its process still runs, and a new one found: the app stops the backend when it installs an update, and the bridge outlives that. The lock is held while connecting, so two calls at once never start two backends.
- `connected_with` — `connected`, connecting with `connect`.
- `pub(crate) fn text(body: impl Into<String>) -> Result<CallToolResult, McpError>` — internal function, returns `Result<CallToolResult, McpError>`; called by `Bridge::close_project`, `Bridge::decide_proposal`, `Bridge::get_answer`, `Bridge::get_architecture` and 27 more.
- `pub(crate) fn pretty(value: &Value) -> Result<CallToolResult, McpError>` — internal function, returns `Result<CallToolResult, McpError>`; called by `Bridge::get_blast_radius`, `Bridge::get_context`, `Bridge::get_symbol`, `Bridge::list_repos` and 1 more.
- `pub(crate) const OPEN_OFF: &str` — the answer to a call that would add a project to CodeLore's list while the owner has not let agents do that.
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

- [[Backend]] — uses `Backend`, `connect`, `is_remote`, `with_client`
- [[Agents Off Module]] — uses `file`, `load`, `unreadable`
- [[cl-core]] — uses `MCP_CLIENT`
- [[Paths Module]] — uses `data_dir`
- [[Guard Module]] — uses `hide_repos`

## Used by

- [[codelore-mcp]] — from `a_busy_backend_is_kept`, `a_gone_backend_is_replaced_by_the_one_connect_finds`, `a_refusal_from_the_work_reaches_the_agent_as_a_normal_result`, `a_sync_says_what_became_of_notes_of_code_that_is_gone`
- [[Bridge]] — from `call`, `call_global`, `screen`
- [[Projects Module]] — from `close_listed`, `get_visible`
- [[Review Module (tools)]] — from `one_line`

## Tested by

- `crates/codelore-mcp/src/tests/backend.rs`
- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/screen.rs`
- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp tests::backend::
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::screen::
cargo test -p codelore-mcp tests::texts::
```

## Gotchas

- An unreadable kept-folder list is a refusal, never an empty list. Otherwise a broken file would let agents into folders the owner closed.
- `open_off` adds a note when the folder is a linked git worktree, since a worktree is a project of its own and a listed parent does not cover it.
- `answered` only converts errors that carry the refusal marker. Every other error stays an error.
- A busy backend is kept and waited for, not replaced: `connect` would only find the same process again.
- The backend is dropped and replaced when it is gone, because the app stops the backend when it installs an update while the bridge keeps running.

## See also

- [[_index]]
- [[codelore-mcp]]
