---
tags: [core, cl-embed]
---

# Server

> A server that speaks the OpenAI embeddings API.

## What it does

`Server` names which OpenAI-compatible server an [[OpenAiEmbedder]] talks to: OpenAI, LM Studio, llama.cpp, Lemonade or mistral.rs. Each value carries the small facts that differ between them: its id, its label in error messages, the setting names for its address and token, and its default address.

## Source

- `crates/cl-embed/src/lib.rs` — definition of `Server`

## How it works

The methods are plain lookups. `id` is the text of the `CODELORE_EMBED` choice and the start of a vector's name. `label` is how errors name it. `url_env` and `key_env` give the setting names (mistral.rs has no token setting). `address` reads the address from those settings and falls back to `default_url`, and also reads the token. Defaults are the OpenAI API for OpenAI, port 1234 for LM Studio and mistral.rs, 9931 for llama.cpp and 13305 for Lemonade. [[List Module (cl-embed)]] also uses `Server` to pick which models endpoint and parser to use.

## Items

Declared as `pub enum Server`.

Members:

- `pub fn id(self) -> &'static str` — the provider id: what `CODELORE_EMBED` says and a vector's name starts with.
- `pub fn label(self) -> &'static str` — how an error names the server.
- `pub fn url_env(self) -> &'static str` — the setting that holds the server's address.
- `pub fn key_env(self) -> Option<&'static str>` — the setting that holds the server's API token, when it has one.
- `fn address(self, lookup: &impl Fn(&str) -> Option<String>) -> (String, Option<String>)` — the address and API token set for this server, the address falling back to the default.
- `fn default_url(self) -> &'static str` — the address a server listens on when nothing else is set.

## Depends on

- [[Settings Module (cl-core)]] — uses `LEMONADE_KEY`, `LEMONADE_URL`, `LLAMACPP_KEY`, `LLAMACPP_URL`

## Used by

- [[OpenAiEmbedder]] — from `OpenAiEmbedder`, `check_listed`, `name`, `new`
- [[cl-embed]] — from `a_server_that_does_not_list_the_model_is_not_asked_for_vectors`, `each_local_server_gets_its_path_and_a_token_only_when_one_is_set`, `from_config`, `local_server`
- [[List Module (cl-embed)]] — from `list_models`, `listed_by`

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

The tests hold what each value changes in practice. Each local server gets its own request path and a token only when its key setting has one. The names `id` gives show up in vector names such as `lmstudio:m` and `openai:m`. `label` shows up in errors: a server that does not answer is named, and so is a server that does not list the chosen model. Default addresses for LM Studio and llama.cpp are checked, and a Lemonade address and token from settings are read back.

What they leave unprotected: the default addresses of OpenAI, Lemonade and mistral.rs and the setting names `url_env` and `key_env` are not checked one by one, so a typo in a setting name would pass unless a test sets that exact name. `crates/cl-server/tests/embed_job.rs` does not use this type.

## Gotchas

- LM Studio and mistral.rs share the same default address, so only one can run on it at a time.
- Only OpenAI and Ollama have a default model in `from_config` (`text-embedding-3-small` and `embeddinggemma`). The four local servers have none, because it depends on what the user loaded; choosing one without a model is an error that says to choose one.
- The `OpenAi` value also stands for any service whose address ends in `/v1`. Its URLs are built differently from the local servers, which use a root plus `/v1`.

## See also

- [[_index]]
- [[cl-embed]]
