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
Files with tests: 251
Tests: 2088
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

- Most tests sit inside the code. Larger suites are in each crate's `tests` folder and have their own notes.
- `scripts/test-gpui-base.ps1` runs the tests of the vendored `gpui-base`, which is outside the workspace. It adds what they need for the run and restores the files after.
- `scripts/vm/test-release.ps1` is the release test. It restores a clean guest, installs, uses and uninstalls the package, and keeps screenshots, a recording and results under `report`. `-Only` and `-Skip` pick cases.
- `scripts/vm/guest/mcp-tool.ps1` calls one MCP tool through the bridge for the cases.
- The RB cases cover the rename from CodeWiki.
- Some cases exist for past bugs: many bridges submitting notes while git reads them, many note writers at once, a worktree inside the repository, scans racing with deletes, growth of time and memory, a backend that stops answering, and wrong facts in the notes of a Rust workspace.
- `-PreviousPackage` runs only the cases written for the previous release's bugs. They differ for a CodeWiki package and a CodeLore one.
- `-PreviousZip` adds the case where the previous CodeLore release updates itself to the new one.
- `scripts/sync-scale.ps1` checks how a sync grows with repository size.
- Some checks are manual.

## Depends on

- [[Tests of cl-client]] — 1 test
- [[Tests of cl-embed]] — 20 tests
- [[Tests of cl-server]] — 7 tests
- [[Tests of cl-server (api.rs)]] — 60 tests
- [[Tests of cl-wiki]] — 83 tests
- [[Tests of cl-wiki (explanations.rs)]] — 40 tests
- [[Tests of cl-wiki (pipeline.rs)]] — 156 tests
- [[Tests of codelore]] — 43 tests
- [[Tests of codelore (hook.rs)]] — 66 tests
- [[Tests of codelore-mcp]] — 2 tests
- [[Tests of legacy-names]] — 5 tests

## Gotchas

- `-Only` also runs the case that judges error reports at the end.
- `-Hardened` turns Windows protection up before anything is installed.
- Without a graphics card only a hand-kept subset of cases runs. Several newer cases, such as the rename, update and writer load ones, belong to the full pass.
- Some rename cases need the old package (`-OldZip` or `-OldSetup`).
- A time budget of zero only records the number.
- `RIG FAULT` means the test rig failed, not the app.
- With `-Keep`, the `gpui-base` test build takes about 6 GB.
- Run the scale sweep on a quiet machine, or other work will add to the times.

## See also

- [[_index]]
- [[Build and Test]]
