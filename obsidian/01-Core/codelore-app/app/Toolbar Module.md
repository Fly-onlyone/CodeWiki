---
tags: [core, codelore-app, module]
---

# Toolbar Module

> Module `codelore_app::app::toolbar` defining 3 items, including `ToolbarFit`, `search_hint`, and `toolbar_fit`.

## What it does

This file draws the toolbar above the page: sidebar toggle, Home, Back, Open recent, the search field, the page's own buttons (Agent view, Edit, Save, Discard, Update), and at the end the commands, graph, hotspots, theme, Sync, Review, To explain and details buttons. It also decides how much of that fits in the room the window gives it.

## Source

- `crates/codelore-app/src/app/toolbar.rs` — module `codelore_app::app::toolbar`

## How it works

`toolbar` reads the toolbar's width from the last frame and asks `toolbar_fit` for a `ToolbarFit`. Full shows every button with its label. Compact turns Agent view, Edit, Commands and Sync into icons with the name in the tooltip, and shows Review and To explain as an icon with a count. While a note is edited, Save and Discard (or Close editor) also become icons below Full, with Save's tooltip naming Ctrl+S. Tight also drops Graph and Hotspots, which the palette can open. With the Update button the limits are higher, and while a note is edited they are a little higher again, since Save and Close editor take the place of Agent view and Edit.

The bar is built in three parts: `toolbar_start`, `toolbar_page` and `toolbar_end`. In the page part, the Agent view button reads Whole note while a note is shown as a coding agent reads it. While editing, Save is disabled until the text is changed, and the other button says Discard or Close editor. In the end part, the details button is switched off and disabled while the layout hides the details to make room for a proposal under review. `fit_search_hint` runs before each frame and sets the search field's placeholder from the field's width with `search_hint`: the whole hint, a short one, or none, so the magnifier stands alone.

Buttons that open a menu are wrapped in an anchor that records their bounds, so the menu can hang under them and follow a resized window.

## Items

- `pub(crate) enum ToolbarFit` — how much of the toolbar shows. Its buttons with labels need more room than a window about 1000 px wide leaves it, or one at 125% zoom: they ran past its right edge, and Sync, Review and To explain could not be reached.
- `pub(crate) fn toolbar_fit(width: f32, update: bool, editing: bool) -> ToolbarFit` — the toolbar's fit for a toolbar `width` design units wide; `update` says that the update button is shown, `editing` that Save and Close editor stand for Agent view and Edit: with labels at `ToolbarFit::Full`, as icons below it, so that Compact takes the same room editing or not. The widths are what a note's toolbar takes, its widest, with room for the search field: a short hint at `ToolbarFit::Full`, the magnifier alone below it. At 980 a 992 wide window without the sidebar showed every label and left the search field about 90 wide, under the 120 its short hint needs, and less while editing.
- `pub(crate) fn search_hint(width: f32) -> &'static str` — the placeholder for a search field `width` design units wide (icon and padding included): the whole hint, a short one, or none, where the magnifier says it alone. Never a hint cut in the middle.

## Depends on

- [[codelore-app]] — uses `SEARCH_HINT`, `SEARCH_HINT_SHORT`

## Used by

- [[codelore-app]] — from `fit_search_hint`, `toolbar`, `toolbar_end`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The app's test file holds the two sizing rules. `toolbar_fit` gives up labels before buttons can run past the edge: full labels in a wide toolbar, icons in a window about 1000 px wide or at 125% zoom, and no Graph or Hotspots when narrower still. While a note is edited, or while the Update button shows, the toolbar needs more room before it shows labels. `search_hint` gives the whole hint, the short one or none as the field narrows, so it is never cut.

The drawing of the bar has no check here. Which buttons each page and each fit shows, when they are disabled, the tooltips, the menu anchors, and `fit_search_hint` passing the hint to the field could break unnoticed. The widths in `toolbar_fit` are fixed numbers: a test cannot tell that a new or longer button no longer fits inside them.

## Gotchas

- The width comes from the previous frame, because the toolbar's content does not change its own width. The first frame assumes Full.
- A placeholder cut in the middle is a known bug ("Searcl" at 125% zoom). The hint switches before it can be cut, so change the width limits with care.
- Labelled buttons once ran past the right edge at about 1000 px or 125% zoom, so Sync, Review and To explain could not be reached. Editing with Save and Close editor labelled also squeezed the search field to its magnifier. Do not add a button or a label without raising the limits.
- A menu button shows no tooltip while its menu is open, or the tooltip would lie over the first row.
- The search field is never narrower than its magnifier.

## See also

- [[_index]]
- [[codelore-app]]
