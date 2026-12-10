---
tags: [core, cw-wiki]
---

# Run

> One pass that brings the stored vectors of some kinds in line with their documents, a batch at a time.

## What it does

Embedding a repository with a neural model takes minutes, and a user may stop it or the model server may fail. `Run` is one pass that makes the stored vectors match the documents, in batches. It stores each batch as soon as it is made, so a stopped run keeps its work and the next run goes on where it stopped. A document whose vector is already stored is not embedded again.

The caller drives the loop: plan, then take a batch, embed it, store it, and finish. That lets the server embed without holding the index lock, and take the lock only for the short `store` call.

## Source

- `crates/cw-wiki/src/semantic.rs` — definition of `Run`

## How it works

`plan` asks the index for the stored vector hashes of the kinds. For each document it hashes the embedder name plus the document text. If the stored hash differs, the document is added to the pending list. Vectors of documents that no longer exist are pruned. For each kind, `WAITING` is set to 1 when any of its documents is pending. When a kind has vectors from another embedder and work is pending, the key that names the embedder is set to a marker meaning mixed. This way a run cut short is never taken as current for either embedder.

`next` returns the texts of the next batch, sized by the embedder. `store` checks that the number of vectors equals the batch size, writes them as rows, and moves the cursor. `finish` does nothing until every document is done. Then it records the embedder name and clears `WAITING` for each kind.

## Items

Declared as `pub struct Run`.

Members:

- `plan` — compare the stored vectors with `documents`, drop the vectors of removed documents, and note which documents must be embedded.
- `pub fn progress(&self) -> Progress` — public method, returns `Progress`.
- `pub fn is_done(&self) -> bool` — whether every document has its vector.
- `pub fn next(&self) -> Vec<String>` — the texts to embed next; empty when the run is done.
- `pub fn store(&mut self, index: &mut Index, vectors: Vec<Vec<f32>>) -> Result<()>` — store the vectors of the texts `Run::next` gave, in their order.
- `pub fn finish(&self, index: &Index) -> Result<()>` — record that every vector of the kinds comes from this run's embedder. Does nothing while documents still wait.

## Depends on

- [[Semantic Module]] — uses `MADE_BY`, `MIXED`, `Pending`, `Progress`
- [[cw-index]] — uses `prune_vectors`, `upsert_vectors`, `vector_hashes`
- [[Index]] — uses `Index`, `meta`, `set_meta`
- [[Error Module]] — uses `Result`
- [[Hash Module]] — uses `sha256_hex`
- [[Vectors Module]] — uses `VectorRow`
- [[Error]] — uses `invalid`
- [[Embedder]] — uses `Embedder`

## Used by

- [[Semantic Module]] — from `embed_documents_with`, `set_inline_budget`
- [[Embed Job Module]] — from `embed_repo`

## Tested by

13 tests inline in `crates/cw-wiki/src/semantic.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-wiki --lib semantic::
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

Inline tests in `semantic.rs` hold the promises of a run:

- only new and changed documents are embedded again;
- a run that is stopped goes on where it stopped;
- a stopped switch from one embedder to another never counts as current, and vectors of an earlier embedder are not compared;
- an update with the same embedder keeps search working meanwhile;
- a budget that ran out leaves the rest waiting;
- a run refuses vectors whose number does not match its batch, and stores nothing;
- an index from before the embedder was recorded still matches.

The server tests drive it as a background job: one job runs at a time and cancel stops it, a job whose embedder fails says why and can be started again, an update leaves the embedding to a job for every repository, and a job that starts behind tries once. They use stand-in embedders (a held one, a failing one, one that is down and then up) and no real model.

Unprotected: the full loop against a real neural model, a crash between `store` and `finish`, and `plan` pruning the vectors of removed documents are not asserted on their own in the job tests. The wording of the progress numbers is not checked here. The search ordering that changed in the same file (a note titled like the query stays on top) belongs to the search function, not to `Run`, and no test of a run touches it.

## Gotchas

- `store` must get the vectors of exactly the texts `next` returned, in order. A wrong count is an invalid error and nothing is stored.
- The hash includes the embedder name, so a new embedder re-embeds everything, while the same one embeds only new or changed documents.
- Skipping `finish` leaves the kind marked as waiting. This is the intended sign for a stopped run, and `behind` then reports it.
- `plan` writes to the index (prune and meta), before any embedding happens.

## See also

- [[_index]]
- [[Semantic Module]]
