---
tags: [core, cl-index]
---

# Index

> The index: a SQLite database of the structural facts of a repository.

## What it does

`Index` is the SQLite database that holds everything CodeLore knows about a repository: files, symbols, the edges between them (calls, uses), crate info, graph metrics, search documents and vectors. The scanner writes facts into it. The query, health, risk and API code read facts out. It is the one place the rest of the program asks "what is in this code". It is a cache: it can always be rebuilt from the repository, which is why a changed schema version simply wipes it.

## Source

- `crates/cl-index/src/store.rs` — definition of `Index`

## How it works

`open` makes the parent folder, opens the file, and sets WAL mode (readers do not block the writer) with `synchronous = NORMAL`. `open_in_memory` skips both; tests use it. Both call `init`.

`init` reads `PRAGMA user_version`. If it differs from `SCHEMA_VERSION`, it drops all tables, creates them again from `SCHEMA` and stamps the new version. See [[Schema Module]].

`replace_facts` is a full rewrite. In one transaction it empties files, symbols, edges, crates and external uses, then inserts the new [[Scan Module]] output. The reading methods (`files`, `symbols`, `edges_from`, `edges_to`, and so on) all go through one private `collect` helper and return rows in a fixed order.

`replace_metrics` follows the same delete-then-insert pattern for graph scores. `set_meta` and `meta` keep small key/value facts such as the indexed commit.

## Items

Declared as `pub struct Index`.

Members:

- `pub fn open(path: &Path) -> Result<Self>` — open the index at `path`, creating the file and its folders. An index with another schema version is dropped and starts empty.
- `pub fn open_in_memory() -> Result<Self>` — an index that lives in memory only, with the same schema, for tests.
- `fn init(conn: Connection) -> Result<Self>` — private method, returns `Result<Self>`; called by `Index::open`, `Index::open_in_memory`.
- `pub fn replace_facts(&mut self, facts: &RepoFacts) -> Result<()>` — replace every structural fact in one transaction.
- `pub fn set_meta(&self, key: &str, value: &str) -> Result<()>` — store `value` under `key`, replacing any earlier value.
- `pub fn meta(&self, key: &str) -> Result<Option<String>>` — the value stored under `key`; `None` when there is none.
- `pub fn files(&self) -> Result<Vec<FileRecord>>` — every indexed file, ordered by path.
- `pub fn symbols(&self) -> Result<Vec<Symbol>>` — every symbol, ordered by qualified name.
- `pub fn symbol(&self, qualified: &str) -> Result<Option<Symbol>>` — the symbol with this qualified name; `None` when there is none.
- `pub fn symbols_in_file(&self, file: &str) -> Result<Vec<Symbol>>` — the symbols of one file, in source order.
- `pub fn find_symbols(&self, needle: &str, limit: usize) -> Result<Vec<Symbol>>` — symbols whose bare or qualified name contains `needle`, exact bare-name matches first.
- `pub fn edges(&self) -> Result<Vec<Edge>>` — every edge, ordered by source, destination and kind.
- `pub fn edges_from(&self, node: &str) -> Result<Vec<Edge>>` — the edges that leave `node`, ordered by destination and kind.
- `pub fn edges_to(&self, node: &str) -> Result<Vec<Edge>>` — the edges that arrive at `node`, ordered by source and kind.
- `pub fn crates(&self) -> Result<Vec<CrateInfo>>` — the crates found in the repository, ordered by name.
- `pub fn external_uses(&self) -> Result<Vec<ExternalUse>>` — the external crates each file imports, with the names it takes from them, ordered by crate and file.
- `pub fn replace_metrics(&mut self, metrics: &[(String, NodeMetrics)]) -> Result<()>` — replace every stored metric in one transaction. Each pair is a node and its metrics.
- `pub fn metrics(&self) -> Result<Vec<(String, NodeMetrics)>>` — every stored metric with its node, ordered by node.

And 1 more private item with no comment.

## Depends on

- [[Store Module]] — uses `NodeMetrics`, `SYMBOL_COLUMNS`, `db`, `edge_from_row`
- [[Schema Module]] — uses `DROP_ALL`, `SCHEMA`, `SCHEMA_VERSION`
- [[Model Module]] — uses `Edge`, `FileRecord`
- [[Error]] — uses `external`, `io`
- [[Error Module]] — uses `Result`
- [[Resolve Module]] — uses `ExternalUse`
- [[Language]] — uses `parse`
- [[Symbol]] — uses `Symbol`

## Used by

- [[Semantic Module]] — from `a_budget_that_ran_out_leaves_the_rest_waiting`, `a_document_the_embedder_failed_on_is_embedded_with_the_next_one`, `a_note_titled_like_the_query_stays_above_vector_matches`, `a_run_refuses_vectors_that_do_not_match_its_batch`
- [[cl-wiki]] — from `a_cycle_is_two_sibling_files_not_a_module_and_its_parent`, `a_healthy_repository_gets_no_suggestions`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `apply_writes_both_files_and_preserves_the_authors_text`
- [[Service Module]] — from `built`, `index_note`, `index_notes`, `open_existing_index_in`
- [[Query Module]] — from `answer`, `context`, `dependency_path`, `overview`
- [[Gitintel Module]] — from `blast_radius`, `change_risk`, `file_risk`, `hotspots`
- [[Coverage Module]] — from `import`, `import_text`, `load`, `report`
- [[Query Module (api)]] — from `find_symbols`, `graph`, `list_files`
- [[Health Module]] — from `dead_code`, `doc_drift`, `file_health`

## Tested by

5 tests inline in `crates/cl-index/src/store.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/gitintel.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/refactor.rs`
- and 6 more

```sh
cargo test -p cl-index --lib store::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test contracts
cargo test -p cl-wiki --test coverage
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test gitintel
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test refactor
```

## What the tests protect

The inline tests use an in-memory `Index` and one temporary file. They hold in place the promises of the store itself:

- Facts written come back equal: files, symbols, edges, crates and external uses. Writing the same facts twice replaces them and does not duplicate them.
- A symbol attribute that holds a comma survives a round trip, and so does an empty attribute.
- `find_symbols` puts an exact bare-name match first, and `_` in the needle is a plain character, not a wildcard.
- `set_meta` replaces an earlier value, `meta` is `None` before any write, and metrics round-trip.
- An index file in a folder that did not exist is created, and its data is still there when it is opened again.

The analysis tests of [[Tests of cl-wiki]] use `Index` only as a fixture: they fill an in-memory index with `open_in_memory` and a reindex of a small repository, and check the reports built on it. These are the agent briefing, contracts, coverage, decisions, git history, health, refactoring, security and test-map tests. The test-map tests write a small project for each language into a temporary folder. The health tests also read `edges` to check that a guessed edge is stored with low confidence. A failure there points at the report code before it points at the store.

What no test protects: the wipe when `SCHEMA_VERSION` differs, the WAL setting, the silent loss of a symbol with a repeated qualified name, the read-back of an unknown symbol or edge kind, a stored external-use row that does not decode, and `%` in a search needle.

## Gotchas

- A changed schema version wipes the whole index, search documents and vectors too. It is rebuilt, not migrated.
- `replace_facts` inserts symbols with `INSERT OR IGNORE`. If two symbols share a qualified name, the first one wins and the rest vanish silently.
- A symbol's attributes are stored as a JSON array in one column, so an attribute may hold a comma. A row whose attributes do not read as JSON, such as one written by an older version that joined them with commas, comes back as a symbol without attributes, not as an error.
- `find_symbols` strips `%` from the needle and escapes `_`, so both act as plain characters. Exact bare-name matches come first, then shorter qualified names.
- A stored external-use row whose names do not decode becomes a row with no names, not an error.
- A symbol row with an unknown kind reads back as a function. An unknown edge kind reads back as a reference.

## See also

- [[_index]]
- [[Store Module]]
