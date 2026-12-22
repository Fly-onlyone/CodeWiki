---
tags: [core, cl-index, module]
---

# Schema Module

> Database schema.

## What it does

This module holds the SQL that defines the index database: a version number, the statements that create every table, and the statements that drop them. It has no logic. [[Index]] runs these strings when it opens a database.

## Source

- `crates/cl-index/src/schema.rs` — module `cl_index::schema`

## How it works

`SCHEMA` creates tables only if they are missing: `meta`, `files`, `symbols`, `edges`, `crates`, `external_uses`, `metrics`, `vectors`, and an FTS5 virtual table `documents`. Most tables are `WITHOUT ROWID` with a text primary key. `edges` has a composite key of source, destination and kind. `documents` is tokenized so that an underscore counts as part of a word, which keeps names like `sha256_hex` in one piece.

`DROP_ALL` removes every one of those tables. `SCHEMA_VERSION` is stored in the database as `user_version`. On open, a mismatch runs `DROP_ALL` and then `SCHEMA`.

## Items

- `pub const SCHEMA_VERSION: i64` — public constant; used by `Index::init`.
- `pub const SCHEMA: &str` — public constant; used by `Index::init`.
- `pub const DROP_ALL: &str` — public constant; used by `Index::init`.

## Used by

- [[Index]] — from `init`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/gitintel.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/refactor.rs`
- and 6 more

```sh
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

No test checks the schema text by itself. It runs whenever a test opens an index, so the tests only prove that the SQL is valid and that the tables hold what [[Index]] writes: facts, metrics and meta values come back equal, and data in a file survives opening it again. The inline search tests also fill the `documents` table and read it back. The report tests of [[Tests of cl-wiki]], such as the briefing, agent briefing, coverage, decisions and health tests, fill an in-memory index on this schema through a reindex and read it back through the analysis code. The health tests, for one, rely on the `edges` table returning the confidence an edge was stored with.

What they leave unprotected: that `SCHEMA_VERSION` was raised after a change to `SCHEMA`, that every table is named in `DROP_ALL`, that the version mismatch really wipes an old database, and the `vectors` table, which no listed test writes. A schema edit without a version bump passes every test and breaks only the developer's existing index.

## Gotchas

- Bump `SCHEMA_VERSION` on any change to `SCHEMA`. If you forget, an old database keeps the old tables, because `CREATE TABLE IF NOT EXISTS` skips them.
- Add every new table to `DROP_ALL` too. A table missing there survives a version bump with stale rows.
- There is no migration. A bump deletes all data, including search documents and vectors, and the index must be built again.

## See also

- [[_index]]
- [[cl-index]]
