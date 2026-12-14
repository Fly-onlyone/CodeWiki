---
tags: [core, cw-server, module]
---

# Query Module (api)

> Looking things up: files, symbols, context, the graph, search and ask.

## What it does

This module holds the read-only lookup routes of a repository's index: the file list, symbol search by name or file, one symbol's detail, the context of a file or symbol, the shortest dependency path, the graph for the app's map, text and semantic search, and a question that is answered from the wiki notes. Clients are the desktop app and the MCP bridge.

## Source

- `crates/cw-server/src/api/query.rs` — module `cw_server::api::query`

## How it works

Each handler opens the repository, runs the matching index or `cw_wiki::query` call inside `blocking`, and returns JSON. `find_symbols` lists the symbols of one file when `file` is given, otherwise searches by name with the limit capped at 500. `graph` joins the symbols with their metrics (position, rank, community) into nodes, keeps only edges of dependency kinds whose two ends are nodes, and sorts and removes duplicates, giving index pairs into the node list. `search` caps the limit at 100. With `mode=text` it searches words only through `search_with` and no embedder. Otherwise `semantic::search` merges embedder matches. `ask` returns the summaries of the best matching notes.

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

## What the tests protect

The api tests ask a repository for what it knows in one flow, covering the lookups of symbols, context and search, and they check that the default mode finds an inflected word through the word-form embedder while the text mode keeps its own order. The graph route and the dependency path route have no check I could find in the listed files. Limits for symbols and search are also unchecked.

## Gotchas

- Default limits differ: symbols 50 (max 500), search 20 (max 100). `default_search_limit` is shared with the analysis module.
- `mode=text` skips the embedder, so it is fast enough for each pause in typing; any other mode value, or none, uses the embedder.
- Nodes without a symbol record are dropped from the graph, and edges to them go too.
- The embedder slot is shared by the whole process, so search results depend on which embedder is configured.

## See also

- [[_index]]
- [[cw-server]]
