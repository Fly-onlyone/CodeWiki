---
tags: [core, cw-server, module]
---

# Analysis Module (api)

> Analysis of the history, the health, the tests and the security of a repository.

## Source

- `crates/cw-server/src/api/analysis.rs` — module `cw_server::api::analysis`

## How it works

What the functions of this module call:

1. `history` calls `blocking` in [[Api Module]], then `load` in [[Gitintel Module]], then `Repo::open` in [[Repo (api)]].
2. `hotspots` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `load`, then `hotspots` (both in [[Gitintel Module]]).
3. `file_risk` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `load`, then `file_risk` (both in [[Gitintel Module]]).
4. `blast_radius` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `blast_radius` in [[Gitintel Module]].
5. `change_risk` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `load`, then `working_tree_changes`, then `change_risk` (all in [[Gitintel Module]]).

12 more entry points: `dead_code`, `doc_drift`, `file_health`, `list_decisions`, `create_decision`, `why`, and 6 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `history` — commit history per file: authors, bus factor and change partners.
- `pub(super) struct LimitQuery` — internal struct; used by `coverage`, `hotspots`, `refactor`.
- `hotspots` — internal function, returns `Api<Vec<cw_wiki::gitintel::Hotspot>>`; called by `routes`.
- `pub(super) struct FileQuery` — internal struct; used by `blast_radius`, `file_risk`.
- `file_risk` — internal function, returns `Api<cw_wiki::gitintel::FileRisk>`; called by `routes`.
- `blast_radius` — internal function, returns `Api<cw_wiki::gitintel::BlastRadius>`; called by `routes`.
- `pub(super) struct ChangeBody` — internal struct; used by `change_risk`, `impacted_tests`.
- `change_risk` — internal function, returns `Api<cw_wiki::gitintel::ChangeRisk>`; called by `routes`.
- `dead_code` — internal function, returns `Api<Vec<cw_wiki::health::DeadSymbol>>`; called by `routes`.
- `doc_drift` — internal function, returns `Api<cw_wiki::health::DocReport>`; called by `routes`.
- `file_health` — internal function, returns `Api<Vec<cw_wiki::health::FileHealth>>`; called by `routes`.
- `list_decisions` — internal function, returns `Api<Vec<cw_wiki::decisions::Decision>>`; called by `routes`.
- `create_decision` — internal function, returns `Api<Value>`; called by `routes`.
- `why` — internal function, returns `Api<cw_wiki::decisions::Why>`; called by `routes`.
- `test_map` — internal function, returns `Api<cw_wiki::testmap::TestMap>`; called by `routes`.
- `impacted_tests` — internal function, returns `Api<cw_wiki::testmap::Impact>`; called by `routes`.
- `coverage` — coverage imported earlier; without one, a report found in a conventional place in the repository is read but not stored.
- `import_coverage` — internal function, returns `Api<cw_wiki::coverage::CoverageReport>`; called by `routes`.
- `security` — internal function, returns `Api<Vec<cw_wiki::security::SecurityFinding>>`; called by `routes`.
- `refactor` — internal function, returns `Api<Vec<cw_wiki::refactor::Suggestion>>`; called by `routes`.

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

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## See also

- [[_index]]
- [[cw-server]]
