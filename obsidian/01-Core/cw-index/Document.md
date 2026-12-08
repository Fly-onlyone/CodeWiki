---
tags: [core, cw-index]
---

# Document

> One searchable unit.

## What it does

A `Document` is one piece of text that full-text search can find. It has a `kind`, a `key`, a `title` and a `body`. The `kind` is `note`, `symbol` or `file`. The `key` says where the thing lives: a note path, a qualified symbol name or a file path. Callers build documents from the wiki and the code, then hand them to the index. The same documents are read back when text is embedded for semantic search.

## Source

- `crates/cw-index/src/search.rs` — definition of `Document`

## How it works

`replace_documents` writes documents into the SQLite table `documents`. That table is an FTS5 table (SQLite full-text search) where only `title` and `body` are indexed; `kind` and `key` are stored but not searched.

`search` turns a query into hits. A `Hit` carries the same `kind`, `key` and `title`, plus a snippet cut from the body and a score. Title matches count five times as much as body matches.

`documents` reads stored documents back by kind, in the order they were written. Embedding them again needs no scan of the repository.

## Items

Declared as `pub struct Document`.

## Used by

- [[Semantic Module]] — from `embed_documents`, `embed_documents_with`, `embed_within`, `refresh`
- [[cw-index]] — from `documents`, `replace_documents`
- [[Service Module]] — from `index_notes`, `reindex`
- [[Run]] — from `plan`

## Tested by

5 tests inline in `crates/cw-index/src/search.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/contracts.rs`, `crates/cw-wiki/tests/coverage.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations.rs`
- and 7 more

```sh
cargo test -p cw-index --lib search::
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test contracts
cargo test -p cw-wiki --test coverage
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
```

## What the tests protect

The inline tests hold what a stored document promises. Documents come back for the kinds asked for, in the order they were written, whole and equal to what went in. A kind that has none gives an empty list. Replacing documents of one kind leaves the other kinds in place, and replacing with nothing clears that kind. A document is found by its title and body, and by a prefix of a word, including words with underscores.

The server and wiki test files build real indexes from small repositories, so they fill and read documents through the same calls. Their checks are about what the API and the notes show, not about the table.

What they leave unprotected: a kind that is written but not listed in the first argument of `replace_documents` (the gotcha in this note) has no test, and neither does a document with an odd character in its key.

## Gotchas

- `replace_documents` deletes every old document of the kinds you pass before it inserts. Kinds you do not pass stay.
- A document of a kind you did not list in `replace_documents` is still inserted. Pass every kind you write, or old rows of that kind pile up.
- `kind` and `key` are not searchable text. Put words you want found into `title` or `body`.

## See also

- [[_index]]
- [[Search Module]]
