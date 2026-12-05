---
tags: [core, gpui-mui, module]
---

# Switch Module

> `Switch`.

## What it does

An on/off control for a setting that takes effect the moment it is clicked, like Material UI's Switch. It is a small track with a round thumb that slides along it. Around the thumb sits a round area that tints under the pointer and carries the ripple and the focus ring. Sizes, opacities and timing are MUI's; TradingAgent does not restyle the switch.

In MUI an invisible input covers the whole switch, so a click anywhere on it toggles. Here the thumb's area is the control (hover, ripple, keyboard) and the track takes clicks of its own. The settings screen draws it through [[Doc View Module]]. The code is in the `gpui-mui` crate and needs nothing from the host.

## Source

- `crates/gpui-mui/src/switch.rs` — module `gpui_mui::switch`

## How it works

The owner holds the value. A `Switch` gets an id, `on`, `disabled` and an `on_change` callback; a click calls it with the opposite of the current value. The switch never flips itself.

`Look::of` picks three colors. The thumb is primary when on, a grey when off, and a lightened (light theme) or darkened (dark theme) primary when on and disabled. The track is primary at 50% when on, the text color at 38% (light) or 30% (dark) when off, and much fainter when disabled. The ink, used for the hover halo and ripple, is primary when on and the "active" grey when off.

`render` runs four transitions of `duration::SHORTEST`: the thumb progress from 0 to 1, the thumb color, the track color and the halo. The halo fades in to the hover strength from [[Interaction Module]]. The knob is a 38 px round area placed `halo_left(progress)` pixels from the left, up to 20 px. Inside it the 20 px thumb has a small shadow. The track sits under it, 34 by 14, inset 12 px.

The knob is wired through `Base::attach` for hover, focus ring, ripple and keyboard. The track has its own click handler and a pointer cursor.

## Items

- `const PADDING: f32` — `Switch.js`, `SwitchRoot`: `padding: 12` around the track.
- `pub const INSET: f32` — how far the track is from the switch's left edge. A row that lines the track up with what is above it pulls the switch left by this much, as MUI's `FormControlLabel` does (`marginLeft: -11`).
- `const TRACK_WIDTH: f32` — `Switch.js`, `SwitchRoot`: `width: 34 + 12 * 2`, `height: 14 + 12 * 2`.
- `pub const WIDTH: f32` — width of a whole switch: the track and the padding on both sides.
- `pub const HEIGHT: f32` — height of a whole switch: the track and the padding above and below.
- `const THUMB: f32` — `Switch.js`, `SwitchThumb`: `width: 20`, `height: 20`.
- `const THUMB_PADDING: f32` — `SwitchBase.js`, `SwitchBaseRoot`: `padding: 9` around the thumb.
- `const HALO: f32` — the round area around the thumb.
- `const TRAVEL: f32` — `Switch.js`, `SwitchSwitchBase`, checked: `translateX(20px)`.
- `const TRACK_OFF: (f32, f32)` — `Switch.js`, `SwitchTrack`: `opacity` of an off track, light and dark.
- `const TRACK_ON: f32` — `Switch.js`, checked: the track at `opacity: 0.5`, in the primary color.
- `const TRACK_DISABLED: (f32, f32)` — `Switch.js`, disabled: the track's `opacity`, light and dark.
- `const DISABLED_LIGHTEN: f32` — `Switch.js`, disabled and checked: `lighten(main, 0.62)` on a light theme, `darken(main, 0.55)` on a dark one.
- `const THUMB_OFF: (f32, f32)` — lightness of the greys MUI gives the thumb (`colors/grey.js`): `common.white` off on a light theme and `grey[300]` on a dark one; disabled, `grey[100]` and `grey[600]`. They are greys in every theme: the thumb of an off switch carries no hue.
- `fn lighten(color: Hsla, amount: f32) -> Hsla` — MUI's `lighten` and `darken` (`@mui/system`, `colorManipulator.js`): each channel moves toward white, or toward black, by `amount`.
- `pub fn halo_left(progress: f32) -> f32` — how far the thumb's area is from the left of the switch, for a thumb `progress` of the way from off (0) to on (1).
- `pub struct Look` — the colors of a switch in one state.
- `type OnChange = Rc<dyn Fn(bool, &mut Window, &mut App)>` — what a change of the switch does; it is given the new value.
- `pub struct Switch` — A setting that is on or off, and takes effect when it is clicked.

And 6 more private items with no comment.

## Depends on

- [[Base Module]] — uses `Ink`, `OnClick`, `focus_ring`, `new`
- [[Tokens Module]] — uses `easing`, `elevation`
- [[Interaction Module]] — uses `current`
- [[Motion Scale Module]] — uses `scaled`
- [[Scale Module]] — uses `px`
- [[Curve Module]] — uses `EASE_IN_OUT`
- [[Duration Module]] — uses `SHORTEST`

## Used by

- [[Doc View Module]] — from `draw`

## Gotchas

- The knob is `occlude`d so a click on it does not also reach the track and toggle twice.
- MUI covers the whole switch with an invisible input. Here the knob is the control and the track is a second click target.
- A disabled switch gives the track no click handler and no pointer cursor.
- An off thumb is grey in every theme and has no hue. Only the on state follows the primary color.
- The switch is 58 by 38. The track starts 12 px inside the left edge. Use `INSET` to pull a row left so the track lines up with the text above, as MUI's form label does.
- The switch does not remember its value. If the owner ignores `on_change`, the thumb slides back.

## See also

- [[_index]]
- [[gpui-mui]]
