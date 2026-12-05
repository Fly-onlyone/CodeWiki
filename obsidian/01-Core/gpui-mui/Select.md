---
tags: [core, gpui-mui]
---

# Select

> A setting with a few named values, one of them in effect.

## What it does

`Select` is the closed control of a setting with a few named values, one of them in effect: an outlined box, as tall as a text field, that shows the label of the choice and an arrow. A click, Enter or Space asks the owner to open the list, which `menu` in [[Select Module]] builds. The app uses it for settings such as Theme and Zoom. A select can also let typing choose while it is closed, when the owner asks for that with `typeahead`.

## Source

- `crates/gpui-mui/src/select.rs` — definition of `Select`

## How it works

The owner builds a `Select` each frame with the label in effect, and sets `open` while its list is shown. `render` eases the outline color between rest, hover, focus and open, adds a second inset primary line when active, and draws the focus ring when focused and closed. `Base::attach` supplies focus, hover and the click, with no visible ripple.

`render` wraps `on_click`: opening the list forgets the typed word, and a space that belongs to a word under way is swallowed instead of opening the list.

With `typeahead(labels, selected, on_choose)` the element also takes key presses, but only when `takes_typing` is true: the select is closed, enabled and asked for it. Each key goes through `typed_text` and then `Typeahead::press`. A key it takes stops propagation, and a new choice calls `on_choose` with its place. `select_control` in [[Doc View Module]] builds the select and wires this for the app.

## Items

Declared as `pub struct Select`.

Members:

- `pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self` — `value` is the label of the choice in effect.
- `typeahead` — let typing choose while the list is closed; without this a select leaves typed keys alone. `labels` are the labels of all the choices, in the order of the list, and `selected` the place of the one in effect; `on_choose` is called with the place of the one typing found. It is called on every key that finds another choice, so "dark" typed quickly can choose three in a row. Ask for this only where a choice is cheap, takes effect before the next key and gives the same result when made twice: a choice that starts a request whose answer comes back later, in any order, can leave the setting on one choice and the control on another.
- `pub fn icon(mut self, icon: Glyph, tint: Option<Hsla>) -> Self` — the icon of the choice in effect, before its label, as its row in the list has it. `tint` is its color; without one it takes the color of the arrow.
- `pub fn open(mut self, open: bool) -> Self` — whether its list is open: the control then looks focused.
- `pub fn disabled(mut self, disabled: bool) -> Self` — public method, returns `Self`.
- `on_click` — called when the list of choices is asked for.
- `fn takes_typing(&self) -> bool` — whether typed keys choose: only on a closed, enabled select whose owner asked for it (`typeahead`).
- `fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement` — public method, returns `impl IntoElement`.

## Depends on

- [[Select Module]] — uses `ARROW`, `ARROW_RIGHT`, `ARROW_ROOM`, `FONT`
- [[Base Module]] — uses `Ink`, `OnClick`, `focus_ring`, `handle`
- [[Tokens Module]] — uses `easing`, `states`
- [[Interaction Module]] — uses `current`
- [[Motion Scale Module]] — uses `scaled`
- [[Scale Module]] — uses `px`
- [[Text Field Module]] — uses `HEIGHT`
- [[Curve Module]] — uses `EASE_OUT`

## Used by

- [[Doc View Module]] — from `select_control`

## Gotchas

- Without `typeahead` a select leaves typed keys alone.
- `on_choose` runs on every key that finds a new choice. Ask for typeahead only where a choice is cheap, takes effect before the next key and gives the same result when made twice. A setting sent to the backend answers later and in any order, so it can end with the setting on one choice and the control on another.
- Typeahead is off while the list is open or the select is disabled.
- `open` is only a look. The owner keeps the menu's state.

## See also

- [[_index]]
- [[Select Module]]
