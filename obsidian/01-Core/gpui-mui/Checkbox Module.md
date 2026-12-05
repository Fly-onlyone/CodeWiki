---
tags: [core, gpui-mui, module]
---

# Checkbox Module

> `Checkbox`, at MUI's small size.

## What it does

A checkbox for the [[gpui-mui]] crate, at MUI's small size. It is a round area around one of three icons: a blank box, a checked box, and the box of a selection that is only partly made. The area tints under the pointer and carries the ripple. The app uses it for the review queue and for the selection header.

Sizes and colors are MUI's (`Checkbox/Checkbox.js`, `internal/SwitchBase.js`, `SvgIcon/SvgIcon.js`); TradingAgent does not restyle the checkbox. MUI swaps the icon at once and does not ease the tint; here the tint eases over `duration.shortest`, as the other controls do.

## Source

- `crates/gpui-mui/src/checkbox.rs` — module `gpui_mui::checkbox`

## How it works

`Checkbox` is a builder that you give an id, a `Check` state, an optional `edge_start` and an `on_click` handler. It does not hold the checked value; the owner decides what a click changes and passes the new state back on the next render.

`Look::of` picks the colors. The icon is the muted text color when unchecked, the primary color when checked or indeterminate, and the foreground at the disabled opacity when disabled. The hover tint is always the primary color at the shared hover opacity.

On render, `Base::new` tracks hover and focus. The hover tint fades with a transition of `duration::SHORTEST` and the ease-in-out curve, scaled by the motion setting. The area is a round `div` of `SIZE` (38) with the icon (20) in the middle. A focused box gets the focus ring. The `Ink` ripple is centered and as large as the round area. `Check::icon` picks the blank, checked or indeterminate glyph.

## Items

- `const ICON: f32` — `SvgIcon.js`, `fontSize: 'small'`: `pxToRem(20)`. `Checkbox.js` gives its icons the checkbox's own size.
- `const PADDING: f32` — `SwitchBase.js`, `SwitchBaseRoot`: `padding: 9`, `borderRadius: '50%'`.
- `pub const SIZE: f32` — the checkbox with the round area around its icon.
- `const EDGE_START: f32` — `SwitchBase.js`: `edge: 'start'` at `size: 'small'` is `marginLeft: -3`, so that the box lines up with the text above it.
- `pub enum Check` — what a checkbox shows.
- `pub struct Look` — the colors of a checkbox in one state.
- `pub struct Checkbox` — A box that is checked, unchecked or partly checked, and says when it is clicked. What a click changes is the owner's to decide.

## Depends on

- [[Base Module]] — uses `Ink`, `OnClick`, `focus_ring`, `new`
- [[Interaction Module]] — uses `DARK`, `for_mode`
- [[Tokens Module]] — uses `easing`, `states`
- [[Motion Scale Module]] — uses `scaled`
- [[Scale Module]] — uses `px`
- [[Curve Module]] — uses `EASE_IN_OUT`
- [[Duration Module]] — uses `SHORTEST`
- [[Glyph]] — uses `Glyph`

## Used by

- [[codewiki-app]] — from `review_queue`, `review_retire`
- [[Selection]] — from `header`

## Gotchas

- All sizes go through the crate's `px`, not GPUI's, so the checkbox follows the host's zoom.
- `Look::of` has a `disabled` flag, but `render` always passes false: the checkbox cannot be shown disabled today.
- The tint eases here, while MUI changes it at once. This is on purpose, to match the other controls.
- Use `edge_start` when the box, not its round area, must line up with the text above it. It pulls the control left by 3 pixels.
- A checkbox with no `on_click` still shows hover and focus, but does nothing.

## See also

- [[_index]]
- [[gpui-mui]]
