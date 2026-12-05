---
tags: [core, gpui-mui, module]
---

# Motion Scale Module

> The factor every motion is stretched by.

## What it does

Holds one number that every animation in the `gpui-mui` crate is stretched by. It is 1 in normal use. A host application can call `set` with a number above 1 to make every motion that many times slower, so a window capture can catch an animation half way. The CodeWiki app does this at the start of `main`, from the environment variable `CODEWIKI_MOTION_SCALE`. The host's own timers, such as the zoom indicator, hold by the same factor. The module stands apart from `motion`, which draws in the zoomed unit.

## Source

- `crates/gpui-mui/src/motion_scale.rs` — module `gpui_mui::motion_scale`

## How it works

The crate itself reads no environment variable. The factor lives in a static `Factor`, an atomic that keeps the number's bits, and starts at 1. `scale` reads it. `set` stores a new value, but only when it is finite and at least 1; anything else stores 1. `parse_scale` is a helper for the host: it takes optional text such as the value of an environment variable, trims it, parses it as a number and applies the same rule, giving 1 for a missing or bad value. The app passes the result of `parse_scale` to `set`. `scaled` multiplies a `Duration` by the factor. The motion code, the spring, the ripple and the button easing call `scaled` or `scale` wherever they pick a duration.

## Items

- `pub fn scale() -> f32` — the factor every motion is stretched by; 1 unless the host `set` it.
- `struct Factor` — A factor kept as its bits in an atomic.
- `static SCALE: Factor` — the factor behind `scale`, 1.0 at start.
- `pub fn set(factor: f32)` — stretch every motion by `factor`; one `parse_scale` would refuse is 1.
- `pub fn parse_scale(value: Option<&str>) -> f32` — the factor a text names, such as a host's environment variable.
- `pub fn scaled(duration: Duration) -> Duration` — `duration` stretched by `scale`.

## Depends on

- [[Icons Module (gpui-mui)]] — uses `load`

## Used by

- [[codewiki-app]] — from `forget_saved_note`, `main`, `notify_user`, `render`
- [[Motion Module (mui)]] — from `drawer`, `glide`
- [[Spring]] — from `config`, `policy`
- [[Wave]] — from `finished`, `moving`
- [[Doc View Module]] — from `table_row`
- [[Zoom Module]] — from `show_indicator`
- [[Base Module]] — from `new`
- [[Button Module]] — from `ease`

## Gotchas

- The app reads the variable once, at the start of `main`. Changing it while the app runs has no effect, unless code calls `set` again.
- Motion is never sped up. A value below 1, zero, a negative number, `inf`, `NaN` or text that is not a number all give 1, with no message.
- Without a host call to `set`, the factor is 1, so another program that uses the crate never sees a stretched motion by accident.
- A new animation only follows the scale if its code calls `scaled` or `scale`. A fixed duration written elsewhere ignores it.

## See also

- [[_index]]
- [[gpui-mui]]
