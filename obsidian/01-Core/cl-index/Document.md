---
tags: [core, cl-index]
---

# Document

> One searchable unit.

## What it does

A `Document` is one piece of text that full-text search can find. It has a `kind`, a `key`, a `title` and a `body`. The `kind` is `note`, `symbol` or `file`. The `key` says where the thing lives: a note path, a qualified symbol name or a file path. Callers build documents from the wiki and the code, then hand them to the index. The same documents are read back when text is embedded for semantic search.

## Source

- `crates/cl-index/src/search.rs` — definition of `Document`

## How it works

`replace_documents` writes documents into the SQLite table `documents`. That table is an FTS5 table (SQLite full-text search) where only `title` and `body` are indexed; `kind` and `key` are stored but not searched.

`search` turns a query into hits. First the query is cut into words, and small words such as "of" or "the" are dropped, unless the query holds nothing else. Each word becomes a quoted prefix term, so user input is never read as search syntax. A `Hit` carries the same `kind`, `key` and `title`, plus a snippet cut from the body and a score. Title matches count five times as much as body matches. Then the hits are put in tiers: a note whose title equals the query (ignoring case, blanks and a trailing `.md`) comes first, then a symbol or file whose name or path equals it, then notes whose title starts with the query or holds all its words, then the rest by score. `search_tiered` returns the tier with each hit, so a caller that merges other matches can keep tiers 0 and 1 on top.

The search runs up to three queries, each bounded by a limit: the words anywhere, the words in the title, and the titles as long as the query (or that long with a `.md` ending). The last one makes sure an exact title is found even when many other titles match the same words, and even when its letters are ones SQLite does not fold, such as umlauts. Rust, not SQL, decides which of those titles is exact.

`documents` reads stored documents back by kind, in the order they were written. Embedding them again needs no scan of the repository.

## Items

Declared as `pub struct Document`.

## Used by

- [[Semantic Module]] — from `corpus`, `crowded`, `doc`, `embed_documents`
- [[cl-index]] — from `documents`, `replace_document`, `replace_documents`
- [[Service Module]] — from `index_notes`, `note_document`, `reindex`
- [[Run]] — from `plan`

## Tested by

13 tests inline in `crates/cl-index/src/search.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/agents.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/explanations/submit.rs`
- and 9 more

```sh
cargo test -p cl-index --lib search::
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test contracts
cargo test -p cl-wiki --test coverage
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
```

## What the tests protect

The inline tests hold what a stored document promises. Documents come back for the kinds asked for, in the order they were written, whole and equal to what went in. A kind that has none gives an empty list. Replacing documents of one kind leaves the other kinds in place, and replacing with nothing clears that kind. A document is found by its title and body, and by a prefix of a word, including words with underscores. Input that looks like search syntax, or is only punctuation, is read as plain words.

They also hold the order of the hits. A note titled like the query comes first, however the query is cased, spaced or ended with `.md`. An exact symbol name or file path keeps its place at the top. Notes whose titles hold the words come before text-only matches. A small word alone makes no hit, unless the query is only small words. A title with non-ASCII letters is still found among many title matches, and a one-letter query reads only as many rows as the limits allow.

The agent routes test in `crates/cl-server/tests/api/agents.rs` saves an explanation through the API, then searches for a word only the new text holds, and finds the note at once. The embedding job tests in `crates/cl-server/tests/embed_job.rs` check that a background job gives every stored document a vector, that a cancelled job leaves the rest to the next one, and that a failing embedder leaves documents waiting.

The other wiki test files fill the table through the same calls, but check briefings, contracts, coverage, decisions and submissions, not the table.

Left unprotected: a kind that is written but not listed in the first argument of `replace_documents` (the gotcha in this note), and a document with an odd character in its key.

## Gotchas

- `replace_documents` deletes every old document of the kinds you pass before it inserts. Kinds you do not pass stay.
- A document of a kind you did not list in `replace_documents` is still inserted. Pass every kind you write, or old rows of that kind pile up.
- `kind` and `key` are not searchable text. Put words you want found into `title` or `body`.

## See also

- [[_index]]
- [[Search Module]]
