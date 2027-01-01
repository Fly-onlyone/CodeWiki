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
- `const OPEN_PROJECT: &str` — the one tool that answers in a session folder kept from coding agents, and only for another folder: it puts that one on CodeLore's project list and reads nothing of the kept one.
- `fn session(list: &cl_core::Result<Vec<PathBuf>>, data: &Path) -> Option<(PathBuf, guard::Verdict)>` — the working directory, and whether the folders of this session are kept from coding agents by `list`, which was read from `data`. `None` when the working directory cannot be read.
- `pub(crate) fn session_is_kept() -> bool` — whether CodeLore's tools are off in this session's own folders.
- `pub(crate) fn listed_folders() -> Result<Vec<PathBuf>, McpError>` — the folders on the list. A list that cannot be read refuses the call, as `screen` does: it never passes for an empty one.
- `visible_repos` — the `/v1/repos` listing without the repositories whose folders `entries` keep or that hold one of them, and their names.
- `pub(crate) fn failed(message: String) -> McpError` — A tool call that failed: logged, and returned to the agent as an error.

## Depends on

- [[Backend]] — uses `Backend`, `connect`, `is_remote`, `with_client`
- [[Agents Off Module]] — uses `file`, `load`, `unreadable`
- [[Guard Module]] — uses `hide_repos`, `session_folders`, `verdict`
- [[cl-core]] — uses `MCP_CLIENT`
- [[Error Module]] — uses `Result`
- [[Paths Module]] — uses `data_dir`
- [[Verdict]] — uses `Verdict`

## Used by

- [[codelore-mcp]] — from `call_tool`, `close_project`, `decide_proposal`, `get_answer`
- [[Bridge]] — from `call`, `call_global`, `screen`
- [[Projects Module]] — from `close_listed`, `get_visible`
- [[Review Module (tools)]] — from `one_line`

## Tested by

- `crates/codelore-mcp/src/tests/backend.rs`
- `crates/codelore-mcp/src/tests/kept.rs`
- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/review.rs`
- `crates/codelore-mcp/src/tests/screen.rs`
- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp tests::backend::
cargo test -p codelore-mcp tests::kept::
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::review::
cargo test -p codelore-mcp tests::screen::
cargo test -p codelore-mcp tests::texts::
```

## What the tests protect

The tests run against stand-in backends and temporary folders.

For `connected_with` they hold two promises: a backend that is busy (running but silent) is kept, and one that is gone is replaced by what `connect` finds.

For the refusals they hold that a refusal made by a tool's work reaches the agent as a normal result, while any other error stays an error. With opening off, the agent gets `OPEN_OFF`, with the extra clause only for a linked worktree of a listed project. With closing off, it gets `CLOSE_OFF`. A broken kept-folder list refuses the cross-project tools before they ask the backend anything. Kept repositories, and those that hold a kept folder, are left out of the project list, the workspace and the contracts.

The tests do not cover a failed start followed by a retry, two calls that connect at once, or whether a gone backend is asked to stop and a remote one is not.

## Gotchas

- An unreadable kept-folder list is a refusal, never an empty list. Otherwise a broken file would let agents into folders the owner closed.
- `open_off` adds a note when the folder is a linked git worktree, since a worktree is a project of its own and a listed parent does not cover it.
- `answered` only converts errors that carry the refusal marker. Every other error stays an error.
- A busy backend is kept and waited for, not replaced: `connect` would only find the same process again.
- The backend is dropped and replaced when it is gone, because the app stops the backend when it installs an update while the bridge keeps running.

## See also

- [[_index]]
- [[codelore-mcp]]
