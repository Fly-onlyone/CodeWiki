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
Files with tests: 224
Tests: 1818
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

The repository has these kinds of tests.

- Tests inside the code: Rust unit tests next to the functions they check. They run on every commit with the workspace command above.
- Tests in a crate's own `tests` folder: they use the crate's public surface, often through a real process, a real socket or a temporary git repository. Each has a suite note above. The hook tests fix the backend wait (`CODEWIKI_HOOK_BACKEND_MS`) at 10 seconds.
- `scripts/test-gpui-base.ps1` runs the unit tests of the vendored `gpui-base`, which is outside the workspace, so CI never builds them. For one run it copies the workspace lock file beside it, adds two dev-dependencies and stubs one helper that gpui 0.3 lacks, then puts every file back, also after a failure. `-Filter ''` runs all tests and `-Keep` keeps the build.
- `scripts/vm/test-release.ps1`, a release test in a clean Windows guest. It restores a checkpoint, installs the packaged release, uses the app as a user would, uninstalls it, and keeps screenshots, a recording and a results file under `report`. It decides only what a program can decide; a person reads the screenshots. `-Only` and `-Skip` choose cases, and `-NoGpuSubset` runs the cases for a guest without a graphics card.
- `scripts/vm/guest/mcp-tool.ps1` runs inside the guest: it starts the MCP bridge over stdio and calls one tool.
- Cases for past bugs. VM1 has 12 bridges submit 72 notes while `git status` loops. SC2 and SC3 run `codewiki update` through `scripts/vm/guest/scan-race.ps1` and, three seconds in, delete the files it has not read yet (SC2) or replace each with a folder (SC3); it must end with exit 0. SN1 expects no search hit that is a diagram's source. ER9 fails on any unexpected Error line in the guest's logs.
- Manual checks of the running app, before a release.

## Depends on

- [[Tests of codewiki]] — 37 tests
- [[Tests of codewiki (hook.rs)]] — 63 tests
- [[Tests of cw-client]] — 1 test
- [[Tests of cw-embed]] — 20 tests
- [[Tests of cw-server]] — 6 tests
- [[Tests of cw-server (api.rs)]] — 57 tests
- [[Tests of cw-wiki]] — 114 tests
- [[Tests of cw-wiki (pipeline.rs)]] — 130 tests

## Gotchas

- The list of files no test reaches comes from the dependency graph. A file in it has no test that can reach it through imports. It is not a measured coverage figure.
- A test the index cannot follow, such as a script or a process another test starts, may run a listed file anyway.
- A file not in the list has a test that reaches it. That says nothing about how well the test checks it. The suite notes say what each suite protects.
- The release script needs Hyper-V, a prepared virtual machine with its checkpoint, and a built package. The workspace command does not run it.
- Most release script cases build on the ones before them, so running one case alone works only for those that can stand alone. A selection with `-Only` always gets the error-line check (ER9) added.
- The no-graphics-card list (`$NoGpuCases`, kept by hand at the top of the script) holds the cases that draw or move, with the setup they stand on. A case outside it is not run in that pass, so add a new case by hand. VM1, SK1, SC1, SC2, SC3, SY1, SY2 and SN1 are for the full pass only.
- The large-repository case (SC1) only records its time while `-ScanBudgetSeconds` is 0.
- SC2 and SC3 time a deletion against a running update. A fixture too small for the guest fails as INCONCLUSIVE, not as a pass.
- A failed VM1 that starts with RIG FAULT is a fault of the script or guest, not of the release.
- With `-Hardened`, an S1 that found Defender down makes S2, S3 and SX pass only as an inconclusive note.
- The `gpui-base` run needs about 6 GB with `-Keep`, and the gutter-icon tests fail under the stub; the default filter leaves them out.

## See also

- [[_index]]
- [[Build and Test]]
