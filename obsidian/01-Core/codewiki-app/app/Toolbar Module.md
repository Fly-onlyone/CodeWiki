---
tags: [core, codewiki-app, module]
---

# Toolbar Module

> Module `codewiki_app::app::toolbar` defining 3 items, including `ToolbarFit`, `search_hint`, and `toolbar_fit`.

## What it does

This file draws the toolbar above the page: sidebar toggle, Home, Back, Open recent, the search field, the page's own buttons (Agent view, Edit, Save, Discard, Update), and at the end the commands, graph, hotspots, theme, Sync, Review, To explain and details buttons. It also decides how much of that fits in the room the window gives it.

## Source

- `crates/codewiki-app/src/app/toolbar.rs` — module `codewiki_app::app::toolbar`

## How it works

`toolbar` reads the toolbar's width from the last frame and asks `toolbar_fit` for a `ToolbarFit`. Full shows every button with its label. Compact turns Agent view, Edit, Commands and Sync into icons with the name in the tooltip, and shows Review and To explain as an icon with a count. Tight also drops Graph and Hotspots, which the palette can open. The Update button needs more room, so with it the limits are higher.

The bar is built in three parts: `toolbar_start`, `toolbar_page` and `toolbar_end`. `fit_search_hint` runs before each frame and sets the search field's placeholder from the field's width with `search_hint`: the whole hint, a short one, or none, so the magnifier stands alone.

Buttons that open a menu are wrapped in an anchor that records their bounds, so the menu can hang under them and follow a resized window.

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

## Gotchas

- The width comes from the previous frame, because the toolbar's content does not change its own width. The first frame assumes Full.
- A placeholder cut in the middle is a known bug ("Searcl" at 125% zoom). The hint switches before it can be cut, so change the width limits with care.
- Labelled buttons once ran past the right edge at about 1000 px or 125% zoom, so Sync, Review and To explain could not be reached. Do not add a button without raising the limits.
- A menu button shows no tooltip while its menu is open, or the tooltip would lie over the first row.
- The search field is never narrower than its magnifier.
- No test file reaches this code through the index, although tests of `toolbar_fit` and `search_hint` sit in the app's own test file.

## See also

- [[_index]]
- [[codewiki-app]]
