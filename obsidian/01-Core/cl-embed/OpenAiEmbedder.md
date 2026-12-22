---
tags: [core, cl-embed]
---

# OpenAiEmbedder

> Any endpoint that speaks the OpenAI embeddings API.

## What it does

`OpenAiEmbedder` gets vectors from any server that takes the OpenAI embeddings request. That covers OpenAI itself, LM Studio, llama.cpp, Lemonade and mistral.rs. Its [[Server]] value says which one, and so which address, token setting and quirks apply. Because many models need a special prefix before queries or documents, it looks up a rule in [[Prefix Module]] by model name.

## Source

- `crates/cl-embed/src/lib.rs` — definition of `OpenAiEmbedder`

## How it works

`embed_within` splits the texts into batches of 64. For each batch:

1. `check_listed` runs, but only for llama.cpp and mistral.rs, and only until the first success.
2. Each text gets the prefix, then is clipped to 8,000 bytes.
3. The batch is posted to `/embeddings` (OpenAI) or `/v1/embeddings` (the others).
4. If the server says the input is too long, the batch is sent again cut to 2,000 characters.
5. If that is refused too, `one_by_one` sends each text alone, and a text refused again is cut to 400 characters.
6. `vectors` checks that the count and lengths match, or turns a refusal into an error.

A successful batch sets the `warm` flag. Before that the timeout is 300 seconds, because a local server loads its model on the first request. After it, the timeout is 120 seconds. `embed_query` uses the query prefix; `embed` and `probe` use the document prefix.

## Items

Declared as `pub struct OpenAiEmbedder`.

Members:

- `pub fn new(server: Server, base_url: &str, api_key: Option<&str>, model: &str) -> Self` — public method, returns `Self`; called by `from_config`, `local_server`.
- `fn timeout(&self) -> Duration` — how long a batch may take: until the first success, long enough for the server to load the model.
- `fn refusal(&self, status: u16, detail: &str) -> Error` — the error for a refused batch. A local server that asks for a token says where to set it.
- `fn check_listed(&self) -> Result<()>` — llama.cpp and mistral.rs embed with the model they hold, whatever model a request names: a model swapped in the server would make vectors under the name of the one chosen here, and two models' vectors would be compared. Until a call succeeds, the server's own list must hold the chosen model. A list that cannot be read is an error too.
- `fn vectors(&self, posted: Posted, count: usize) -> Result<Vec<Vec<f32>>>` — the `count` vectors of an answer, or the error of a refusal.
- `one_by_one` — embed `texts` one per request, each cut to `SHORT_CHARS`, and a text refused alone as too long once more at `TINY_CHARS`. The vectors keep the order of the texts.
- `embed_within` — embed `texts`, each with `prefix` in front.
- `fn name(&self) -> String` — public method, returns `String`; called by `OpenAiEmbedder::embed_query`.
- `fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>` — public method, returns `Result<Vec<Vec<f32>>>`.
- `fn embed_query(&self, text: &str) -> Result<Vec<f32>>` — public method, returns `Result<Vec<f32>>`.
- `fn probe(&self) -> Result<usize>` — public method, returns `Result<usize>`.

And 2 more private items with no comment.

## Depends on

- [[cl-embed]] — uses `BATCH`, `FIRST_LOAD_TIMEOUT`, `PROBE_TEXT`, `PROBE_TIMEOUT`
- [[Server]] — uses `Server`, `id`, `key_env`, `label`
- [[Error]] — uses `Error`, `external`, `invalid`
- [[Prefix Module]] — uses `Rule`, `rule`
- [[Error Module]] — uses `Result`
- [[List Module (cl-embed)]] — uses `listed_by`
- [[Embedder]] — uses `Embedder`

## Used by

- [[cl-embed]] — from `a_batch_refused_as_too_long_is_sent_again_with_shorter_texts`, `a_batch_refused_twice_is_sent_text_by_text`, `a_failed_probe_carries_the_providers_explanation`, `a_known_model_gets_its_prefixes_and_a_name_that_says_so`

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

This is the most tested embedder. The wire tests run it against a stand-in HTTP server and hold these promises:

- OpenAI gets a bearer token and the path `/v1/embeddings`; rows are put back in order by `index`.
- Each local server gets its own path. A token is sent only when one is set, and only mistral.rs gets `truncate_sequence`.
- An address that ends in `/v1` is treated as the server root.
- A refused token on a local server names the setting that holds it.
- A rate limit (429) is not retried, even when the message says exceeded.
- A batch refused as too long is sent again with texts cut to 2,000 characters. A 400 about something else is not retried. A status 500 about length is retried too, as llama-server sends it.
- A batch refused twice is sent text by text, and a text refused alone goes once more at 400 characters with its prefix kept. A text refused even then is an error.
- Known models get their prefixes and a name that says so; unknown models send plain text.
- llama.cpp and mistral.rs read their model list first. A model that is not listed means no embeddings request is sent. The list is read once, not again after a success.

`crates/cl-server/tests/embed_job.rs` does not use this type. It runs the job with stand-in embedders.

What they leave unprotected: the first-call timeout is checked only as a value, never against a slow server. No test has the OpenAI server read a model list. Real servers are not run; all answers are written from documentation.

## Gotchas

- llama.cpp and mistral.rs embed with whatever model they hold, even if the request names another. `check_listed` therefore compares the server's list with the chosen model first; a server that does not list it, or cannot be listed, gives an error. The list is read again only until one call has succeeded.
- mistral.rs gets `truncate_sequence` set in each request.
- A 401 or 403 from a local server says which setting holds its token. For OpenAI the plain refusal is used.
- A "too long" refusal is recognised only for status 400, 413, 422 or 500 with a word such as "context", "too long", "too large", "exceed" or "maximum" in the message. A 429 whose text says "exceeded" is therefore not retried: only those statuses count.
- The last try of a text sent alone is 400 characters, because llama-server must hold a whole input in one physical batch, and 2,000 characters can be more tokens than that.
- The vector name is the provider, the model, and `+id` when a prefix rule applies.

## See also

- [[_index]]
- [[cl-embed]]
