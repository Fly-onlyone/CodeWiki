---
tags: [core, gpui-mui]
---

# Menu

> A menu that hangs under `anchor`.

## What it does

`Menu` is a short list of choices that hangs under the control that opened it, like MUI's `Menu` and `Popover`. It is used for the context menu, the recent list, settings and theme menus, and for the list of a select. It draws a paper at elevation 8 with rows ([[MenuItem]]) in sections, keeps itself inside the window, and handles the keyboard. The owner of the menu keeps its state.

## Source

- `crates/gpui-mui/src/menu.rs` — definition of `Menu`

## How it works

The owner passes the anchor's bounds (tracked with `AnchorBounds::track`), a focus handle, the sections, the highlighted row and whether the menu is `open`. `render` turns each item into a `ListItemButton`, adds `list::subheader` headings or a `divider` between groups, and scrolls the highlighted row into view. When open, the paper takes the focus. Down, Up, Home and End call `on_highlight` with the row from `step`, which wraps at both ends. Enter or Space call `on_select`, and Escape calls `on_close`. A transparent scrim behind the paper takes a click of any mouse button and calls `on_close`. The paper is placed with `anchored` under the anchor, aligned to its left or right edge (`Align`), with a 4 pixel gap, and enters with `Enter::MENU`. The whole thing is deferred so it draws over other content.

## Items

Declared as `pub struct Menu`.

Members:

- `pub fn new(id: impl Into<SharedString>, anchor: Bounds<Pixels>, focus: &FocusHandle) -> Self` — `focus` is the handle the menu takes its keys through; give it the focus when the menu opens.
- `pub fn section(mut self, section: MenuSection) -> Self` — public method, returns `Self`; called by `Menu::render`, `menu`.
- `pub fn width(mut self, width: f32) -> Self` — the width of the menu, in pixels.
- `pub fn align(mut self, align: Align) -> Self` — which edge of the anchor the menu lines up with.
- `pub fn highlighted(mut self, highlighted: usize) -> Self` — the row the keys act on, counted through every section.
- `pub fn open(mut self, open: bool) -> Self` — whether the menu takes input. A menu that is fading out is still drawn, with `open` false.
- `pub fn shown(mut self, shown: f32) -> Self` — how visible the menu is, from 0 to 1, while it closes.
- `pub fn on_select(mut self, on_select: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self` — called with a row's place when it is clicked or chosen with a key.
- `on_highlight` — called with the row a key moved the highlight to.
- `pub fn on_close(mut self, on_close: impl Fn(&mut Window, &mut App) + 'static) -> Self` — called on Escape and on a click outside the menu.
- `fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement` — public method, returns `impl IntoElement`.

## Depends on

- [[Menu Module]] — uses `Align`, `DIVIDER_MARGIN`, `ELEVATION`, `GAP`
- [[ListItemButton]] — uses `icon`, `new`, `trailing`
- [[Surfaces Module]] — uses `divider`, `paper`
- [[MenuItem]] — uses `selected`, `tint`
- [[List Module]] — uses `subheader`
- [[Scale Module]] — uses `px`
- [[Enter]] — uses `MENU`
- [[EnterExt]] — uses `enter`

## Used by

- [[codewiki-app]] — from `context_menu_view`, `recent_menu_view`, `settings_menu_view`, `theme_menu_view`
- [[Select Module]] — from `menu`

## Gotchas

- The owner must give the focus handle the focus when the menu opens, and close the menu when the handle loses focus; the kit's root binds Tab, which moves the focus on.
- To fade a menu out, keep drawing it with `open` false and a falling `shown`; it then takes no input.
- The highlight index counts rows through every section, headings excluded.
- Rows are not focusable, unlike MUI's roving tab index: the one handle is the tab stop and the highlight moves.
- Left out compared with MUI: the scale entrance, sticky subheaders, and jumping to a row by typing a letter.
- A key press with a modifier is ignored.

## See also

- [[_index]]
- [[Menu Module]]
