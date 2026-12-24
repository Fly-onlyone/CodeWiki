---
tags: [core, codelore-mcp]
---

# Bridge

> `Bridge` struct defined in `codelore_mcp::bridge` with 3 methods.

## What it does

`Bridge` is the state of one MCP bridge process: the lazily made backend connection and the ids of notes this bridge handed out. Every tool call goes through it. It runs the blocking backend work off the async thread and enforces the owner's rules first: folders kept from coding agents, and the switch for opening new projects. Helpers it uses are in [[Bridge Module]].

## Source

- `crates/codelore-mcp/src/bridge.rs` — definition of `Bridge`

## How it works

`screen` runs before a tool is chosen. It reads the kept-folder list on every call. With an empty list it passes at once. Otherwise it checks the folders of the session (the working directory and the project directory the host names) and a `repo` argument given as a path, with no backend. Only an id or a name argument needs one `GET /v1/repos`. It returns the refusal text, or nothing.

`call` is for work on one repository. In a blocking task it reads the kept-folder list, connects, and turns the `repo` argument into an absolute path or an id. A path becomes an id with `repo_id`, unless the owner switched off opening projects. In that case a folder not in the list is refused. With kept folders present, it checks the folder of the id it ended up with and refuses if kept. Then it runs the work with the backend and the id.

`call_global` is the same for requests that concern no single repository. The work gets the list of kept folders, to leave out what they cover.

## Items

Declared as `pub(crate) struct Bridge`.

Members:

- `call` — run blocking backend work for one tool call. Failures are returned to the agent as tool errors it can read and act on. With folders on the list, the repository the call reaches is checked once its id is known, and the call is refused when its folder is kept from coding agents or holds a kept folder. `screen` decided on a lookup of its own, or on none when the backend was not up yet, and `repo_id` falls back to a repository's name when it cannot add a path; so only the id the work is given is trusted. One listing serves the lookup of an id or name and that check.
- `call_global` — `Bridge::call` for a request that concerns no single repository. `work` gets the folders on the list, to leave out what they keep.
- `pub(crate) fn screen( &self, arguments: Option<&serde_json::Map<String, Value>>, ) -> Option<String>` — the refusal text when this call may not go ahead. The list is read on every call. The session folders and a path `repo` argument are checked without a backend; only an id or name `repo` argument connects, for one `GET /v1/repos`. When that fails the session folders alone decide here, and `Bridge::call` checks the repository the call reaches. A session folder that is kept, or holds a kept folder, refuses with the entry's path; a `repo` argument that is or reaches such a folder refuses with no path, for that repository alone.

## Depends on

- [[Guard Module]] — uses `direct_path`, `listed_project`, `lookup_name`, `path_of`
- [[Bridge Module]] — uses `connected`, `failed`, `listed_folders`, `open_off`
- [[Agents Off Module]] — uses `blocking`, `file`, `load`, `repo_refusal`
- [[Backend]] — uses `Backend`, `repo_id`
- [[Agent Projects Module]] — uses `open_allowed`
- [[Paths Module]] — uses `data_dir`
- [[Format Module]] — uses `field`
- [[ClaimIds]] — uses `ClaimIds`

## Used by

- [[codelore-mcp]] — from `call_tool`, `close_project`, `decide_proposal`, `get_answer`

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

## What the tests protect

The tests call `screen` and real tools against stand-in backends.

- A session in a kept folder, or in one that holds a kept folder, is refused before any backend starts. A relative `CLAUDE_PROJECT_DIR` is resolved first.
- A path argument is refused without a backend. An id or name needs one listing.
- What `screen` could not look up, `call` still refuses: a backend that was starting, the fallback to a repository's name, and a repository registered by the call itself. The work does not run.
- A broken list refuses.
- With opening off, no tool adds a folder. A listed project still works by path, id or name, also from a folder inside it and on a remote backend. Another checkout inside it is refused. The setting is read at each call.
- `call_global` tools leave out kept projects.

Unchecked: a working directory that cannot be read, a failing project listing during `call`, and a repository whose path cannot be fetched when folders are kept.

## Gotchas

- `screen` may decide on a lookup that failed or on none, so `call` checks the final id again. Only the id the work receives is trusted.
- The owner's open switch is read at every call, so a change in the app reaches a bridge that keeps running.
- When the open switch is off, or kept folders exist, one listing of the projects serves both the name lookup and the check.
- `screen` falls back to the last path part of a missing path, because the backend falls back to a repository's name when it cannot add a path.
- A refusal inside `call` comes back as a refused error, which [[Bridge Module]] shows to the agent as normal text.

## See also

- [[_index]]
- [[Bridge Module]]
