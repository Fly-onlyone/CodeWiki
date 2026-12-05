---
tags: [core, gpui-mui]
---

# ListItemButton

> A row that can be pressed.

## What it does

The pressable row used by every list in the app: the sidebar, the command palette, menus, autocomplete, settings entries and the review queue. It follows the shape of MUI's dense `ListItemButton`. A row has a label and can add an icon, a second line, a checkbox or other control at the start, and something at the end such as a folder arrow. It is built with chained setters and drawn once per frame. It lives in the `gpui-mui` crate; the app reaches it as `crate::mui`.

## Source

- `crates/gpui-mui/src/list.rs` — definition of `ListItemButton`

## How it works

`ListItemButton::new` takes an element id and a label; setters such as `icon`, `selected`, `level`, `secondary`, `leading` and `trailing` fill in optional parts. `render` then reads the theme and the interaction strengths, and animates three values per row, keyed by its id: the fill (a transition), the hover shift (a spring) and the bar of a selected row (a spring that starts at its target, so a row that appears selected shows its bar at once).

Hovered or `highlighted` rows get a primary fill, shift right, and grow their icon. A selected row gets a glowing bar on its left edge and an accent label. The bar color comes from the `Host` global (`Host::tertiary`); without a host it is the theme's primary color, and the app lends the theme's tertiary color. `tint` gives the icon its own color in every state. `level` indents by 16 px per level. A row with `secondary` text grows from 36 to 52 px.

`found` takes a byte range of the label and washes it as a search hit over the sidebar's surface (`Host::tinted`); it is how the filtered sidebar shows where the filter matched. `placed` stores the row's bounds each frame in a shared cell, so a list can scroll to the row with `offset_to_show`. `on_click` and `on_secondary` (right or middle button) are wired through the base element.

## Items

Declared as `pub struct ListItemButton`.

Members:

- `pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self` — public method, returns `Self`; called by `AppView::details`, `AppView::palette_view`, `AppView::review_queue`, `AppView::settings_entry` and 6 more.
- `pub fn icon(mut self, icon: Glyph) -> Self` — public method, returns `Self`; called by `ListItemButton::render`, `Menu::render`.
- `pub fn tint(mut self, tint: Option<Hsla>) -> Self` — draw the icon in this color at rest, under the pointer and when selected, in place of the muted color that turns primary. The row's fill, bar and ripple stay primary.
- `pub fn selected(mut self, selected: bool) -> Self` — public method, returns `Self`; called by `ListItemButton::render`.
- `pub fn highlighted(mut self, highlighted: bool) -> Self` — draw the row as if the pointer were over it: the row the keys act on in a menu, MUI's `focusVisible`.
- `pub fn level(mut self, level: usize) -> Self` — how deeply the row is nested: 0 for a top row.
- `pub fn found(mut self, range: Option<std::ops::Range<usize>>) -> Self` — wash the part `range` of the label (a byte range of it) as text a search found (`interaction::found`, over the sidebar's surface, where the filtered list is). A range that is not one of the label is left out.
- `pub fn code(mut self, code: bool) -> Self` — set the label in the code font.
- `pub fn secondary(mut self, text: impl Into<SharedString>) -> Self` — A second, quieter line under the label: MUI's `secondary` text. The row grows to hold it.
- `pub fn leading(mut self, leading: impl IntoElement) -> Self` — something at the start of the row, before the icon, such as the checkbox of a list whose rows can be selected: MUI's `ListItemIcon` holding a `Checkbox`. A control there takes its own clicks.
- `pub fn trailing(mut self, trailing: impl IntoElement) -> Self` — something at the far end of the row, such as a folder's arrow.
- `on_click` — public method, returns `Self`.
- `on_secondary` — what a press of the right or the middle button on the row does, such as opening a menu where it was.
- `pub fn placed(mut self, placed: Option<Placed>) -> Self` — report where the row is drawn, in each frame, so that the list it is in can be scrolled to it.
- `fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement` — public method, returns `impl IntoElement`.

## Depends on

- [[List Module]] — uses `FONT`, `ICON`, `ICON_GAP`, `INDENT`
- [[Base Module]] — uses `Ink`, `OnClick`, `OnSecondary`, `focus_ring`
- [[Interaction Module]] — uses `current`, `found`, `lift`, `pressed`
- [[Motion Module (mui)]] — uses `SNAPPY`
- [[Motion Scale Module]] — uses `scaled`
- [[Scale Module]] — uses `px`
- [[Tokens Module]] — uses `easing`
- [[Curve Module]] — uses `EASE_IN_OUT`

## Used by

- [[codewiki-app]] — from `details`, `palette_view`, `review_queue`, `settings_entry`
- [[List Module]] — from `ListFolder`, `render`, `rows`
- [[Doc View Module]] — from `draw_row`
- [[Autocomplete Module]] — from `render`
- [[Menu]] — from `render`

## Gotchas

- `found` is ignored unless the range is non-empty, inside the label, and on character boundaries. A range for a different string silently draws no wash.
- A `leading` control takes its own clicks; the row's `on_click` does not see them.
- `highlighted` is for rows a keyboard acts on (menus); it only looks like hover and does not select.
- The row's fill and ripple stay primary even when `tint` colors the icon; the bar follows `Host::tertiary`.
- `placed` reports the bounds of the last drawn frame, so it is empty on the first frame.
- Without a `Host` registered, the bar is primary and the subheader uses the theme's link color, so a test or another app sees plain colors.

## See also

- [[_index]]
- [[List Module]]
