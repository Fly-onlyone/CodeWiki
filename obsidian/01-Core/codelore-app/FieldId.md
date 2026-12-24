---
tags: [core, codelore-app]
---

# FieldId

> A setting the user types: each has one text input, which lives as long as the app does.

## What it does

`FieldId` names one setting that the user types. There are 13: the OpenAI key and base URL, the Ollama host, the URL and key of LM Studio, llama.cpp and Lemonade, the Mistral.rs URL, the embedding model, and the address and token of a remote backend. Each has one text input, kept as long as the app lives. The id ties a `Field` or `Secret` [[Block]] on the page to that input.

## Source

- `crates/codelore-app/src/settings.rs` — definition of `FieldId`

## How it works

`place` says where the setting is kept: a section and field name in the backend's `GET /v1/settings` answer, such as `openai` and `api_key`. For the remote address and token it returns `None`, because the app keeps those two itself.

`secret` marks the five fields whose text is hidden and never shown again once saved: the four keys and the remote token. `placeholder` is the hint an empty input shows, such as a local server's default address. `ALL` lists every id so the app can build all inputs at start and commit them.

## Items

Declared as `pub enum FieldId`.

Members:

- `pub const ALL: [Self; 13]` — public constant; used by `AppView::commit_settings_fields`, `AppView::take_settings`, `State::new`.
- `pub fn place(self) -> Option<(&'static str, &'static str)>` — where the backend keeps the setting: its section and field in `GET /v1/settings`. `None` for the two the app keeps itself, the address and token of a backend on another machine.
- `pub fn secret(self) -> bool` — whether what is typed is hidden, and never shown again once saved.
- `pub fn placeholder(self) -> &'static str` — what an empty input shows.

## Used by

- [[codelore-app]] — from `commit_settings_field`, `commit_settings_fields`, `connect_remote`, `forget_saved_note`
- [[Settings Pages Module]] — from `Model`, `entry`, `field`, `secret`
- [[Settings View Module]] — from `State`, `new`
- [[Doc View Module]] — from `Controls`
- [[Controls Module]] — from `secret_control`
- [[Embedder Module]] — from `server_rows`
- [[Action]] — from `Action`
- [[Block]] — from `Block`

## Tested by

4 tests inline in `crates/codelore-app/src/settings.rs`.

- `crates/codelore-app/src/settings_pages/tests/backend.rs`
- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app settings::
cargo test -p codelore-app settings_pages::tests::backend::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

A unit test in `crates/codelore-app/src/settings.rs` walks every id in `ALL`:

- Every field has a non-empty placeholder.
- A field kept by the backend has a `place` that no other field shares, so two inputs never write to the same backend setting.
- Only the remote address and the remote token have no `place`.
- The secrets are exactly the four keys and the remote token, in that order. Every secret that the backend keeps has the field name `api_key`.

`crates/codelore-app/src/settings_pages/tests/backend.rs` checks the fields on the pages built by [[Settings Pages Module]]. A saved key shows its last characters and has no input until the user chooses to replace it. A key that cannot be read says so. Each embedding server shows only its own URL and key inputs and the model input, and the built-in choices show none. A server that lists its models replaces the model input with a select. The Backend page has the address and token inputs, and they are locked when an environment variable names the backend. `crates/codelore-app/src/settings_pages/tests/mod.rs` sets up the pages for these tests.

What they leave unprotected: whether the backend accepts the section and field names. The page tests use settings JSON that the tests write themselves, so a name that the real backend does not know passes. The placeholder texts are not checked for content. No test checks how the screen draws a secret input.

## Gotchas

- Every field kept by the backend must have a place of its own. A test checks that no two share one.
- Every secret kept by the backend must have the field name `api_key`. A test checks that too.
- A new field needs an entry in `ALL`, `place`, `placeholder` and, for a secret, `secret`. `ALL` has a fixed length of 13, so the compiler flags a missing one.
- A remote token is a secret and is kept by the app, not by the backend.

## See also

- [[_index]]
- [[Settings Module]]
