---
tags: [operations]
---

# Testing

> How the tests of the repository run, and the code they leave out.

## Source

- `scripts/vm/test-release.ps1` — test script

## How it works

```sh
cargo test --workspace
```

```text
Files with tests: 218
Tests: 1762
Source files no test reaches: 18
crates/codewiki-app/src/app/init.rs
crates/codewiki-mcp/src/server.rs
crates/codewiki-mcp/src/tools/notes.rs
crates/codewiki-mcp/src/tools/quality.rs
crates/codewiki/src/agents.rs
crates/codewiki/src/commands.rs
crates/codewiki/src/commands/analysis.rs
crates/codewiki/src/commands/check.rs
crates/codewiki/src/commands/decisions.rs
crates/codewiki/src/commands/index.rs
crates/codewiki/src/commands/proposals.rs
crates/codewiki/src/commands/testing.rs
crates/codewiki/src/commands/workspace.rs
crates/codewiki/src/hook.rs
crates/codewiki/src/hook/tool_use.rs
crates/codewiki/src/main.rs
crates/cw-parse/src/c/references.rs
crates/cw-parse/src/resolve/edges.rs
```

The repository has these kinds of tests:

- Tests inside the code: Rust unit tests next to the functions they check. They run on every commit with the workspace command above.
- Tests in a crate's own `tests` folder: they use the crate's public surface, often through a real process, a real socket or a temporary git repository. They run with the same command, and each has a suite note listed below.
- A script for a release in a clean Windows guest, `scripts/vm/test-release.ps1`. It restores a checkpoint of a virtual machine, installs the packaged release, uses the app as a user would, uninstalls it, and keeps screenshots, a recording and a results file under `report`. It decides only what a program can decide, such as exit codes, files and processes; whether a page was drawn right is for a person reading the screenshots. Options choose a graphics card share, a hardened guest, an older package for the update case, a published tag to download and compare, the Claude Code plugin cases, or a list of cases to run or skip.
- Manual checks of the running app, done before a release.

The commands, the counts and the list of unreached files above are facts written by rule from the code.

## Depends on

- [[Tests of codewiki]] — 36 tests
- [[Tests of codewiki (hook.rs)]] — 63 tests
- [[Tests of cw-client]] — 1 test
- [[Tests of cw-embed]] — 20 tests
- [[Tests of cw-server]] — 6 tests
- [[Tests of cw-server (api.rs)]] — 53 tests
- [[Tests of cw-wiki]] — 113 tests
- [[Tests of cw-wiki (pipeline.rs)]] — 129 tests

## Gotchas

- The list of files no test reaches comes from the dependency graph. A file in it has no test that can reach it through imports. It is not a measured coverage figure.
- A test the index cannot follow, such as a script or a process another test starts, may run a listed file anyway. A build script is the usual example.
- A file not in the list has a test that reaches it. That says nothing about how well the test checks it. The suite notes say what each suite protects.
- The release script needs Hyper-V, a prepared virtual machine with its checkpoint, and a built package. It cannot run on a plain build machine, and the workspace command does not run it.
- Most release script cases build on the ones before them, so running one case alone works only for those that can stand alone.

## See also

- [[_index]]
- [[Build and Test]]
