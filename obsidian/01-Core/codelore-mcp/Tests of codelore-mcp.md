---
tags: [core, codelore-mcp, test-suite]
---

# Tests of codelore-mcp

> Tests of the `codelore-mcp` crate in `crates/codelore-mcp/tests`: 2 files, 2 tests.

## What it protects

The bridge never outlives its host. When the agent's host closes the connection, or goes away, `codelore-mcp` must end with a success status. This matters most when the `codewiki-mcp` shim started the bridge and was then killed: the shim hands its own standard input, the host's pipe, to `codelore-mcp`, so the end of that input is the only signal the bridge gets.

The suite is one end-to-end test through a real process. It starts the built binary, sends an MCP `initialize` request, checks that the answer carries the request id, sends the `initialized` notification, closes the input and waits up to 30 seconds for the process to exit with success.

## Source

- `crates/codelore-mcp/tests/kept_folder.rs` — test file
- `crates/codelore-mcp/tests/stdin_eof.rs` — test file

## How it works

The test creates two temporary folders. One is the data folder: `CODELORE_DATA_DIR` and `CODELORE_LOG_DIR` point into it, so the run reads and writes nothing of the developer's. The other is passed to `cl_core::env::remove_own_in`, which clears the project's own environment variables for the child, so no folder of this machine is moved or read.

The child's standard input and output are pipes and its standard error is discarded. The test writes JSON lines to the input and reads one line back. After it drops the input handle, it polls `try_wait` every 50 milliseconds. If the process is still alive after 30 seconds, the test kills it and fails.

Run it alone with `cargo test -p codelore-mcp --test stdin_eof`.

## Tests

- `crates/codelore-mcp/tests/kept_folder.rs` — 1 test: `open_project_alone_gets_past_the_check_in_a_kept_folder`. Run: `cargo test -p codelore-mcp --test kept_folder`.
- `crates/codelore-mcp/tests/stdin_eof.rs` — 1 test: `the_bridge_ends_when_its_input_ends`. Run: `cargo test -p codelore-mcp --test stdin_eof`.

## Protects

- [[Agents Off Module]]
- [[Env Module]]

## Gotchas

- The test needs the binary built by Cargo (`CARGO_BIN_EXE_codelore-mcp`), so run it through `cargo test`, not by hand.
- A hang is reported only after 30 seconds, so a regression looks like a slow test first.
- It checks only the id of the first answer, not the answer's content: the tools themselves are covered by the tests inside the crate.

## See also

- [[_index]]
- [[codelore-mcp]]
- [[Testing]]
