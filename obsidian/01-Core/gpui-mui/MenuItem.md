---
tags: [core, gpui-mui]
---

# MenuItem

> One choice.

## What it does

`MenuItem` describes one choice in a [[Menu]]: a label, with an optional icon, an icon color, a mark that it is the choice in effect, and an element at the far end of the row. It is plain data; the menu draws it.

## Source

- `crates/gpui-mui/src/menu.rs` — definition of `MenuItem`

## How it works

`MenuItem::new(label)` starts a row and the builder methods set the rest. `MenuSection` collects items under a heading or, with `plain`, with none. When the menu renders, each item becomes a `ListItemButton` with the same label, icon, tint, selected flag and trailing element. The menu adds the click handler that calls `on_select` with the row's index, and marks the row highlighted when the keyboard is on it.

## Items

Declared as `pub struct MenuItem`.

Members:

- `pub fn new(label: impl Into<SharedString>) -> Self` — public method, returns `Self`; called by `AppView::context_menu_view`, `AppView::recent_menu_view`, `AppView::settings_menu_view`, `theme_menu_item`.
- `pub fn icon(mut self, icon: Glyph) -> Self` — public method, returns `Self`.
- `pub fn tint(mut self, tint: Option<Hsla>) -> Self` — the color of the icon; see `ListItemButton::tint`.
- `pub fn selected(mut self, selected: bool) -> Self` — mark the row as the choice in effect.
- `pub fn trailing(mut self, trailing: impl IntoElement) -> Self` — something at the far end of the row.

## Depends on

- [[Glyph]] — uses `Glyph`

## Used by

- [[codewiki-app]] — from `context_menu_view`, `recent_menu_view`, `settings_menu_view`, `theme_menu_item`
- [[Menu Module]] — from `MenuSection`, `items`
- [[Menu]] — from `render`

## Gotchas

- A `MenuItem` has no click handler. The whole menu has one `on_select` that gets the row's index, counted through all sections.
- `selected` only marks the row; the owner decides what the choice means.
- `trailing` takes any element, but it is turned into a type-erased one, so it cannot be changed after it is set.
- A row is not a focus stop of its own; the menu's one handle takes the keys.

## See also

- [[_index]]
- [[Menu Module]]
