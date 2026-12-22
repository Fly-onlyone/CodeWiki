---
tags: [core, cl-wiki, module]
---

# Semantic Module

> Semantic search: embeds search documents and blends vector matches with full-text matches.

## What it does

Adds meaning-based search on top of full-text search. An embedder turns a document into a vector of numbers. A query is turned into a vector too, and the closest document vectors are found. This finds documents that use other forms of the typed words, or, with a neural model, other words for the same idea. The module keeps the vectors in the index up to date, and merges vector hits with full-text hits when a user searches. It is used by the server, the CLI and the index jobs.

## Source

- `crates/cl-wiki/src/semantic.rs` — module `cl_wiki::semantic`

## How it works

A process-wide [[Slot]] holds the embedder. Programs call `configure` at start, and the backend calls it again when settings change. `embedder` returns the current one, or `None` when semantic search is off.

[[Run]] updates vectors. `embed_documents_with` plans a run, embeds and stores batch by batch, and asks `on_batch` whether to go on. `refresh` does this with the process embedder inside the time budget of `set_inline_budget`; what is left waits, and `behind` reports that. Two meta keys per kind record the state: `MADE_BY` names the embedder that made the vectors, `WAITING` is 1 while documents still need one.

`refresh_one` updates the vector of one changed document. It adds it only when the same embedder made the others of its kind, and otherwise marks the kind as waiting. When the kind already waits, it runs the whole kind within the budget. When embedding fails, the kind waits too.

`search_with` builds a `QueryVector` when it has an embedder. The query is embedded once, and only for kinds whose vectors that embedder made. If none qualifies, or embedding fails, the search is full-text alone.

`ranked` works on one kind. It sets aside the pinned full-text hits, which answer the query by name. The other full-text hits and the vector hits are merged with reciprocal rank fusion: each hit scores 1 divided by 60 plus its rank, and scores add up when a hit is in both lists. Vector hits below 0.18 similarity are dropped.

A search of one kind lists the pinned hits, then the fused list. A search of every kind ranks each kind by itself, puts the pinned hits first, and lets `shared` deal out the remaining places: of every five, two to notes, two to symbols, one to files.

## Items

- `fn built(embedder: Result<Option<Box<dyn Embedder>>>) -> Option<Arc<dyn Embedder>>` — an embedder, or the fact that semantic search is off. A bad setting is reported once and turns semantic search off rather than failing every index update.
- [[Slot]] — the place that holds the embedder in use.
- `pub fn embedder() -> Option<Arc<dyn Embedder>>` — the embedder this process uses; `None` when semantic search is off.
- `pub fn configure(resolved: &Resolved)` — use the embedder the settings in effect name. The programs call this at their start, and the backend again when the settings change, so no restart is needed.
- `fn text_of(document: &Document) -> String` — private function, returns `String`; called by `Run::plan`, `embed_one`.
- `fn hash_of(model: &str, text: &str) -> String` — the hash a vector carries: of the text and of the embedder it came from.
- `fn made_by(index: &Index, kind: &str, name: &str) -> bool` — whether the vectors of `kind` can be compared with a query that the embedder `name` made. Vectors of an embedder chosen earlier stay in the index until the next update; compared with another embedder's query they would give scores that mean nothing. An index written before the embedder was recorded counts as current.
- `pub fn behind(index: &Index, name: &str, kinds: &[&str]) -> Result<bool>` — whether documents of `kinds` still wait for a vector of the embedder `name`: another embedder made the stored ones, or a run was cut short. The backend embeds such an index in the background.
- `pub struct Progress` — how far a run is.
- [[Run]] — one pass that brings the stored vectors of some kinds in line with their documents, a batch at a time.
- `embed_documents_with` — bring the stored vectors of `kinds` in line with `documents`: embed new and changed documents, drop vectors of removed ones. After each batch `on_batch` hears how far the run is and may stop it; what is stored stays, and the next run embeds the rest. Returns where the run ended.
- `embed_documents` — `embed_documents_with` to the end. Returns how many documents were embedded.
- `pub fn set_inline_budget(budget: Option<Duration>)` — let `refresh` embed for about `budget` and leave the rest waiting (`behind` then says so); `None` takes the limit away. The backend sets this: an update holds its lock and its client's patience while it embeds, and a first embedding with a neural model takes minutes. The embedder that needs no model is through thousands of documents within any budget, so for it nothing changes. A program that sets nothing embeds everything where it stands. It is time and not a count of documents, because a document takes one model a hundred times as long as another.
- `pub fn refresh(index: &mut Index, kinds: &[&str], documents: &[Document])` — `embed_documents_with` with the process embedder, within the inline budget. A failing embedder (for example an unreachable Ollama) is reported and leaves full-text search working.
- `pub fn refresh_one(index: &mut Index, document: &Document)` — `refresh` for one document that changed and is in the index already. Its vector joins the others only when the same embedder made them; otherwise the kind is marked as waiting (`behind`) and a whole run, the background job's or a sync's, embeds it. When the embedder fails the kind waits too, and the next document that is refreshed takes along what waits.
- `struct QueryVector` — the text of a search as a vector, with the kinds of document whose stored vectors it can be compared with: those the same embedder made.
- `ranked` — the hits of `kind` for `text`: full-text matches, merged with the vector matches by reciprocal rank fusion when the search has a `query` vector.
- `fn shared(mut lists: Vec<(&str, VecDeque<Hit>)>, places: usize) -> Vec<Hit>` — up to `places` hits taken from the lists of the kinds in the order of `ROUND`, each list from its best hit on. A kind whose list is used up is passed over, so the others take its places.
- `search_with` — search with full-text and vector matches merged by reciprocal rank fusion. Without an embedder this is plain full-text search. A search of one `kind` lists the best hits of that kind. A search of every kind ranks each kind by itself and shares the places between them (see `ROUND`): a short document, such as a symbol, outscores a long note on the same words and the same meaning, so one ranking of all kinds would list symbols alone wherever many of them match. The hits that answer the query by name come first in both. A score compares hits of one kind only.
- `pub fn search(index: &Index, text: &str, kind: Option<&str>, limit: usize) -> Result<Vec<Hit>>` — `search_with` using the process embedder.

And 15 more items.

## Depends on

- [[cl-index]] — uses `document_opening`, `documents`, `replace_documents`, `search_tiered`
- [[Run]] — uses `finish`, `is_done`, `plan`, `progress`
- [[Index]] — uses `Index`, `meta`, `open_in_memory`, `set_meta`
- [[LocalEmbedder]] — uses `LocalEmbedder`, `default`, `embed_one`
- [[Slot]] — uses `Slot`, `configure`, `new`
- [[Resolved]] — uses `Resolved`, `from_parts`
- [[Error Module]] — uses `Result`
- [[Hash Module]] — uses `sha256_hex`

## Used by

- [[Run]] — from `Run`, `finish`, `plan`, `progress`
- [[cl-server]] — from `no_model_server`, `serve`, `waits`
- [[Embed Job Module]] — from `after_update`, `embed_repo`, `resume`
- [[Service Module]] — from `index_note`, `index_notes`, `reindex`
- [[Slot]] — from `configure`, `get`
- [[cl-wiki]] — from `no_model_server`
- [[Query Module (api)]] — from `search`
- [[Commands Module (codelore)]] — from `run`

## Tested by

20 tests inline in `crates/cl-wiki/src/semantic.rs`.

- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-wiki --lib semantic::tests::
cargo test -p cl-server --test embed_job
```

## What the tests protect

The tests in `crates/cl-wiki/src/semantic/tests.rs` hold the promises of the vector index. Only new and changed documents are embedded again, and removed ones lose their vector. Vectors find word forms that full-text search misses, and a hit found by both sides ranks first. A note titled like the query stays above vector matches and appears once. Vectors made by an earlier embedder are never compared with a query from another one. A stopped run leaves the rest waiting and goes on where it stopped. A run refuses vectors that do not match its batch. Refreshing one document joins only vectors of the same embedder, and a document the embedder failed on is embedded with the next one. A search embeds its text once for all kinds, as a query. The slot takes another embedder while the old one is in use, and a bad setting turns search off. The sharing of places is tested with and without vectors.

The server tests in `crates/cl-server/tests/embed_job.rs` drive embedding through a backend with stand-in embedders: a background job covers every repository, one job runs at a time and can be cancelled, a failing embedder says why and can be retried, a backend starting behind tries once, and a note written while the job embeds gets the vector of its new text.

Left unprotected: a real neural model, and the exact 0.18 cut-off and fusion constant.

## Gotchas

- A bad embedder setting turns semantic search off with one warning. It does not fail index updates. A failing embedder in `refresh` is logged and full-text search keeps working.
- Vectors from an earlier embedder are never compared with a query from another. A run cut short stays "behind".
- An index written before the embedder name was recorded counts as current for search. `refresh_one` is stricter: with no recorded name it only marks the kind as waiting.
- The inline budget is time, not a count. At least one batch is always embedded, even with a zero budget.
- A program that never sets a budget embeds everything where it stands.
- Pinned hits are put in front after the fusion, so a vector match can never rank above a note whose title or name is the query.

## See also

- [[_index]]
- [[cl-wiki]]
