---
tags: [core, codewiki-app, module]
---

# Toolbar Module

> Module `codewiki_app::app::toolbar` defining 3 items, including `ToolbarFit`, `search_hint`, and `toolbar_fit`.

## Source

- `crates/codewiki-app/src/app/toolbar.rs` — module `codewiki_app::app::toolbar`

## How it works

1. `AppView::toolbar` in [[codewiki-app]] calls `toolbar_fit`.
2. `AppView::fit_search_hint` in [[codewiki-app]] calls `search_hint`.

## Items

- `pub(crate) enum ToolbarFit` — how much of the toolbar shows. Its buttons with labels need more room than a window about 1000 px wide leaves it, or one at 125% zoom: they ran past its right edge, and Sync, Review and To explain could not be reached.
- `pub(crate) fn toolbar_fit(width: f32, update: bool) -> ToolbarFit` — the toolbar's fit for a toolbar `width` design units wide; `update` says that the update button is shown. The widths are what a note's toolbar takes, its widest, with room for the search field: a short hint at `ToolbarFit::Full`, the magnifier alone below it.
- `pub(crate) fn search_hint(width: f32) -> &'static str` — the placeholder for a search field `width` design units wide (icon and padding included): the whole hint, a short one, or none, where the magnifier says it alone. Never a hint cut in the middle.

## Depends on

- [[codewiki-app]] — uses `SEARCH_HINT`, `SEARCH_HINT_SHORT`

## Used by

- [[codewiki-app]] — from `fit_search_hint`, `toolbar`, `toolbar_end`
- [[App Module]] — from `the_search_hint_shortens_with_its_field_and_is_never_cut`, `the_toolbar_gives_up_labels_before_it_runs_past_its_edge`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
