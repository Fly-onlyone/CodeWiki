---
tags: [core, gpui-mui]
---

# Wave

> One ripple: when the press began and, once it has, when it ended.

## What it does

`Wave` is the record of one ripple on a pressable control, as in MUI's `TouchRipple`. It stores where the press happened, when it began and when it ended, and from those times works out how far the disc has grown and how visible it is. The control keeps a list of waves and the paint function draws them.

## Source

- `crates/gpui-mui/src/ripple.rs` — definition of `Wave`

## How it works

A press makes a `Wave` through `Wave::new` (called from `Touch::press` in the base module); a keyboard press has no point. `release` records the end time once. `frame(now, opacity)` eases the time since the start over 550 ms (stretched by the motion scale) into the growth, and moves the opacity from the first to the second value of the pair as it grows. After release, a fade that runs at the same time multiplies the opacity down to zero. `moving` tells whether the next frame will differ, so the control can stop asking for redraws, and `finished` tells when the wave can be dropped.

## Items

Declared as `pub struct Wave`.

Members:

- `pub fn new(press: Option<Point>) -> Self` — public method, returns `Self`; called by `Touch::press`.
- `pub fn release(&mut self)` — public method.
- `pub fn frame(&self, now: Instant, opacity: (f32, f32)) -> (f32, f32)` — how far the disc has grown (0 to 1) and how opaque it is, at `now`, for a ripple that goes from `opacity.0` to `opacity.1` as it grows.
- `pub fn moving(&self, now: Instant) -> bool` — whether the ripple still changes from frame to frame. One held down at full size does not.
- `pub fn finished(&self, now: Instant) -> bool` — whether the ripple has faded out and can be dropped.

## Depends on

- [[Ripple Module]] — uses `DURATION`, `Point`, `frame`
- [[Motion Scale Module]] — uses `scaled`

## Used by

- [[Base Module]] — from `Touch`, `new`, `press`
- [[Ripple Module]] — from `paint`

## Gotchas

- Growth and fade run side by side. A quick click starts fading while the disc is still growing.
- `release` only records the first call; later calls change nothing.
- A wave held down at full size is not `moving`, so it costs no frames.
- The press point is in window coordinates; `paint` turns it into a point relative to the control.

## See also

- [[_index]]
- [[Ripple Module]]
