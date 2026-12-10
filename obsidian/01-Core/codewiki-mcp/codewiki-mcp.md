---
tags: [core, codewiki-mcp]
---

# codewiki-mcp

> MCP stdio bridge between coding agents and the CodeWiki backend.

## What it does

`codewiki-mcp` is the program a coding agent starts to use CodeWiki. It speaks the Model Context Protocol (MCP) over standard input and output, with the `rmcp` library. It holds no data of its own. Each of its 29 tools, such as `get_context`, `search_codebase` or `submit_note`, becomes an HTTP call to the CodeWiki backend through [[cw-client]]. The answer is turned into text an agent reads easily. Two tools manage the project list itself: `open_project` and `close_project`.

Standard output carries the protocol, so nothing else may be printed there. Logs go to the log file and to standard error.

## Source

- `crates/codewiki-mcp/Cargo.toml` — package manifest
- `crates/codewiki-mcp/src/main.rs` — crate root

## How it works

`main` starts [[cw-telemetry]], builds one `Bridge` and serves it on stdio until the agent closes the connection. If the host closes the pipe before its first message, `main` logs a warning and exits with failure.

The bridge connects to the backend on the first tool call, through `connected`. It keeps only a success, so a failed start is tried again on the next call. A backend that stops answering, for example because the app stopped it to install an update, is dropped and found again.

Before any tool runs, `call_tool` runs `screen` on a blocking task. `screen` reads the list of folders the user kept from coding agents, in the [[Agents Off Module]]. With an empty list the call passes. Otherwise it checks the session folders, then a `repo` given as a path, with no backend. Only a `repo` given as an id or name connects. A refused call gets a refusal text as a normal result.

Each tool is a method on `Bridge`. It runs on a blocking task through `call`, which reads the list again, finds the repository (by id, name or path, defaulting to the agent's working folder), checks that its folder is not kept, calls the backend, and returns JSON. Tools that span repositories use `call_global` and hide the listed projects through the [[Guard Module]].

Two owner switches, read at every call, govern the project list. With "Agents may open new projects" off, `call` registers nothing: a folder not in the list is refused, and a linked git worktree of a listed project gets a refusal that says so. `open_project` adds a folder or finds it. `close_project` removes an entry from the list only, and answers with a fixed text unless "Agents may close projects" is on.

## Items

Modules:

- [[Guard Module]] — which tool calls coding agents may make: folders closed to them in CodeWiki's settings get no tools, and cross-project tools do not show listed projects.

Defined at the crate root:

- `fn connected(slot: &Mutex<Option<Backend>>) -> Result<Backend, String>` — the backend in `slot`, connecting on first use. Only a success is kept: after a failed start the next tool call tries again, where a kept error disabled the bridge until the agent restarted it. A kept backend that no longer answers is dropped and a new one found: the app stops the backend when it installs an update, and the bridge outlives that. The lock is held while connecting, so two calls at once never start two backends.
- `const OPEN_OFF: &str` — the answer to a call that would add a project to CodeWiki's list while the owner has not let agents do that.
- `const REFUSED: &str` — marks an error that is a refusal, found once the backend has answered: `answered` gives the agent its text as a normal result.
- `fn refused(text: impl Into<String>) -> McpError` — A refusal that a tool's work returns as an error, to stop it there.
- `fn answered(response: Result<CallToolResponse, McpError>) -> Result<CallToolResponse, McpError>` — A tool call's response, with a refusal made the text an agent reads, as the refusals of `screen` are.
- `fn listed_folders() -> Result<Vec<PathBuf>, McpError>` — the folders on the list. A list that cannot be read refuses the call, as `screen` does: it never passes for an empty one.
- `visible_repos` — the `/v1/repos` listing without the repositories whose folders `entries` keep or that hold one of them, and their names.
- `get_visible` — fetch `uri` and drop the repositories `entries` keep from it with `hide`. With an empty list the answer is returned as it is.
- `fn failed(message: String) -> McpError` — A tool call that failed: logged, and returned to the agent as an error.
- `fn is_no_such_note(error: &McpError) -> bool` — whether a call failed because the wiki has no note of the name given.
- `fn no_such_note(note: &str) -> String` — what an agent is told of a note that is not in the wiki. It is no failure of the agent's: a sync removes a note when what it describes is gone from the repository, and a list of waiting notes may be older than that sync.
- `fn field<'a>(value: &'a Value, key: &str) -> &'a str` — the string under `key`, or an empty string.
- `struct ClaimIds` — the agent ids this bridge lists notes under. Every listing that claims gets an id of its own: the main agent, its background note writer and a note writer launched after `/clear` all run through one bridge, and with one id for all of them a second batch was handed the notes the first still held. A submission sends the id its note was listed under.
- `held_key` — the key of the note that `note` names in `repo`, read as the backend reads it: a vault path, or a note's name, which is its file name without `.md` in any case.
- `fn agent_id() -> &'static str` — names this bridge process to the backend, so it can keep notes for it. Made once. A listing that claims adds a count to it (`ClaimIds::next`); a note not claimed through this bridge is submitted under it alone.
- `fn impacted_file_text(file: &Value) -> String` — one test file of `get_impacted_tests`: where it is, what it runs and, when a suite note covers it, that note.
- `fn waiting_line(waiting: &Value) -> String` — how many notes wait for an agent, in words; empty when none does.
- `fn sync_text(report: &Value) -> String` — what a sync did, and what it left for an agent.
- `fn note_text(content: &Value) -> String` — the text of a note as the backend answered, with a last line that names what was left out and how to get it.
- `async fn main() -> std::process::ExitCode` — private function, returns `std::process::ExitCode`.

And 34 more items.

## Depends on

- [[Guard Module]] — uses `direct_path`, `find_by_path`, `find_repo`, `hide_in_contracts`
- [[Backend]] — uses `Backend`, `answers`, `connect`, `delete`
- [[Agents Off Module]] — uses `blocking`, `file`, `load`, `repo_refusal`
- [[cw-core]] — uses `CLAIM_MINUTES`, `MCP_CLIENT`, `VAULT_DIR`
- [[Agent Projects Module]] — uses `close_allowed`, `open_allowed`
- [[cw-client]] — uses `encode`
- [[cw-telemetry]] — uses `init`
- [[Paths Module]] — uses `data_dir`

## Tested by

58 tests inline in the crate's source files.

```sh
cargo test -p codewiki-mcp
```

## What the tests protect

The tests sit inside `crates/codewiki-mcp/src/main.rs` and the guard module. They run the bridge against stand-in backends and a temporary list of kept folders, so no real backend is needed.

They hold in place the promises about what an agent may do:

- A kept folder is refused whether the agent names it by id, by name, by path, through the name fallback, or by a folder that holds a kept one. A repository registered by the call itself is checked too. `screen` refuses before any backend starts, and a list that cannot be read refuses instead of passing as empty.
- Cross-project tools leave out kept repositories and the ones that hold them.
- A refusal from the work reaches the agent as a normal result, not as an error.
- `open_project` adds a folder and says what it found, and refuses a kept one. `close_project` removes a listed project by id, name or path, never registers a path to remove it, needs a repository, and removes nothing when a name is ambiguous. With the opening switch off no tool adds a folder, yet listed projects still work. Closing stays off until the user turns it on.
- The text an agent reads is right: contracts, a note of vanished code, a cut note, the sync report, the waiting queue with claimed and incomplete notes, a brief that names the agent's own sections, and the next step after each answer to a submit.
- Agent ids are made once, each claiming listing gets its own, and a saved or proposed note is forgotten while a fault keeps it.

What they leave unprotected: the real stdio protocol with an MCP host, most tools' wiring to their backend routes, the clamps on `limit`, the six-note cap of `get_architecture`, and the retry after a backend that stopped answering.

## Gotchas

- Never print to standard output. It would corrupt the protocol.
- A list of kept folders that cannot be read refuses the call. It never counts as an empty list. The same holds when the working folder cannot be read: the tools are off for that call.
- Refusals reach the agent as ordinary text, not as errors. `answered` converts the marked error back to text.
- `screen` and `call` both check, on purpose. `screen` may have had no backend to look a name up, so only the id that `call` resolves is trusted.
- A repository given by name or relative path is turned into an id or an absolute path before the backend sees it, so the backend never reads it against its own folder.
- Each claiming listing gets its own id. One id for all would hand a second batch the notes the first still holds.
- `search_codebase` and `get_refactoring_plan` clamp `limit` to 1 to 50, and `list_waiting_notes` caps the batch it asks for.
- `get_architecture` reads at most six flow notes.
- A host that only checks that the program starts and then closes the pipe is logged as a warning, so it makes no error report.
- The `cw-client` dependency carries a version next to its path, so it must follow the workspace version.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
