---
tags: [core, cl-server, module]
---

# Query Module (api)

> Looking things up: files, symbols, context, the graph, search and ask.

## What it does

This module holds the read-only lookup routes of a repository's index: the file list, symbol search by name or file, one symbol's detail, the context of a file or symbol, the shortest dependency path, the graph for the app's map, text and semantic search, and a question that is answered from the wiki notes. Clients are the desktop app and the MCP bridge.

## Source

- `crates/cl-server/src/api/query.rs` — module `cl_server::api::query`

## How it works

Each handler opens the repository, runs the matching index or `cl_wiki::query` call inside `blocking`, and returns JSON. `find_symbols` lists the symbols of one file when `file` is given, otherwise searches by name with the limit capped at 500. `graph` joins the symbols with their metrics (position, rank, community) into nodes, keeps only edges of dependency kinds whose two ends are nodes, and sorts and removes duplicates, giving index pairs into the node list.

`search` caps the limit at 100 and has two modes. With `mode=text` it calls `cl_wiki::semantic::search_with` with no embedder, so it matches words alone. Any other value, or none, calls `semantic::search`, which merges in the embedder's matches. With no `kind`, both modes rank notes, symbols and files each by themselves and deal the places out in turns, after the hits named exactly like the query, so one kind cannot crowd out the others. A kind that runs out gives its places away.

`ask` returns the summaries of the best matching notes.

## Items

- `list_files` — internal function, returns `Api<Vec<cl_core::FileRecord>>`; called by `routes`.
- `pub(super) struct SymbolsQuery` — internal struct; used by `find_symbols`.
- `find_symbols` — internal function, returns `Api<Vec<cl_core::Symbol>>`; called by `routes`.
- `pub(super) struct NameQuery` — internal struct; used by `symbol_detail`.
- `symbol_detail` — internal function, returns `Api<cl_wiki::query::SymbolDetail>`; called by `routes`.
- `pub(super) struct TargetQuery` — internal struct; used by `context`, `why`.
- `context` — internal function, returns `Api<cl_wiki::query::Context>`; called by `routes`.
- `pub(super) struct PathQuery` — internal struct; used by `dependency_path`.
- `dependency_path` — internal function, returns `Api<Vec<String>>`; called by `routes`.
- `pub(super) struct GraphNode` — internal struct; used by `GraphData`, `graph`.
- `pub(super) struct GraphData` — internal struct; used by `graph`.
- `pub(super) async fn graph(State(state): State<AppState>, Path(id): Path<String>) -> Api<GraphData>` — internal function, returns `Api<GraphData>`; called by `routes`.
- `pub(super) struct SearchQuery` — internal struct; used by `search`.
- `pub(super) fn default_search_limit() -> usize` — internal function, returns `usize`; called by `CoverageBody`, `LimitQuery`, `SearchQuery`.
- `search` — internal function, returns `Api<Vec<cl_index::Hit>>`; called by `routes`.
- `pub(super) struct AskBody` — internal struct; used by `ask`.
- `ask` — internal function, returns `Api<cl_wiki::query::Answer>`; called by `routes`.

And 1 more private item with no comment.

## Depends on

- [[Query Module]] — uses `Answer`, `Context`, `SymbolDetail`, `answer`
- [[Index]] — uses `edges`, `files`, `find_symbols`, `metrics`
- [[Api Module]] — uses `Api`, `blocking`
- [[Semantic Module]] — uses `search`, `search_with`
- [[Repo (api)]] — uses `index`, `open`
- [[Model Module]] — uses `FileRecord`
- [[Analyze Module]] — uses `DEPENDENCY_KINDS`
- [[Symbol]] — uses `Symbol`

## Used by

- [[Analysis Module (api)]] — from `CoverageBody`, `LimitQuery`, `why`
- [[Api Module]] — from `routes`, `syncs_that_wait_together_run_once`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The repository flow test of the API suite asks a registered demo repository for what it knows, and other API tests use search after a write.

They hold in place:

- A search finds a symbol by a word of its doc comment, and in text mode a word typed half-way finds it while another form of the word does not.
- The text typed as a note's title lists that note first, in text mode and in the default mode.
- A search with no kind answers with notes, symbols and files together.
- A `kind=note` search finds a note after it was approved or explained, and no longer finds one that was retired.
- The symbol route gives the definition and its users, the context route names the notes of a file, the path route gives the chain of two symbols, the graph route gives nodes and the one edge, and `ask` answers with the note that matches.

Left unprotected: the default mode finding another form of a word through the embedder is not asserted, because the embedder is one slot for the whole process and other tests change it. The limits of symbols and search, the listing by file, the listing of files, and the dealing of places between kinds when one kind runs out have no check in these files. The embedding job tests do not reach this code.

## Gotchas

- Default limits differ: symbols 50 (max 500), search 20 (max 100). `default_search_limit` is shared with the analysis module.
- `mode=text` skips the embedder, so it is fast enough for each pause in typing; any other mode value, or none, uses the embedder.
- Nodes without a symbol record are dropped from the graph, and edges to them go too.
- The embedder slot is shared by the whole process, so search results in the default mode depend on which embedder is configured.
- `codewiki search` on the command line also matches by words alone, like `mode=text`.

## See also

- [[_index]]
- [[cl-server]]
