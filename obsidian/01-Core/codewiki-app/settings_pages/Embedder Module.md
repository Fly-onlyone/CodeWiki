---
tags: [core, codewiki-app, module]
---

# Embedder Module

> The Search category's embedder: the servers, their models and what each needs to run.

## Source

- `crates/codewiki-app/src/settings_pages/embedder.rs` — module `codewiki_app::settings_pages::embedder`

## How it works

1. `page` in [[Settings Pages Module]] calls `search`. `search` calls `without_settings`, then `provider` (both in [[Settings Pages Module]]), then `server_rows`, then `in_use`, then `text`, then `Press::new` (both in [[Doc Module]]), and 5 more. `server_rows` calls `field`, then `secret` (both in [[Settings Pages Module]]), then `model_rows`, then `serve_help`, then `text` in [[Doc Module]]. `in_use` calls `text`, then `code` (both in [[Doc Module]]).
2. `AppView::probe_embed_models` in [[codewiki-app]] calls `server_label`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn embedder_name(provider: &str) -> &str` — internal function, returns `&str`; called by `search`.
- `pub(super) fn in_use(settings: &Value, section: &str, nothing: &str) -> Block` — what the settings of `section` select, or why they select nothing usable.
- `pub(super) fn tested(test: &Tested) -> Option<Block>` — the line a test left, when one ran.
- `pub(super) fn search(model: &Model) -> Vec<Block>` — internal function, returns `Vec<Block>`; called by `page`.
- `pub(super) fn server_rows(model: &Model, settings: &Value, provider: &str) -> Vec<Block>` — the address and key rows of a server, then its model, then how to start it. Nothing for the word-form embedder and for none.
- `pub(super) fn model_rows(model: &Model, settings: &Value) -> Vec<Block>` — the model of the chosen server: a choice from the list the server gave, or a typed name when it gave none, and a button to ask again.
- `pub(super) fn lists(models: &[Value], provider: &str, chosen: &str) -> bool` — whether the models a server listed hold `chosen`. Ollama takes a name without a tag as its `latest`: "The tag is optional and, if not provided, will default to latest" (https://github.com/ollama/ollama/blob/main/docs/api.md).
- `pub(crate) fn server_label(provider: &str) -> &str` — how the page names the server of `provider`, as its address row does.
- `pub(super) fn serve_help(provider: &str) -> Option<Vec<Span>>` — internal function, returns `Option<Vec<Span>>`; called by `server_rows`.

## Depends on

- [[Settings Pages Module]] — uses `Model`, `Tested`, `card`, `entry`
- [[Doc Module]] — uses `Choice`, `code`, `disabled`, `new`
- [[Backend Page Module]] — uses `belongs_to`, `job`, `job_runs`
- [[Block]] — uses `Block`
- [[Span]] — uses `Span`
- [[FieldId]] — uses `FieldId`

## Used by

- [[codewiki-app]] — from `probe_embed_models`
- [[Settings Pages Module]] — from `page`
- [[Backend Page Module]] — from `belongs_to`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
