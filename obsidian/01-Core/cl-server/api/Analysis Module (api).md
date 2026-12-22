---
tags: [core, cl-server, module]
---

# Analysis Module (api)

> Analysis of the history, the health, the tests and the security of a repository.

## What it does

This module holds the HTTP handlers for analysing a repository: commit history and hotspots, file and change risk, blast radius, dead code, documentation drift, file health, decisions, test maps and impacted tests, coverage, security findings and refactoring suggestions. Each handler is thin. It opens the repository, calls the matching function in `cl_wiki`, and returns the result as JSON.

## Source

- `crates/cl-server/src/api/analysis.rs` — module `cl_server::api::analysis`

## How it works

Every handler runs its work through `blocking`, off the async runtime, and opens the repository with `Repo::open`. Query values are clamped: `limit` is at most 200. Paths from clients have backslashes turned to slashes before use.

`change_risk` and `impacted_tests` take a list of files; when it is empty they use `working_tree_changes` of the repository. `test_map` and `impacted_tests` try to load the vault metadata and add suite note names; if the vault cannot be read the files stay without a note.

`coverage` returns the stored report, or reads one from a conventional place without storing it. `import_coverage` takes the write lock, reads inline `text` or a `report` path and stores the result. It refuses a path that is not inside the repository. `security` parses `level` and drops findings below it. `create_decision` also takes the write lock.

## Items

- `history` — commit history per file: authors, bus factor and change partners.
- `pub(super) struct LimitQuery` — internal struct; used by `coverage`, `hotspots`, `refactor`.
- `hotspots` — internal function, returns `Api<Vec<cl_wiki::gitintel::Hotspot>>`; called by `routes`.
- `pub(super) struct FileQuery` — internal struct; used by `blast_radius`, `file_risk`.
- `file_risk` — internal function, returns `Api<cl_wiki::gitintel::FileRisk>`; called by `routes`.
- `blast_radius` — internal function, returns `Api<cl_wiki::gitintel::BlastRadius>`; called by `routes`.
- `pub(super) struct ChangeBody` — internal struct; used by `change_risk`, `impacted_tests`.
- `change_risk` — internal function, returns `Api<cl_wiki::gitintel::ChangeRisk>`; called by `routes`.
- `dead_code` — internal function, returns `Api<Vec<cl_wiki::health::DeadSymbol>>`; called by `routes`.
- `doc_drift` — internal function, returns `Api<cl_wiki::health::DocReport>`; called by `routes`.
- `file_health` — internal function, returns `Api<Vec<cl_wiki::health::FileHealth>>`; called by `routes`.
- `list_decisions` — internal function, returns `Api<Vec<cl_wiki::decisions::Decision>>`; called by `routes`.
- `create_decision` — internal function, returns `Api<Value>`; called by `routes`.
- `why` — internal function, returns `Api<cl_wiki::decisions::Why>`; called by `routes`.
- `test_map` — internal function, returns `Api<cl_wiki::testmap::TestMap>`; called by `routes`.
- `impacted_tests` — internal function, returns `Api<cl_wiki::testmap::Impact>`; called by `routes`.
- `coverage` — coverage imported earlier; without one, a report found in a conventional place in the repository is read but not stored.
- `import_coverage` — internal function, returns `Api<cl_wiki::coverage::CoverageReport>`; called by `routes`.
- `security` — internal function, returns `Api<Vec<cl_wiki::security::SecurityFinding>>`; called by `routes`.
- `refactor` — internal function, returns `Api<Vec<cl_wiki::refactor::Suggestion>>`; called by `routes`.

And 3 more items.

## Depends on

- [[Gitintel Module]] — uses `BlastRadius`, `ChangeRisk`, `FileRisk`, `GitIntel`
- [[Coverage Module]] — uses `CoverageReport`, `import`, `import_text`, `load`
- [[Health Module]] — uses `DeadSymbol`, `DocReport`, `FileHealth`, `dead_code`
- [[Decisions Module]] — uses `Decision`, `Why`, `create`, `list`
- [[Testmap Module]] — uses `Impact`, `TestMap`, `impacted_tests`, `test_map`
- [[Repo (api)]] — uses `index`, `open`, `vault`
- [[Api Module]] — uses `Api`, `blocking`
- [[Query Module (api)]] — uses `TargetQuery`, `default_search_limit`

## Used by

- [[Api Module]] — from `routes`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The analysis test of the API suite drives the test map, impacted tests, coverage, security and refactor routes end to end against a small demo crate. The repository test file adds a check of the suite note name on the test routes: a test file is named after its suite note when the vault has one, and has no `note` key when the repository was never synced. The embedding job tests do not call these routes.

They hold in place:

- The test map lists the test file and names the untested files. Impacted tests turn backslash paths into the same files, give the command to run, and name the changed file no test reaches. With no body and no git, nothing is impacted.
- Coverage is read from a conventional report without being stored; an import is stored and survives the deletion of the report file; inline Cobertura text works; a path outside the repository, a missing report and text that is no report are refused with 400 or 404.
- Security findings carry rule, file and line, the level filter drops findings below it, and an unknown level is refused.
- A small healthy repository has no refactor plan, and a 650-line file gets a split plan with steps and evidence.
- The routes need the token.

The history, hotspots, risk, blast radius, dead code, drift, health and decision routes have no check in these files, so a break there would pass unnoticed. The write lock that `import_coverage` and `create_decision` take is not tested either.

## Gotchas

- `import_coverage` accepts only paths made of normal parts; `..` or an absolute path gives an invalid error.
- A fetch of `coverage` with no imported report reads a file but does not save it.
- Updating the wiki holds the write lock for minutes, so `import_coverage` and `create_decision` wait for it.

## See also

- [[_index]]
- [[cl-server]]
