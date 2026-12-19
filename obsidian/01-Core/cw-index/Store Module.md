---
tags: [core, cw-index, module]
---

# Store Module

> Reads and writes of structural facts.

## What it does

This module is the core of the index database. It defines the [[Index]] struct that wraps one SQLite connection, and it reads and writes the structural facts of a repository: files, symbols, edges, crates, external uses and graph metrics. It also holds `NodeMetrics`, the per-node scores (PageRank, betweenness, strongly connected component, community, and layout x and y) that the graph views use. The other `cw-index` modules add their own methods to `Index`.

## Source

- `crates/cw-index/src/store.rs` — module `cw_index::store`

## How it works

`db` is a small helper. Given a context string such as "writing facts", it returns a closure that turns a `rusqlite::Error` into a CodeLore `Error` carrying that context. Every query in the crate uses it.

`symbol_from_row` and `edge_from_row` turn a database row back into a `Symbol` or an `Edge`. Text columns like kind and confidence are parsed back into enums; an unknown symbol kind reads as a function and an unknown edge kind as a reference. The `attrs` column holds a JSON array of strings. It is written with `serde_json` and read back the same way; text that does not decode reads as no attributes.

Writes follow one pattern: open a transaction, delete the old rows, insert the new ones, commit. A failure in the middle leaves the old data in place. The index is a cache, so a changed schema version drops everything and starts empty.

## Items

- `pub(crate) fn db(context: &'static str) -> impl Fn(rusqlite::Error) -> Error` — internal function, returns `impl Fn(rusqlite::Error) -> Error`; called by `Index::collect`, `Index::document_opening`, `Index::documents`, `Index::init` and 17 more.
- `pub struct NodeMetrics` — the graph measures of one node, as `replace_metrics` stores them and `metrics` reads them: PageRank, betweenness, the strongly connected component and community it belongs to, and its layout position (`x`, `y`).
- [[Index]] — the index: a SQLite database of the structural facts of a repository.

And 3 more private items with no comment.

## Depends on

- [[Model Module]] — uses `Edge`, `parse`
- [[Error]] — uses `Error`, `external`
- [[Confidence]] — uses `parse`
- [[Symbol]] — uses `Symbol`
- [[SymbolKind]] — uses `parse`
- [[Visibility]] — uses `parse`

## Used by

- [[Index]] — from `collect`, `edges`, `edges_from`, `edges_to`
- [[cw-index]] — from `document_opening`, `documents`, `matches`, `nearest`
- [[Repo]] — from `at`, `build`, `new`
- [[Vectors Module]] — from `delete`, `upsert`
- [[Analyze Module]] — from `analyze`, `metrics_map`
- [[Generate Module]] — from `generate`, `generate_with`

## Tested by

5 tests inline in `crates/cw-index/src/store.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/contracts.rs`, `crates/cw-wiki/tests/coverage.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/gitintel.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/refactor.rs`
- and 6 more

```sh
cargo test -p cw-index --lib store::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test contracts
cargo test -p cw-wiki --test coverage
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test gitintel
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test refactor
```

## What the tests protect

The inline tests use an in-memory `Index` and one temporary file. They hold in place that facts written come back equal in every table this module owns, and that writing twice replaces and does not duplicate. A symbol attribute with a comma or an empty attribute survives the round trip through the JSON column. `find_symbols` puts an exact name first and treats `_` as a plain character. Meta values are replaced, and metrics come back as stored. Data in a file is still there after reopening it.

The report tests of [[Tests of cw-wiki]] (agent briefing, session briefing, contracts, coverage, decisions, git history, health and refactoring) only use the store as a fixture, so they would show a broken read as a wrong report. The health tests also read `edges` back and expect the stored confidence of a guessed call to be low.

Unprotected: the fallback of an unknown symbol or edge kind, an `attrs` text that does not decode, the rounding of `x` and `y` between f64 and f32, the order guaranteed for `edges_from` and `edges_to`, and a failure halfway through a write, which should keep the old rows.

## Gotchas

- `SYMBOL_COLUMNS` and the column order of the `symbols` table must match `symbol_from_row` by position. Change one, change all.
- Metrics are written as f64 and `x` and `y` are read back as f32, so tiny rounding is possible.
- `db` takes a `&'static str`, so a context message cannot be built at run time.
- An unknown kind or confidence in a row never fails the read: it becomes a function or a reference, so a bad value hides instead of showing.

## See also

- [[_index]]
- [[cw-index]]
