---
tags: [core, gpui-mui]
---

# IconButton

> A round button that is only an icon.

## What it does

`IconButton` is a round button that shows only an icon, like MUI's `IconButton`. It is used for toolbars, the sidebar, the find bar, the close button of a snackbar and the close button of a tab. It can be small, disabled, tinted, have a tooltip, be left out of the Tab order, and be toggled on, which fills it in the primary color, for example for a pane that is open.

## Source

- `crates/gpui-mui/src/button.rs` — definition of `IconButton`

## How it works

`render` takes the icon color from the theme (white on dark, black at 54% on light) or from `tint`. A disabled button uses the disabled color, and a toggled one the primary color. The fill under the icon fades to a hover or toggled value through a short transition. A spring named `grow` follows the pointer: under it the icon gets brighter and bigger, and when pressed it sinks a pixel. GPUI can scale and move an icon but not an element, so the round button stays still and only the icon moves, through a transformation. `Base::attach` adds the click handler and a centered ripple whose radius is half the button's side.

`render` also tells `Base` through `set_tab_stop` whether Tab may stop at the button. It may by default. `tab_stop(false)` takes the button out of the Tab order, as MUI's `tabIndex={-1}` does; the pointer still presses it. The app's tab close buttons use this, because a row of tabs is one tab stop.

## Items

Declared as `pub struct IconButton`.

Members:

- `pub fn new(id: impl Into<ElementId>, icon: Glyph) -> Self` — an enabled, untoggled icon button of medium size that shows `icon`. `id` keys its hover, focus and animation state.
- `pub fn tab_stop(mut self, tab_stop: bool) -> Self` — whether Tab stops at the button; it does unless told otherwise. A button inside a control that is one tab stop of its own, such as the close button of a tab in a row of `Tabs`, is left out, as MUI leaves an element out with `tabIndex={-1}`: the pointer still presses it, and a press with the pointer never gives focus.
- `pub fn toggled(mut self, toggled: bool) -> Self` — show the button as switched on, such as the button of a pane that is open.
- `pub fn small(mut self) -> Self` — draw the button at MUI's small size.
- `pub fn tint(mut self, tint: Option<Hsla>) -> Self` — draw the icon, its hover fill and its ripple in this color in place of MUI's `action.active`. A disabled button stays neutral.
- `pub fn disabled(mut self, disabled: bool) -> Self` — A disabled button takes no click and is drawn in the disabled colors.
- `pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self` — show `text` as a tooltip when the pointer rests on the button.
- `on_click` — what to do when the button is clicked. A disabled button does not call it.
- `fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement` — draws the icon button with the hover, press, focus and ripple effects.

## Depends on

- [[Base Module]] — uses `Ink`, `OnClick`, `focus_ring`, `new`
- [[Interaction Module]] — uses `current`, `lift`, `pressed`
- [[Button Module]] — uses `Scale`, `icon_button_metrics`
- [[Tokens Module]] — uses `easing`, `states`
- [[Feedback Module]] — uses `tooltip`
- [[Motion Module (mui)]] — uses `SNAPPY`
- [[Motion Scale Module]] — uses `scaled`
- [[Scale Module]] — uses `px`

## Used by

- [[codewiki-app]] — from `diagram_viewer_view`, `find_bar`, `settings_frame`, `sidebar`
- [[Base Module]] — from `new`, `set_tab_stop`
- [[Doc View Module]] — from `draw_row`
- [[Snackbar Module]] — from `snackbar`

## Gotchas

- The tooltip sits on its own transparent layer whose id is its text. GPUI keeps a waiting tooltip with its element until the pointer moves, so a toggle that changes its text would otherwise show the old text. A new text makes a new layer.
- `tint` colors the icon, hover fill and ripple, but a disabled button stays neutral.
- The `id` keys hover, focus and animation state, so each button needs its own.
- A toggled but disabled button is drawn as disabled, not toggled.
- `tab_stop(false)` only removes the button from the Tab order. Keyboard users then reach its action another way, so use it only inside a control that is one tab stop already.

## See also

- [[_index]]
- [[Button Module]]
