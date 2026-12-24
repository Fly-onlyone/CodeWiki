---
tags: [core, codelore-app, module]
---

# Embedder Module

> The Search category's embedder: the servers, their models and what each needs to run.

## What it does

This module builds the Embedder card of the Search category in the settings. An embedder turns text into vectors so CodeLore can find notes and symbols by meaning. The card lets the user pick a server (LM Studio, Ollama, llama.cpp, Lemonade, mistral.rs, an OpenAI-compatible one, word forms, or none), set its address and key, choose a model, test it and start a sync.

## Source

- `crates/codelore-app/src/settings_pages/embedder.rs` — module `codelore_app::settings_pages::embedder`

## How it works

`search` is the entry point. Without settings from the backend it falls back to `without_settings`. Otherwise it puts a provider chooser first, then `server_rows`, then what is in use (`in_use`), a note that new vectors are built at the next Sync, the Test and Sync now buttons, the test result (`tested`), and the embedding job from [[Backend Page Module]] when it is running or belongs to the model in use.

`server_rows` picks address and key fields by provider and adds `model_rows` and a one-line hint from `serve_help` on how to start the server. Word forms and none give no rows. When a server has a key row, a line says the key is stored encrypted.

`model_rows` shows a dropdown of the models the server listed, embedding models first. When the server listed none, it shows a typed field and, if the server was unreachable, a warning that CodeLore retries by itself. A Refresh button always follows. A list read for another server is ignored, so a stale list never shows after a switch.

`lists` checks whether the chosen model is among the listed ones.

Three functions name a server, each in its own way. `embedder_name` is the chooser's label, with a long name such as "Llama / llama.cpp". The address and key rows say "Llama", after Llama for Windows. `server_label` is for messages: it names llama.cpp as the backend's own messages do, and is used in the warning that a server does not list the chosen model.

## Items

- `pub(super) fn embedder_name(provider: &str) -> &str` — internal function, returns `&str`; called by `search`.
- `pub(super) fn in_use(settings: &Value, section: &str, nothing: &str) -> Block` — what the settings of `section` select, or why they select nothing usable.
- `pub(super) fn tested(test: &Tested) -> Option<Block>` — the line a test left, when one ran.
- `pub(super) fn search(model: &Model) -> Vec<Block>` — internal function, returns `Vec<Block>`; called by `page`.
- `pub(super) fn server_rows(model: &Model, settings: &Value, provider: &str) -> Vec<Block>` — the address and key rows of a server, then its model, then how to start it. Nothing for the word-form embedder and for none.
- `pub(super) fn model_rows(model: &Model, settings: &Value) -> Vec<Block>` — the model of the chosen server: a choice from the list the server gave, or a typed name when it gave none, and a button to ask again.
- `pub(super) fn lists(models: &[Value], provider: &str, chosen: &str) -> bool` — whether the models a server listed hold `chosen`. Ollama takes a name without a tag as its `latest`: "The tag is optional and, if not provided, will default to latest" (https://github.com/ollama/ollama/blob/main/docs/api.md).
- `pub(crate) fn server_label(provider: &str) -> &str` — how a message names the server of `provider`, as the backend's messages do. Only the address and key rows say "Llama", after Llama for Windows.
- `pub(super) fn serve_help(provider: &str) -> Option<Vec<Span>>` — internal function, returns `Option<Vec<Span>>`; called by `server_rows`.

## Depends on

- [[Settings Pages Module]] — uses `Model`, `Tested`, `card`, `entry`
- [[Doc Module]] — uses `Choice`, `code`, `disabled`, `new`
- [[Backend Page Module]] — uses `belongs_to`, `job`, `job_runs`
- [[Block]] — uses `Block`
- [[Span]] — uses `Span`
- [[FieldId]] — uses `FieldId`

## Used by

- [[codelore-app]] — from `probe_embed_models`
- [[Settings Pages Module]] — from `page`
- [[Backend Page Module]] — from `belongs_to`

## Tested by

- `crates/codelore-app/src/settings_pages/tests/backend.rs`
- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app settings_pages::tests::backend::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The tests build the Search page from made-up backend answers.

- Every provider can be chosen. Each server shows only its own address and key rows, and word forms and none show no server rows.
- The start hints for llama.cpp, mistral.rs and Ollama keep their commands, set as code. The mistral.rs command keeps `--host 127.0.0.1`.
- The key-storage line shows for a server with a key and not for one without.
- A listed server offers a choice. With no list, or a list of another server, the model is typed.
- An unreachable server says why and that CodeLore tries again.
- A chosen model that is not listed stays chosen and is warned about. Ollama's `latest` tag counts as listed.
- A value set by an environment variable is locked and names the variable.
- Test cannot be pressed while a test runs.
- A choice sent to the backend never uses `typeahead`.

Unchecked: the words for an embedder that is off, the color of a failed test, and what `probe_embed_models` does in the app to fetch a list.

## Gotchas

- Ollama accepts a model name without a tag as its latest tag, so `lists` also matches the name with `:latest` added. Other servers need an exact match.
- If the chosen model is not in the server's list, it is still offered at the top of the dropdown, with a warning that the server does not list it. llama.cpp and mistral.rs would embed with the model they hold under the chosen name.
- A key is stored encrypted for the Windows user and is never shown again. The line saying so appears only for servers that have a key row (not for Ollama or mistral.rs).
- A new embedder takes effect for search at once. Stored vectors are rebuilt at the next Sync, and search is full-text only until then.
- The hint for mistral.rs starts the server with `--host 127.0.0.1`. Its default, `0.0.0.0`, would expose a server without authentication to the network and bring up a Windows Firewall prompt. Keep that flag in any new help text.
- The model select keeps `typeahead` off, since a choice goes to the backend.
- The same server has three names on screen: "Llama / llama.cpp" in the chooser, "Llama" on the address and key rows, and "llama.cpp" in messages (`server_label`). Keep them in step with the backend's wording when you add a server.

## See also

- [[_index]]
- [[codelore-app]]
