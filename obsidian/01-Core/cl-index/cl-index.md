---
tags: [core, cl-index]
---

# cl-index

> SQLite index: files, symbols, edges, metrics and full-text search for CodeLore.

## What it does

Keeps what CodeLore knows about a repository in one SQLite database: files, symbols, edges between them, the crates found, the external crates each file imports, graph metrics, full-text documents and embedding vectors. Other crates read it to answer questions fast, without parsing the code again.

The index is a cache. Everything in it can be rebuilt from the repository and the vault, so it is safe to delete at any time.

## Source

- `crates/cl-index/Cargo.toml` — package manifest
- `crates/cl-index/src/lib.rs` — crate root

## How it works

The crate root only declares four modules and re-exports their public types: `Index`, `NodeMetrics`, `Document`, `Hit`, `VectorRow` and the constant `PINNED_TIERS`. The work is in the modules.

The [[Store Module]] holds `Index`. `Index::open` creates the folders and the file, turns on WAL mode and opens the database. `Index::open_in_memory` makes one for tests. Both go through the same start-up step, which reads the schema version from the SQLite `user_version` setting. If it differs from `SCHEMA_VERSION`, every table is dropped. Then the tables are created and the version is written.

`replace_facts` clears the fact tables and writes files, symbols, edges, crates and external uses in one transaction. Symbol attributes and imported names are stored as JSON text. `replace_metrics` does the same for graph scores. Reads such as `symbols`, `edges_from` and `find_symbols` return rows in a fixed order.

The [[Search Module]] owns the full-text table. `Index::replace_documents` replaces the documents of the kinds named, and `Index::replace_document` replaces or removes one. `Index::documents` reads them back, so embedding needs no new scan. `Index::search` turns the user's words into a safe query with `fts_query` and returns ranked hits, with titles weighing five times the body. A note titled like the query comes first, then a symbol or file named exactly like it, then notes whose title starts with the query or holds all its words. `Index::search_tiered` gives the tier of each hit, and `PINNED_TIERS` marks the tiers that a caller merging other matches keeps on top.

The [[Vectors Module]] stores embedding vectors as little-endian float blobs. `store_vectors` and `upsert_vectors` write them, `prune_vectors` removes old ones, and `nearest` ranks the stored vectors by dot product. `vector_hashes` and `vector_kinds` show what is already embedded. `document_opening` gives the start of a document body for hits that have no snippet.

The [[Schema Module]] holds the table definitions and the version number.

## Items

Modules:

- [[Schema Module]] — database schema.
- [[Search Module]] — Full-text search over notes, symbols and files (SQLite FTS5, BM25).
- [[Store Module]] — reads and writes of structural facts.
- [[Vectors Module]] — embedding vectors for semantic search.

## Depends on

- [[Search Module]] — uses `EXACT_TITLES`, `Probe`, `TIER_BONUS`, `fts_query`
- [[Vectors Module]] — uses `VectorRow`, `delete`, `from_blob`, `upsert`
- [[Error Module]] — uses `Result`
- [[Store Module]] — uses `db`
- [[Document]] — uses `Document`
- [[Hit]] — uses `Hit`

## Used by

- [[Semantic Module]] — from `a_budget_that_ran_out_leaves_the_rest_waiting`, `a_document_the_embedder_failed_on_is_embedded_with_the_next_one`, `a_note_titled_like_the_query_stays_above_vector_matches`, `a_run_refuses_vectors_that_do_not_match_its_batch`
- [[Service Module]] — from `index_note`, `index_notes`, `reindex`
- [[Run]] — from `plan`, `store`
- [[cl-server]] — from `a_note_written_while_the_job_embeds_gets_the_vector_of_its_new_text`
- [[Embed Job Module]] — from `embed_repo`

## Tested by

23 tests inline in the crate's source files.

```sh
cargo test -p cl-index
```

## What the tests protect

The tests sit inside the crate's modules and use an in-memory index or one temporary file. No test needs a model or a network.

Store: facts written come back equal, including crates and external uses. A second write replaces the first instead of adding to it. A file reopened keeps its data, also when its folder did not exist. `find_symbols` puts exact names first and treats `_` as plain text. A symbol attribute with a comma round-trips. Metadata and metrics are replaced by key.

Search: a title match ranks above a body match. A note titled like the query comes first, however it is cased or spaced, and an exact symbol name or file path keeps its place. A kind filter, prefixes and names with underscores all match. Hostile input is never read as query syntax. A stop word alone makes no hit. A title with non-ASCII letters is found among many title matches, and a one-letter query reads only a bounded number of rows. `documents` returns only the kinds asked for, in write order, and replacing one kind keeps the others.

Vectors: stored vectors are ranked by closeness, a query of another length matches nothing, a batch leaves other vectors alone, pruning deletes only what is not kept of the kinds named, and a vector with the same key is replaced. The text used to open a document has its whitespace flattened.

Unprotected inside the crate: the schema version wipe (no test opens a database written with another version), any failure halfway through a write, and `replace_document`, which only a test of the wiki's service layer covers.

## Gotchas

- A database with a different schema version is dropped and rebuilt, not migrated. Anyone who changes a table must raise `SCHEMA_VERSION`, or old files keep the old tables.
- Do not keep anything in the index that cannot be rebuilt. It is a cache and may be deleted.
- `replace_facts` stores files, symbols, edges, crates and external uses. It does not store the workflows that `RepoFacts` carries: there is no table for them, so a reader of the index cannot ask for them. Anyone who needs them must scan the repository again.
- The index does not know which embedder made a vector. The embedder's name is part of the hash stored with each vector, so a changed embedder shows up as a changed hash. `nearest` skips vectors whose length differs from the query, but two embedders that give the same length would be compared.
- `nearest` scores by dot product, so the caller must pass unit vectors.
- `replace_facts` ignores a second symbol with the same qualified name: the first one stays. A second external use of the same crate by the same file is ignored too.
- A symbol row whose attributes cannot be read as JSON comes back with no attributes, and an external use whose names cannot be read comes back with no names. Neither is an error. A crate row that cannot be decoded is different: `crates` fails with an error.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
