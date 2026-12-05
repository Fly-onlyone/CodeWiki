---
tags: [core, gpui-mui, module]
---

# Select Module

> `Select`, in MUI's outlined variant and small size.

## What it does

`Select` is the closed control of a setting with a few named values: the outline of a text field around the choice in effect, with an arrow at its end, in MUI's outlined variant and small size (Material UI 9.6.0). The outline's colors are those of the text field, which are TradingAgent's, so the two controls match side by side.

A click, Enter or Space asks for the list of choices, which is a `Menu` that hangs under the control, as wide as it; `menu` builds one. The owner keeps the menu's state, as for every menu.

While the list is closed, typing can choose, as in MUI: letters typed in quick succession pick the next choice that begins with them. This is opt-in through `Select::typeahead`. `Typeahead` holds the logic apart from any window, and `typed_text` decides which keys count.

MUI turns the arrow upside down while the list is open. The kit's icon cannot be turned, so the arrow stays as it is.

## Source

- `crates/gpui-mui/src/select.rs` — module `gpui_mui::select`

## How it works

There are three parts: the closed `Select`, the open list built by `menu`, and typeahead.

`Select::render` draws a text-field-shaped row: the optional icon, the label of the choice truncated, and a drop-down arrow 7 px from the end. The outline color eases over `duration::SHORTER` with the ease-out curve. It is primary when open or focused, primary at the hover opacity when hovered, the foreground at 23% at rest, and the disabled color when disabled. A second 1 px primary line, drawn as an inset shadow, makes the active border look thicker without moving the text. A focused but closed select also gets the focus ring.

A click calls `on_click`; the owner then opens the list. `menu` builds a [[Menu Module]] aligned to the start of the anchor, with the sections the caller made. Its width is `menu_width` of the control's width, never under 160.

Typeahead works only on a closed, enabled select that asked for it (`takes_typing`). A key down goes to `typed_text`, which gives `None` for Ctrl, Alt or Windows-key combinations (so AltGr too) and for a dead key, which GPUI flags with `prefer_character_input`. Otherwise `Typeahead::press` runs. It keeps a word, lowercases it, and searches the labels from the choice after the one in effect, wrapping round. The same letter typed again steps on to the next label with that letter, unless a label starts with the letter twice. It answers `Typed::Ignored` (the key is not for typeahead), `Taken` (swallowed, nothing new) or `Chose(place)`, and `on_choose` is called for `Chose`. The word ends after 750 ms, when the list opens by a click, Enter or Space, and when the select loses focus (`follow_focus`). A space inside a word is part of it and does not open the list.

## Items

- `const PADDING: f32` — `OutlinedInput.js`, `size: 'small'`: `padding: '8.5px 14px'`.
- `const ARROW_ROOM: f32` — `NativeSelectInput.js`, outlined: `paddingRight: 32`, the room the arrow takes.
- `const ARROW_RIGHT: f32` — `NativeSelectInput.js`, `NativeSelectIcon`, outlined: `right: 7`.
- `const ARROW: f32` — `SvgIcon.js`: an icon is 24 px.
- `const ICON: f32` — the icon of the choice in effect: the size and the gap of a text field's start adornment (`text_field.rs`), so that the two controls match.
- `const OUTLINE_OPACITY: f32` — `OutlinedInput.js`: the outline is the text color at 23%.
- `const TEXT_DISABLED: (f32, f32)` — `styles/createPalette.js`, `text.disabled`, light and dark.
- `const MENU_MIN_WIDTH: f32` — the narrowest menu: a control cut short by a narrow window still opens a list its choices can be read in.
- `pub fn menu_width(control: f32) -> f32` — how wide the menu of a select is whose control is `control` wide. `SelectInput.js`: `minWidth` is the width of the control.
- `menu` — the list of choices of a select, under the control at `anchor`: its rows, in one group or several, as the caller made them. The row of the choice in effect is the one made `selected`.
- `const TYPEAHEAD_RESET: Duration` — `SelectInput.js`, `TYPEAHEAD_RESET_MS`: a pause this long ends the word typed so far.
- `pub enum Typed` — what a key did on a closed select.
- `pub struct Typeahead` — the word typed on a closed select, and where its search began. `SelectInput.js`, `handleClosedTypeahead`.
- `pub fn typed_text(event: &KeyDownEvent) -> Option<&str>` — the text a key types for typeahead, or `None` for a key that types nothing. `SelectInput.js` leaves out a key held with Ctrl, Alt or Meta (and AltGr, which Windows reports as Ctrl and Alt), a composition, and a key whose `event.key` is not one character, as a dead key's is "Dead". GPUI on Windows gives a dead key its mark as `key_char` ("^", "´") and sets `prefer_character_input` (`process_key` in gpui-pre-windows' `events.rs`: `ToUnicode` returns less than 0). With no Ctrl, Alt or Windows key held nothing else sets it there, so it marks the dead key (GPUI also sets it on a key it replays after a binding of several keys fails to complete, `Window::replay_pending_input`, which a host without such bindings never meets). An IME does not compose on a select: GPUI takes the IME from the window while the focused element registers no text input (`update_ime_enabled`, same file), and a composed text goes only to such an input, never as a key down.
- `type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>` — what choosing a choice with a key does: it is given the choice's place.
- `struct Search` — the labels a closed select searches while it is typed on, and what to do with the choice found.
- [[Select]] — A setting with a few named values, one of them in effect.

And 2 more private items with no comment.

## Depends on

- [[Menu]] — uses `Menu`, `align`, `new`, `section`
- [[Menu Module]] — uses `MenuSection`
- [[Scale Module]] — uses `px`

## Used by

- [[Select]] — from `Select`, `render`, `typeahead`
- [[codewiki-app]] — from `settings_menu_view`

## Gotchas

- The arrow does not turn upside down when the list opens, as MUI's does; the kit's icon cannot be rotated.
- A select does not ripple. The ink is fully transparent, since it is an input and not a button.
- The height is the text field's `HEIGHT`, so a select lines up with a text field in one row.
- The control has no state of its own. `open` only changes how it looks; the owner must set it while the menu is shown.
- A disabled select fades its icon and ignores a custom tint.
- The menu is at least 160 wide even if a narrow window squeezes the control.
- Typeahead is off unless the owner calls `typeahead`. `on_choose` runs on every key that finds another choice, so "dark" typed fast can choose three times. Use it only where a choice is cheap, takes effect at once and gives the same result when made twice. A choice that sends a request answered later and in any order can leave the setting on one choice and the control on another.
- A select with no labels takes the key and chooses nothing.
- An IME does not compose on a select, and a dead key types nothing.

## See also

- [[_index]]
- [[gpui-mui]]
