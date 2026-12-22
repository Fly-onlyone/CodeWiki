---
tags: [operations]
---

# Testing

> How the tests of the repository run, and the code they leave out.

## Source

- `scripts/test-gpui-base.ps1` — test script
- `scripts/vm/test-release.ps1` — test script

## How it works

```sh
cargo test --workspace
```

```text
Files with tests: 242
Tests: 1997
Source files no test reaches: 22
.github/scripts/upstream_check.py
crates/cl-parse/src/c/references.rs
crates/cl-parse/src/resolve/edges.rs
crates/codelore-app/resources/windows_resource.rs
crates/codelore-app/src/app/init.rs
crates/codelore-mcp/src/tools/notes.rs
crates/codelore-mcp/src/tools/quality.rs
crates/codelore/src/agents.rs
crates/codelore/src/commands.rs
crates/codelore/src/commands/analysis.rs
crates/codelore/src/commands/check.rs
crates/codelore/src/commands/decisions.rs
crates/codelore/src/commands/index.rs
crates/codelore/src/commands/proposals.rs
crates/codelore/src/commands/testing.rs
crates/codelore/src/commands/vault.rs
crates/codelore/src/commands/workspace.rs
crates/codelore/src/main.rs
crates/legacy-names/src/bin/codewiki-app.rs
crates/legacy-names/src/bin/codewiki-mcp.rs
and 2 more
```

The repository has these kinds of tests.

- Tests inside the code: Rust unit tests next to the functions they check. They run on every commit with the workspace command above.
- Tests in a crate's own `tests` folder: they use the crate's public surface, often through a real process, a real socket or a temporary git repository. Each has a suite note above.
- `scripts/test-gpui-base.ps1` runs the unit tests of the vendored `gpui-base`, which is outside the workspace, so CI never builds them. For one run it copies the workspace lock file beside it, adds two dev-dependencies and stubs one helper that gpui 0.3 lacks, then puts every file back, also after a failure.
- `scripts/vm/test-release.ps1`, a release test in a clean Windows guest. It restores a checkpoint, installs the packaged release, uses the app, uninstalls it, and keeps screenshots, a recording and a results file under `report`. `-Only` and `-Skip` choose cases.
- `scripts/vm/guest/mcp-tool.ps1` runs inside the guest: it starts the MCP bridge over stdio and calls one tool.
- Rename cases RB1 to RB5: an install of CodeWiki 0.10 updated by its own updater, the setup program run over it, and the old variables that must still work.
- Cases for past bugs: VM1 has 12 bridges submit notes while `git status` loops. SC1 to SC4 measure an update's time and memory. BK1 to BK5 cover the backend of one data folder.
- `-PreviousPackage` runs only the cases written for the previous release's bugs (SC4, BK1, BK2) against that release's package.
- `scripts/sync-scale.ps1`, the scale sweep, run by hand before a release. It generates repositories of many shapes at growing sizes and fails when time, memory or a logged stage grows more than 2.8 times for a doubling of the size.
- Manual checks of the running app, before a release.

## Depends on

- [[Tests of cl-client]] — 1 test
- [[Tests of cl-embed]] — 20 tests
- [[Tests of cl-server]] — 7 tests
- [[Tests of cl-server (api.rs)]] — 59 tests
- [[Tests of cl-wiki]] — 115 tests
- [[Tests of cl-wiki (pipeline.rs)]] — 132 tests
- [[Tests of codelore]] — 43 tests
- [[Tests of codelore (hook.rs)]] — 66 tests
- [[Tests of codelore-mcp]] — 1 test
- [[Tests of legacy-names]] — 5 tests

## Gotchas

- The list of files no test reaches comes from the dependency graph. A file in it has no test that can reach it through imports. It is not a measured coverage figure.
- A test the index cannot follow, such as a script or a process another test starts, may run a listed file anyway.
- A file not in the list has a test that reaches it. That says nothing about how well the test checks it.
- The release script needs Hyper-V, a prepared virtual machine with its checkpoint, and a built package. The workspace command does not run it.
- Most release script cases build on the ones before them. A selection with `-Only` brings the cases the script lists as needs, and always gets the error-line check (ER9). With `-Hardened` it also gets S1.
- The no-graphics-card list (`$NoGpuCases`, kept by hand at the top of the script) holds the cases that draw or move. A case outside it is not run in that pass, so add a new case by hand. Several 0.11.0 cases (RB1 to RB5, BK2 to BK5, WS1) are for the full pass.
- RB1, RB2 and RB4 need the old CodeWiki zip and setup program (`-OldZip`, `-OldSetup`), and are skipped without them.
- SC1 only records its time while `-ScanBudgetSeconds` is 0. SC4 has a limit from the start.
- A failed VM1 that starts with RIG FAULT is a fault of the script or guest, not of the release.
- The `gpui-base` run needs about 6 GB with `-Keep`.
- The scale sweep needs a release build and a quiet machine. It points the data folders at its own scratch folder, so it never touches the user's installed copy.

## See also

- [[_index]]
- [[Build and Test]]
