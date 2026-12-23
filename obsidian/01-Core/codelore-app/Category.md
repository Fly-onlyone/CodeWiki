---
tags: [core, codelore-app]
---

# Category

> A group of settings, with a page of its own.

## What it does

`Category` is a group of settings with a page of its own in the app's Settings. There are seven: Appearance, Semantic search, Backend, Repositories, Updates, Keyboard and Diagnostics. The order of `ALL` is the order the list shows. Each category has a label, an icon and a slug.

## Source

- `crates/codelore-app/src/settings.rs` — definition of `Category`

## How it works

`label` and `icon` give what the settings list draws. `slug` is the category's short name in a startup argument of the form `settings:<slug>`. `AppView::open_startup_view` in [[codelore-app]] passes the text after the colon to `from_slug`. `from_slug` trims it, lowercases it and finds the category whose slug matches. The [[Settings Pages Module]] builds a category's page, and the [[Settings View Module]] draws it.

## Items

Declared as `pub enum Category`.

Members:

- `pub const ALL: [Self; 7]` — public constant; used by `AppView::settings_categories`, `Category::from_slug`, `actions`.
- `pub fn label(self) -> &'static str` — public method, returns `&'static str`.
- `pub fn icon(self) -> Glyph` — public method, returns `Glyph`.
- `pub fn slug(self) -> &'static str` — the category's name in a startup argument: `settings:<slug>`.
- `pub fn from_slug(slug: &str) -> Self` — the category a slug names. An empty or unknown one is the first.

## Used by

- [[codelore-app]] — from `Page`, `open_settings`, `open_startup_view`, `settings_categories`
- [[Settings Pages Module]] — from `every_category_has_a_page_under_its_own_name`, `page`, `typing_chooses_only_in_selects_whose_choice_stays_on_this_machine`
- [[Palette Module]] — from `Command`, `actions`
- [[Settings View Module]] — from `State`
- [[Action]] — from `Action`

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

The tests are unit tests inside `crates/codelore-app/src/settings.rs`. They hold these promises of `Category`:

- The list in `ALL` has the seven labels in the order the Settings list shows. A new category, or a changed order or label, fails here.
- A slug names one category: each category's `slug` returns to itself through `from_slug`, spaces and capitals are ignored, and an empty, unknown or retired slug such as `ai` opens the first category.
- No two categories share an icon.

What they leave unprotected: the exact slug strings (a test only checks that they round trip, so renaming a slug passes, though it breaks a `settings:<slug>` startup argument that someone saved), and whether the icon fits the page. Nothing checks that every category has a page built for it in [[Settings Pages Module]].

## Gotchas

- `from_slug` never fails. An empty or unknown slug opens Appearance, the first category. A test shows `ai`, the slug of a page CodeLore once had, does this.
- The match is case-insensitive and ignores spaces around the slug.
- Each category must have its own icon. A test checks this.
- The count in `ALL` is fixed at seven. Adding a category means adding it to `ALL`, `label`, `icon` and `slug`, and the page for it.

## See also

- [[_index]]
- [[Settings Module]]
