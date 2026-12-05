---
tags: [core, gpui-mui]
---

# Button

> A button with a label, and optionally an icon before it.

## What it does

`Button` is the labelled button of the app, drawn to MUI's `Button` measurements with TradingAgent's look. It has three kinds (outlined by default, contained, text), two tones (primary, error) and two sizes. It can show an icon before the label, a tooltip, and a disabled state. You build it with chained methods and finish with `on_click`.

## Source

- `crates/gpui-mui/src/button.rs` — definition of `Button`

## How it works

`render` creates the shared press state with `Base::new` (hover, press, focus, ripple), then picks the target fill, text color and border from the kind, tone and disabled flag. Fill and border go through timed transitions of 200 ms, so colors fade rather than jump. A contained button also has a lift spring and a press transition. On hover it rises one pixel and its shadow grows (`glow`). On press it darkens and sinks. Other kinds fill up when pressed, through `interaction::pressed`. Padding, font and icon sizes come from `Metrics::of`; an outlined button's two pixel border is taken out of its padding so all kinds have the same height. The result is handed to `Base::attach`, which adds the click handler (not called when disabled) and the ripple. A focused button gets a focus ring as an extra shadow.

## Items

Declared as `pub struct Button`.

Members:

- `pub fn new(id: impl Into<ElementId>) -> Self` — A button with no label, no icon and no click handler: outlined, primary, medium and enabled. `id` keys its hover, focus and animation state.
- `pub fn label(mut self, label: impl Into<SharedString>) -> Self` — the text of the button.
- `pub fn icon(mut self, icon: Glyph) -> Self` — MUI's `startIcon`.
- `pub fn contained(mut self) -> Self` — draw the button filled, as the main action.
- `pub fn text(mut self) -> Self` — draw the button as text only, with no border and no fill.
- `pub fn error(mut self) -> Self` — draw the button in the error color in place of the primary one.
- `pub fn small(mut self) -> Self` — draw the button at MUI's small size.
- `pub fn disabled(mut self, disabled: bool) -> Self` — A disabled button takes no click and is drawn in the disabled colors.
- `pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self` — show `text` as a tooltip when the pointer rests on the button.
- `on_click` — what to do when the button is clicked. A disabled button does not call it.
- `fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement` — draws the button in its kind, tone and scale, with the hover, press, focus and ripple effects.

## Depends on

- [[Button Module]] — uses `HOVER_TIME`, `ICON_GAP`, `Kind`, `LIFT`
- [[Base Module]] — uses `Ink`, `OnClick`, `focus_ring`, `new`
- [[Interaction Module]] — uses `current`, `lift`, `pressed`
- [[Tokens Module]] — uses `spec`, `states`
- [[Feedback Module]] — uses `tooltip`
- [[Motion Module (mui)]] — uses `SNAPPY`
- [[Scale Module]] — uses `px`
- [[Glyph]] — uses `Glyph`

## Used by

- [[codewiki-app]] — from `diagram_viewer_view`, `edit_view`, `review_actions`, `settings_frame`
- [[Doc View Module]] — from `draw`, `secret_control`
- [[Snackbar Module]] — from `snackbar`

## Gotchas

- TradingAgent shrinks a pressed button to 97%. GPUI cannot scale an element, so the button sinks a pixel and fills or darkens instead.
- The `id` keys all hover, focus and animation state. Two buttons with the same id share it.
- A disabled button takes no click and ignores hover looks.
- Transition times pass through the motion scale, so a host that slows motion slows buttons too.
- `Button::new` starts with no label and no handler; a button without `on_click` still shows hover and ripple.
- `Button` is always a tab stop. Only `IconButton` has `tab_stop(false)`.

## See also

- [[_index]]
- [[Button Module]]
