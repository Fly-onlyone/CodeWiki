---
tags: [core, cl-embed]
---

# LocalEmbedder

> The word-form embedder: signed feature hashing, no model and no network.

## What it does

`LocalEmbedder` is the default embedder. It needs no model file, no download and no network, so semantic search works on a fresh install. It turns text into a vector of 384 numbers by hashing word forms. Texts that share words, word stems or identifier parts get close vectors. It does not know that two different words mean the same; a neural model served by Ollama or another server does.

## Source

- `crates/cl-embed/src/lib.rs` — definition of `LocalEmbedder`

## How it works

`embed_one` does this:

1. `words` splits the text into lowercase words, breaking identifiers at underscores and camel-case humps.
2. Common words such as "the" are dropped.
3. Each word is counted. Its weight is 1 plus the natural log of its count, so a word said ten times is not ten times as important.
4. For each word, the stem goes into a slot picked by a hash. For words longer than 3 characters, each trigram of letters goes in too, at 0.35 of the weight.
5. Each pair of neighbouring stems goes in at 0.6.
6. The result is scaled to unit length.

The hash gives both the slot and a plus or minus sign, taken from different bits, so collisions cancel as often as they add. A different salt per feature kind keeps words, trigrams and pairs apart. `embed` simply calls `embed_one` for each text and never fails.

## Items

Declared as `pub struct LocalEmbedder`.

Members:

- `fn default() -> Self` — public method, returns `Self`; called by `from_config`.
- `pub fn embed_one(&self, text: &str) -> Vec<f32>` — public method, returns `Vec<f32>`; called by `LocalEmbedder::embed`.
- `fn name(&self) -> String` — public method, returns `String`.
- `fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>` — public method, returns `Result<Vec<Vec<f32>>>`.

And 1 more private item with no comment.

## Depends on

- [[cl-embed]] — uses `STOP_WORDS`, `hash`, `normalize`, `stem`
- [[Error Module]] — uses `Result`
- [[Embedder]] — uses `Embedder`

## Used by

- [[Semantic Module]] — from `Counting`, `Instructed`, `OneByOne`, `Renamed`
- [[cl-server]] — from `StandIn`, `held`, `held_for_a_note`, `stand_in`
- [[cl-embed]] — from `a_probe_embeds_one_word_and_reports_the_vector_length`, `from_config`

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

The inline tests hold the promises that stored vectors depend on. A vector has the full length and unit length. The same text always gives the same vector. Empty text gives a zero vector. The name stays `local-hash-v1:384`. Word splitting breaks identifiers at underscores and camel-case humps, and stemming makes `computes`, `computed` and `computing` meet. Related texts score clearly above unrelated ones, and stem variants share trigrams.

The wire tests use the local embedder for one thing: its probe needs no server and returns the vector length of `embed_one`. `crates/cl-server/tests/embed_job.rs` uses it as the engine of its stand-in embedders, under another name, so a background embedding job can be run, held, cancelled, restarted and raced against a note write without a model server. Those tests do not judge the local embedder's quality.

What they leave unprotected: the exact weights (1 plus the log of the count, 0.35 for trigrams, 0.6 for pairs), the hash values themselves, and the stop word list. A change to any of these keeps every test green if the scores stay inside the loose thresholds, yet it would make old stored vectors wrong without the name changing. No test compares against a fixed vector.

## Gotchas

- The hash is FNV-1a with fixed salts, and `name` is `local-hash-v1:384`. Stored vectors depend on this exact recipe. If the recipe or size changes, the name must change too, so old vectors are rebuilt.
- Empty text, or text with only stop words, gives a zero vector. It scores 0 against everything.
- The stemmer is crude on purpose; it only has to be consistent.
- It matches form, not meaning: "car" and "automobile" are unrelated to it.

## See also

- [[_index]]
- [[cl-embed]]
