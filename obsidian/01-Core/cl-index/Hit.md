---
tags: [core, cl-index]
---

# Hit

> `Hit` struct defined in `cl_index::search`.

## What it does

`Hit` is one result of a search. It names the document found (`kind` is note, symbol or file, and `key` is the note path, qualified symbol name or file path), its title, a snippet of text around the match, and a score where higher is better. The index returns hits from full-text search, the semantic layer merges vector matches into the same type, and the server and the command line show them to users and agents.

## Source

- `crates/cl-index/src/search.rs` — definition of `Hit`

## How it works

`Index::search_tiered` runs up to three full-text queries: the words anywhere, the words in the title, and titles about as long as the query (or that long with `.md`), so that an exact title is found among many. Each row becomes a `Hit` with a BM25 score; title matches weigh five times body matches. `Probe::tier` then grades every hit by name: tier 0 for a note titled like the query, 1 for a symbol or file whose name or path equals it (as typed or by title), 2 for a note whose title starts with the query or holds all its words, 3 for the rest. A bonus of 1000 per tier step is added to the score, so the order is tier first, score second, key third. `Index::search` is the same list without the tiers.

The semantic search takes the hits of tiers 0 and 1 as pinned, merges the others with vector hits, and overwrites `score` with a fusion value. After that a score only compares hits of one kind.

## Items

Declared as `pub struct Hit`.

## Used by

- [[Semantic Module]] — from `Ranked`, `a_search_of_one_kind_is_not_shared`, `all_kinds`, `kinds_of`
- [[cl-index]] — from `matches`, `nearest`, `search`, `search_tiered`
- [[Search Module]] — from `tier`
- [[Query Module (api)]] — from `search`
- [[Query Module]] — from `Answer`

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

The inline tests of `crates/cl-index/src/search.rs` hold the order of hits. Title matches come before body matches. A note titled like the query comes first, however the query is cased, spaced or ended with `.md`. Notes whose titles hold all the words come before text-only matches. A small word such as "of" does not make a hit by itself, unless the query is only small words. An exact symbol name or file path keeps its place, and a path typed with its extension and other case counts as tier 1. A title with letters SQLite does not fold is still found among many title matches. A one-letter query reads no more rows than its limits allow. Empty or punctuation-only queries find nothing, and user input is never read as full-text syntax.

The API test in `crates/cl-server/tests/api/agents.rs` saves an explanation through the routes and then searches for a word only the new text holds. The note is among the hits at once, identified by its `key`. It checks the key only, not the score, tier or snippet.

The other listed tests build real fixture repositories (the embedding job, the agent briefing, contracts, coverage, decisions and submissions). They fill the index through an update and check no field of `Hit`.

Left unprotected: the exact bonus of 1000 per tier, the cap of 20 exact titles, and a snippet's wording.

## Gotchas

- `score` is only comparable within one kind and one search. A tier bonus and then a rank-fusion value replace the BM25 number, so never compare scores across searches.
- `snippet` can be empty. `search_with` fills it from the opening of the document.
- A title or query is compared without case, blanks and a trailing `.md`, but a symbol or file key is compared as typed, in lower case.

## See also

- [[_index]]
- [[Search Module]]
