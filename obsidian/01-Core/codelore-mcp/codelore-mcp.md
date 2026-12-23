---
tags: [core, codelore-mcp]
---

# codelore-mcp

> MCP stdio bridge between coding agents and the CodeLore backend.

## What it does

`codelore-mcp` is the program a coding agent starts to talk to CodeLore. It speaks the Model Context Protocol (MCP) over standard input and output and forwards each tool call to the CodeLore backend. It holds no wiki logic of its own: the modules under it describe the tools, check which calls an agent may make, and turn the backend's JSON into words.

Standard output carries the protocol, so nothing else may be printed there; diagnostics go to the log file `mcp.log` and to standard error.

## Source

- `crates/codelore-mcp/Cargo.toml` — package manifest
- `crates/codelore-mcp/src/main.rs` — crate root

## How it works

`main` runs in four steps:

1. `move_legacy_folders` renames data folders that a CodeWiki user still has under the old names, before anything opens a file in them.
2. `init` from [[cl-telemetry]] starts logging for the "mcp" program.
3. `Bridge::default().serve(stdio())` starts the MCP server on standard input and output.
4. `service.waiting()` blocks until the host ends the connection.

On exit the program answers `ExitCode::SUCCESS` when the agent closed the connection, and `FAILURE` when the start or the session failed. A host that closes before its first message, because it only checked that the program starts, is logged as a warning, not an error, so no report is made for something a developer cannot act on.

## Items

Modules:

- [[Bridge Module]] — the bridge: its backend connection, the check that runs before every tool call, and the answers it gives to a refused one.
- [[Build Module (codelore-mcp)]] — embeds the icon and the version information in the Windows program.
- [[Claims Module (codelore-mcp)]] — the ids this bridge lists notes under, and the notes each id holds.
- [[Format Module]] — what the tools answer, in words: the text made of a backend's JSON answer.
- [[Guard Module]] — which tool calls coding agents may make: folders closed to them in CodeLore's settings get no tools, and cross-project tools do not show listed projects.
- [[Params Module]] — the arguments of the tools.
- [[Server Module]] — what the server tells an agent that connects, and how it answers a call to a tool.
- [[Tools Module]] — the tools of the bridge, in groups.

Defined at the crate root:

- `async fn main() -> std::process::ExitCode` — private function, returns `std::process::ExitCode`.

## Depends on

- [[Params Module]] — uses `AnswerParams`, `BriefParams`, `CloseParam`, `ContextParams`
- [[Format Module]] — uses `brief_text`, `close_text`, `field`, `impacted_file_text`
- [[Bridge Module]] — uses `CLOSE_OFF`, `OPEN_OFF`, `answered`, `connected_with`
- [[Review Module (tools)]] — uses `MAX_MODEL_LEN`, `RETIRE_HELD`, `REVIEW_OFF`, `one_line`
- [[Agents Off Module]] — uses `add`, `file`, `refusal`, `repo_refusal`
- [[Agent Projects Module]] — uses `close_allowed`, `open_allowed`, `save_close`, `save_open`
- [[Bridge]] — uses `Bridge`, `call`, `call_global`, `screen`
- [[Guard Module]] — uses `hide_in_contracts`, `hide_in_workspace`, `repo_arg`

## Tested by

17 tests inline in the crate's source files, and 53 in test files beside them.

- [[Tests of codelore-mcp]]

```sh
cargo test -p codelore-mcp
```

## What the tests protect

The test in `crates/codelore-mcp/tests/stdin_eof.rs` runs the real binary and holds one promise: when its input ends, the bridge exits with success and does not keep running. The tests inside the crate's source files cover the modules, such as the guard and the formatting of answers. Nothing tests the failure exits of `main`, or the choice between a warning and an error for a client that leaves early.

## Gotchas

- Never print to standard output: it carries the protocol and one stray line breaks the session.
- The bridge ends only when its input ends. A parent that keeps the pipe open keeps the bridge alive.
- An early client exit gives a failure exit code even though it is only logged as a warning.
- The build script embeds the app's icon through `embed-resource`, a build dependency the app already uses. The icon file lives in `crates/codelore-app/resources`, so this crate does not build without that folder.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
