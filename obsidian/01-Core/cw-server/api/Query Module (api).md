---
tags: [core, cw-server, module]
---

# Query Module (api)

> Looking things up: files, symbols, context, the graph, search and ask.

## Source

- `crates/cw-server/src/api/query.rs` — module `cw_server::api::query`

## How it works

What the functions of this module call:

1. `list_files` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]].
2. `find_symbols` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]].
3. `symbol_detail` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `symbol_detail` in [[Query Module]].
4. `context` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `context` in [[Query Module]].
5. `dependency_path` calls `blocking` in [[Api Module]], then `dependency_path` in [[Query Module]], then `Repo::open` in [[Repo (api)]].

3 more entry points: `graph`, `search`, `ask`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `list_files` — internal function, returns `Api<Vec<cw_core::FileRecord>>`; called by `routes`.
- `pub(super) struct SymbolsQuery` — internal struct; used by `find_symbols`.
- `find_symbols` — internal function, returns `Api<Vec<cw_core::Symbol>>`; called by `routes`.
- `pub(super) struct NameQuery` — internal struct; used by `symbol_detail`.
- `symbol_detail` — internal function, returns `Api<cw_wiki::query::SymbolDetail>`; called by `routes`.
- `pub(super) struct TargetQuery` — internal struct; used by `context`, `why`.
- `context` — internal function, returns `Api<cw_wiki::query::Context>`; called by `routes`.
- `pub(super) struct PathQuery` — internal struct; used by `dependency_path`.
- `dependency_path` — internal function, returns `Api<Vec<String>>`; called by `routes`.
- `pub(super) struct GraphNode` — internal struct; used by `GraphData`, `graph`.
- `pub(super) struct GraphData` — internal struct; used by `graph`.
- `pub(super) async fn graph(State(state): State<AppState>, Path(id): Path<String>) -> Api<GraphData>` — internal function, returns `Api<GraphData>`; called by `routes`.
- `pub(super) struct SearchQuery` — internal struct; used by `search`.
- `pub(super) fn default_search_limit() -> usize` — internal function, returns `usize`; called by `CoverageBody`, `LimitQuery`, `SearchQuery`.
- `search` — internal function, returns `Api<Vec<cw_index::Hit>>`; called by `routes`.
- `pub(super) struct AskBody` — internal struct; used by `ask`.
- `ask` — internal function, returns `Api<cw_wiki::query::Answer>`; called by `routes`.

And 1 more private item with no comment.

## Depends on

- [[Query Module]] — uses `Answer`, `Context`, `SymbolDetail`, `answer`
- [[Index]] — uses `edges`, `files`, `find_symbols`, `metrics`
- [[Api Module]] — uses `Api`, `blocking`
- [[Semantic Module]] — uses `search`, `search_with`
- [[Repo (api)]] — uses `index`, `open`
- [[Model Module]] — uses `FileRecord`
- [[Search Module]] — uses `Hit`
- [[Analyze Module]] — uses `DEPENDENCY_KINDS`

## Used by

- [[Analysis Module (api)]] — from `CoverageBody`, `LimitQuery`, `why`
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
