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
Files with tests: 219
Tests: 1770
Source files no test reaches: 19
.github/scripts/upstream_check.py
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
- A script for a release in a clean Windows guest, `scripts/vm/test-release.ps1`. It restores a checkpoint of a virtual machine, installs the packaged release, uses the app as a user would, uninstalls it, and keeps screenshots, a recording, a results file and a timing table under `report`. It decides only what a program can decide, such as exit codes, files and processes; whether a page was drawn right is for a person reading the screenshots. Options choose a graphics card share, a hardened guest, an older package for the update case, a published tag to compare, the Claude Code plugin cases, or cases to run (`-Only`) or skip (`-Skip`). `-NoGpuSubset` runs the shorter pass for a guest without a graphics card. `-GuideShots` also photographs the app for the user guide. `-Previous` compares timing with an earlier report.
- Cases for bugs of past releases in the same script: many notes submitted at once while git reads the wiki folder, a search that must list notes, and a scan of a large generated TypeScript repository whose time is recorded (`-ScanFiles`, `-ScanBudgetSeconds`).
- A last case reads every Error line the guest's programs logged and fails on one that no case expects.
- Manual checks of the running app, done before a release.

The commands, the counts and the list of unreached files above are facts written by rule from the code.

## Depends on

- [[Tests of codewiki]] — 37 tests
- [[Tests of codewiki (hook.rs)]] — 63 tests
- [[Tests of cw-client]] — 1 test
- [[Tests of cw-embed]] — 20 tests
- [[Tests of cw-server]] — 6 tests
- [[Tests of cw-server (api.rs)]] — 53 tests
- [[Tests of cw-wiki]] — 114 tests
- [[Tests of cw-wiki (pipeline.rs)]] — 129 tests

## Gotchas

- The list of files no test reaches comes from the dependency graph. A file in it has no test that can reach it through imports. It is not a measured coverage figure.
- A test the index cannot follow, such as a script or a process another test starts, may run a listed file anyway. A build script is the usual example.
- A file not in the list has a test that reaches it. That says nothing about how well the test checks it. The suite notes say what each suite protects.
- The release script needs Hyper-V, a prepared virtual machine with its checkpoint, and a built package. The workspace command does not run it.
- Most release script cases build on the ones before them, so running one case alone works only for those that can stand alone. A selection with `-Only` always gets the error-line check (ER9) added.
- The no-graphics-card list holds only cases proved on a guest. Cases of 0.9.0 and 0.9.1 in it are marked as not yet run there, so prove them with `-Only` first.
- The large-repository case only records its time unless a budget is given, so by default it does not fail on slowness.

## See also

- [[_index]]
- [[Build and Test]]
