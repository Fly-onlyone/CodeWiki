---
tags: [core, legacy-names, test-suite]
---

# Tests of legacy-names

> Tests of the `legacy-names` crate in `crates/legacy-names/tests`: 1 file, 5 tests.

## What it protects

These tests run the small programs that carry CodeWiki's old names (`codewiki`, `codewiki-mcp`, `codewiki-app`) and check what an old installed update or plugin sees. They hold:

- `codewiki --version` prints one line, `codewiki <version>` with the workspace's version, and starts nothing. CodeWiki 0.10's updater reads the second word and requires it to equal the release tag; the test also asks the real updater's parser.
- A missing target program gives one line on standard error and status 1, nothing on standard output (the app has no console, so its message is not checked).
- Arguments and exit status pass through. The program also sees the mark `CODELORE_LEGACY=1`.
- The target works in the folder the shim was started in.
- The MCP shim passes standard input and output through untouched, so the protocol is not changed.

They are end-to-end tests of real binaries.

## Source

- `crates/legacy-names/tests/shims.rs` — test file

## How it works

The whole file runs on Windows only. Each test calls `folder`, which copies the shim binary into a new temporary folder under its old name. When the test needs a target, it copies Windows' `cmd.exe` beside it under the CodeLore name (`codelore.exe`, `codelore-mcp.exe`). `cmd.exe` then stands in for the real program: `/d /c exit 7` gives status 7, `cd` prints the folder and `sort` echoes sorted input.

`run` removes `CODELORE_LEGACY` from the test's own environment first, so only what the shim sets counts. Run one test with `cargo test -p legacy-names --test shims <name>`.

## Tests

- `crates/legacy-names/tests/shims.rs` — 5 tests: `the_version_is_the_line_the_old_updater_reads_and_nothing_runs`, `a_missing_program_is_one_line_on_stderr_and_status_1`, `the_arguments_go_through_and_the_exit_status_comes_back`, `the_program_works_in_the_folder_the_shim_was_started_in`, `the_mcp_bridge_passes_stdio_through_untouched`. Run: `cargo test -p legacy-names --test shims`.

## Protects

- [[Apps Entry Module]]
- [[Download Module]]
- [[Release]]
- [[Release Module]]
- [[Stage Module]]
- [[Swap Module]]

## Gotchas

- Nothing runs off Windows: the file starts with a platform switch.
- It depends on `cmd.exe` and its built-in `sort` and `cd`.
- The app shim is checked only for the missing-program status; no test starts a real app beside it.
- The version test breaks when the workspace version and the shim's version line disagree, which is the point.

## See also

- [[_index]]
- [[legacy-names]]
- [[Testing]]
