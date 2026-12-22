---
tags: [core, cl-index, module]
---

# Search Module

> Full-text search over notes, symbols and files (SQLite FTS5, BM25).

## What it does

This module is keyword search over everything CodeLore indexes: wiki notes, symbols and files. It stores [[Document]] rows in a SQLite FTS5 table and ranks matches with BM25. The query box, the answer tool and the API use it. Semantic (meaning-based) search lives apart, in [[Vectors Module]]; both return the same `Hit` type, so callers can mix them.

## Source

- `crates/cl-index/src/search.rs` — module `cl_index::search`

## How it works

`search_tiered` first runs `fts_query` on the user's text. That function splits the text on anything that is not a letter, digit or underscore. It wraps each word in quotes, adds a star so it matches as a prefix, and joins the words with OR. If no word is left it returns nothing, and the search returns an empty list at once.

Then it runs up to three SQL queries through `matches`, each with its own limit: the words anywhere in a document, all the words in the title, and the titles whose length equals the query's (or that length plus `.md`). The last one, bounded by `EXACT_TITLES`, makes sure a note titled exactly like the query is read even when many other titles match the same words. Results are merged without duplicates. The score is the negated BM25 value, so higher is better; a title match weighs five times a body match. The snippet comes from the body column, about 24 tokens long.

A `Probe` then puts each hit in a tier. Tier 0 is a note titled like the query (case, blanks and a trailing `.md` ignored). Tier 1 is a symbol or file whose name or path equals the query. Tier 2 is a note whose title starts with the query or holds all its words. Everything else is tier 3. Each tier adds `TIER_BONUS` to the score, so the final sort is by tier, then score, then key. `search` is `search_tiered` without the tier numbers. A caller that merges other matches in keeps tiers below `PINNED_TIERS` on top.

`replace_documents` and `documents` write and read the rows. See [[Document]].

## Items

- [[Document]] — one searchable unit.
- [[Hit]] — struct
- `const STOP_WORDS: [&str; 19]` — words that carry no meaning of their own. With the OR in `fts_query`, a query like "Tests of" would list every note that merely holds "of".
- `fn query_words(text: &str) -> Vec<String>` — the words of a query without the stop words; a query made only of stop words keeps them all, so a search for "of" still finds something.
- `fn fts_query(text: &str) -> Option<String>` — turn free text into an FTS5 query: each word becomes a quoted prefix term, joined with OR so partial matches still rank. Quoting keeps user input from being read as FTS5 syntax.
- `fn words(text: &str) -> Vec<String>` — the words of a text as the full-text index reads them, in lower case.
- `fn normalized(text: &str) -> String` — A title or query compared without case, surrounding blanks and a trailing `.md`.
- `const TIER_BONUS: f64` — bonus added to the score of a hit per rank step above the plain text match.
- `const EXACT_TITLES: usize` — how many titles of the query's length one search reads to find the exact one; a handful of notes at most share a title.
- `pub const PINNED_TIERS: u8` — the tiers below this one (0 and 1) answer a query by name; a merge with other matches keeps them on top.
- `struct Probe<'a>` — the query as the tiers read it.

## Depends on

- [[Hit]] — uses `Hit`

## Used by

- [[cl-index]] — from `matches`, `search_tiered`
- [[Semantic Module]] — from `ranked`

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

Inline tests run real searches on an in-memory index. They hold these promises:

- A title match ranks above a body match, with a higher score.
- The `kind` filter works, a word prefix matches, and `sha256` finds `sha256_hex`.
- Hostile input is safe: a lone quote and an empty text give no hits, and `vault AND (` is read as words, not as syntax. Queries with only punctuation find nothing.
- A stop word alone makes no hit ("Tests of" does not list a note that merely holds "of"), but a query made only of stop words still finds something.
- A note titled like the query comes first, whatever the case or spacing of the query and with or without `.md`, even with a limit of one.
- Notes whose titles hold the query's words come before matches in text only.
- An exact symbol name or file path keeps its place at the top, and a path typed with its extension counts as exact.
- A title with non-ASCII letters is still found among many other title matches.
- A one-letter query reads only as many rows as the limits allow.
- `documents` gives back only the kinds asked for, and replacing one kind leaves the others.

The API test in `crates/cl-server/tests/api/agents.rs` saves an explanation through the routes, then searches for a word only the new text holds, and finds the note at once. The embedding job tests and the other wiki tests (briefings, contracts, coverage, decisions, submissions) fill the index through an update and check no ranking.

Left unprotected: the snippet text, the exact weight of five and of `TIER_BONUS` (only the order is checked), and very long queries.

## Gotchas

- Quoting every word is what keeps input like `vault AND (` or a lone quote from being read as FTS5 syntax. Do not pass raw text to MATCH.
- Words are joined with OR, so a long question matches many documents. Ranking, not filtering, decides what comes first. Stop words such as "of" are dropped first, unless the query holds nothing else.
- Underscores count as word characters, so `sha256_hex` is one term and `sha256` still finds it by prefix.
- A hit from semantic search has an empty snippet. Use `document_opening` to fill it.
- Each of the three queries reads at most its own limit of rows. A search for a title that is not among the best rows of the first two relies on the third, so keep `EXACT_TITLES` in mind before widening any of them.

## See also

- [[_index]]
- [[cl-index]]
