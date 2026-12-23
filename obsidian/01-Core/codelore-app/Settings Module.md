---
tags: [core, codelore-app, module]
---

# Settings Module

> What the Settings page is made of, apart from how it is drawn: its categories, the fields a user types into, and the news shown beside one.

## What it does

This module holds the data side of the Settings page of the CodeLore app, with no UI. It names the seven categories of settings ([[Category]]), the thirteen fields a user types into ([[FieldId]]), and the news shown beside a setting (`Note`). The Settings Pages Module builds a category's page from these, and the Settings View Module draws it.

## Source

- `crates/codelore-app/src/settings.rs` — module `codelore_app::settings`

## How it works

`Note` has three states. `Working` means the change is on its way to the backend. `Saved` means it went through. `Error` carries the reason the change was refused. A `Field`, `Select` or `Secret` [[Block]] can carry a `Note`, and the view draws it beside the setting.

A [[FieldId]] tells where its value lives, whether it is a secret, and what an empty input shows. A [[Category]] gives the label, the icon and the slug for a startup argument.

## Items

- [[Category]] — A group of settings, with a page of its own.
- [[FieldId]] — A setting the user types: each has one text input, which lives as long as the app does.
- `pub enum Note` — news about one setting, shown beside it.

## Used by

- [[Controls Module]] — from `secret_control`, `under`
- [[Settings Pages Module]] — from `Fixture`, `Model`
- [[Doc Module]] — from `with_state`
- [[Settings View Module]] — from `State`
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

The tests check the tables that the Settings page is built from.

- The categories are the seven, with these labels and in this order. The order is the order of the list on the page, so a reorder fails a test.
- A slug names one category and round-trips. Case and surrounding spaces are ignored. An empty slug, an unknown one, and the old `ai` slug of the page CodeLore once had all open the first category, so an old startup argument still lands on a real page.
- Each category has an icon of its own.
- Every field has a placeholder. A field with a place in the backend's settings has a place no other field shares, so two inputs never save into one setting. Only the remote address and token live in the app. The secrets are exactly the keys and the token, and every secret the backend keeps is an `api_key`.

Not protected: `Note`, which has no logic. The tests do not check that a page builds each category or field, that placeholders show sensible addresses, or that a secret is hidden when drawn. These live in the pages and view modules. A new field that is added to `ALL` but not to `secret` would pass unless it is a key the test names.

## Gotchas

- Nothing here draws. Changing how a setting looks happens in the pages and view modules, not here.
- A category or field added here is not shown until a page builds it.
- `Category::from_slug` never fails: an empty or unknown slug opens the first category, Appearance.

## See also

- [[_index]]
- [[codelore-app]]
