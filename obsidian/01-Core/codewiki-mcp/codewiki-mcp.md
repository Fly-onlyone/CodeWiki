---
tags: [core, codewiki-mcp]
---

# codewiki-mcp

> MCP stdio bridge between coding agents and the CodeWiki backend.

## What it does

`codewiki-mcp` is the program a coding agent starts to use CodeWiki. It speaks the Model Context Protocol (MCP) over standard input and output, with the `rmcp` library. It holds no data of its own. Each of its tools, such as `get_context`, `search_codebase` or `submit_note`, becomes an HTTP call to the CodeWiki backend through [[cw-client]]. The answer is turned into text an agent reads easily. Two tools manage the project list itself: `open_project` and `close_project`.

Standard output carries the protocol, so nothing else may be printed there. Logs go to the log file `mcp.log` and to standard error.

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

- [[Bridge Module]] — the bridge: its backend connection, the check that runs before every tool call, and the answers it gives to a refused one.
- [[Claims Module (codewiki-mcp)]] — the ids this bridge lists notes under, and the notes each id holds.
- [[Format Module]] — what the tools answer, in words: the text made of a backend's JSON answer.
- [[Guard Module]] — which tool calls coding agents may make: folders closed to them in CodeWiki's settings get no tools, and cross-project tools do not show listed projects.
- [[Params Module]] — the arguments of the tools.
- [[Tools Module]] — the tools of the bridge, in groups.

Defined at the crate root:

- `async fn main() -> std::process::ExitCode` — private function, returns `std::process::ExitCode`.

## Depends on

- [[Params Module]] — uses `AnswerParams`, `BriefParams`, `CloseParam`, `ContextParams`
- [[Format Module]] — uses `brief_text`, `close_text`, `field`, `impacted_file_text`
- [[Bridge Module]] — uses `CLOSE_OFF`, `OPEN_OFF`, `answered`, `failed`
- [[Review Module (tools)]] — uses `MAX_MODEL_LEN`, `RETIRE_HELD`, `REVIEW_OFF`, `one_line`
- [[Agents Off Module]] — uses `add`, `file`, `refusal`, `repo_refusal`
- [[Agent Projects Module]] — uses `close_allowed`, `open_allowed`, `save_close`, `save_open`
- [[Bridge]] — uses `Bridge`, `call`, `call_global`, `screen`
- [[Guard Module]] — uses `hide_in_contracts`, `hide_in_workspace`, `repo_arg`

## Tested by

67 tests inline in the crate's source files.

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
- In `crates/codewiki-mcp/Cargo.toml` only the `cw-client` dependency carries a version next to its path, so it must follow the workspace version (0.10.1 now). The bridge links no engine crate.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
