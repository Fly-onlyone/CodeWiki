---
tags: [core, cl-embed]
---

# Embedder

> `Embedder` is the one interface that turns text into number vectors for semantic search.

## What it does

`Embedder` is the one interface that turns text into number vectors for semantic search. The rest of CodeLore holds a `dyn Embedder` and does not care whether the vectors come from the built-in hashing code, Ollama, or an OpenAI-style server. Two texts with close vectors mean similar things, so a search question can find notes and symbols by meaning.

## Source

- `crates/cl-embed/src/lib.rs` — definition of `Embedder`

## How it works

An implementor gives `name` and `embed`. The other methods have defaults. `embed_query` embeds one text and takes the first vector; it returns an error if none comes back. A model that wants a different prefix for queries overrides it ([[OllamaEmbedder]] and [[OpenAiEmbedder]] do). `batch_size` returns the crate's batch constant of 64; callers such as the embed job loop over documents in chunks of that size so they can report progress and stop between calls. `probe` embeds the word "ping" and returns the vector length, which the Settings page uses for its Test button.

The implementors are [[LocalEmbedder]], [[OllamaEmbedder]] and [[OpenAiEmbedder]], plus test doubles.

## Items

Declared as `pub trait Embedder: Send + Sync`.

Required and provided methods:

- `fn name(&self) -> String` — identifier stored with each vector. Vectors from different embedders are never compared, so a change of name re-embeds everything.
- `fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>` — one vector per text, in order. Every vector has the same length.
- `fn embed_query(&self, text: &str) -> Result<Vec<f32>>` — the vector of what a user searches for. Some models put an instruction before a query and none before a document; the others embed both alike, which is the default.
- `fn batch_size(&self) -> usize` — how many documents to hand to one `Embedder::embed` call when many wait. Between two calls a long run reports how far it is and can be stopped, so a slow embedder names a small number.
- `fn probe(&self) -> Result<usize>` — check that the embedder answers: embed one word and return the length of its vector. An error carries the provider's own explanation.

Implemented by [[LocalEmbedder]], [[OllamaEmbedder]], [[OpenAiEmbedder]], `Failing`, `StandIn`, `Counting`, `Instructed`, and `OneByOne`.

## Depends on

- [[cl-embed]] — uses `BATCH`, `PROBE_TEXT`
- [[Error Module]] — uses `Result`
- [[Error]] — uses `invalid`

## Used by

- [[Semantic Module]] — from `built`, `embed_documents`, `embed_documents_with`, `embed_one`
- [[cl-embed]] — from `from_config`, `from_env`, `from_settings`
- [[Embed Job Module]] — from `embed_all`, `embed_repo`, `run`
- [[Slot]] — from `Slot`, `get`
- [[LocalEmbedder]] — from `LocalEmbedder`
- [[OllamaEmbedder]] — from `OllamaEmbedder`
- [[OpenAiEmbedder]] — from `OpenAiEmbedder`
- [[Host]] — from `Host`

## Tested by

10 tests inline in `crates/cl-embed/src/lib.rs`.

- [[Tests of cl-embed]] — `crates/cl-embed/tests/wire.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-embed --lib
cargo test -p cl-embed --test wire
cargo test -p cl-server --test embed_job
```

## What the tests protect

A trait has no behaviour of its own except its defaults, so the tests hold the contract through the implementors.

Unit tests inside `crates/cl-embed/src/lib.rs` check that the built-in vectors are unit length and stable, that related texts score above unrelated ones, that a reply with the wrong number of vectors is rejected, that configuration selects the right embedder (also from the legacy `CODEWIKI_*` names), and that the first call may wait for a model to load.

`crates/cl-embed/tests/wire.rs` runs the Ollama and OpenAI-style embedders against a stand-in TCP server. It checks that a batch is posted and vectors are normalized, that a bearer token is sent and replies are ordered by index, that `probe` embeds one word and reports the vector length, and that a failed probe carries the provider's explanation. It also checks the retry rules for a batch refused as too long.

`crates/cl-server/tests/embed_job.rs` implements the trait itself, with a slow stand-in, an embedder whose server is down, and one that comes up later, and drives the background embedding job with them. It checks that `name` decides which documents still wait, that a `batch_size` of one lets a job be watched and cancelled between batches, that a failing `embed` gives a job error and a job that can be started again, and that a note written while the job runs ends up with the vector of its new text.

Left unprotected: the default `embed_query` (first vector, error when none), the default `batch_size` of 64, and the `Send + Sync` bound.

## Gotchas

- `name` is stored with each vector. Vectors from different names are never compared, so a changed name, including a model change or a prefix rule, makes everything embed again.
- The trait is `Send + Sync`, so an implementor must be safe to share between threads. The HTTP embedders keep their warm-up flag in an atomic for this reason.
- Every vector from one `embed` call must have the same length, and `embed` must return one per text, in order.

## See also

- [[_index]]
- [[cl-embed]]
- [[Implementing Embedder Pattern]]
