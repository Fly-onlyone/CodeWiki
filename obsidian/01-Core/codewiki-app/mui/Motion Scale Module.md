---
tags: [core, codewiki-app, module]
---

# Motion Scale Module

> The factor every motion is stretched by.

## What it does

Holds one number that every animation in the app is stretched by. It is 1 in normal use. A person who sets the environment variable `CODEWIKI_MOTION_SCALE` to a number above 1 makes every motion that many times slower, so a window capture can catch an animation half way. The zoom indicator holds by the same factor. That is why the module stands apart from `motion`, which draws in the zoomed unit.

## Source

- `crates/codewiki-app/src/mui/motion_scale.rs` — module `codewiki_app::mui::motion_scale`

## How it works

`scale` reads `CODEWIKI_MOTION_SCALE` once, on first use, and keeps the result in a `OnceLock` for the rest of the run. `parse_scale` turns the text into the factor. It trims the text and parses it as a number. It accepts only finite values of 1 or more and gives 1 for anything else. `scaled` multiplies a `Duration` by the factor. Callers such as the motion and zoom code, the spring, the ripple and the button easing call `scaled` or `scale` wherever they pick a duration.

## Items

- `pub fn scale() -> f32` — the factor every motion is stretched by; 1 unless `CODEWIKI_MOTION_SCALE` says otherwise.
- `fn parse_scale(value: Option<&str>) -> f32` — private function, returns `f32`; called by `scale`.
- `pub fn scaled(duration: Duration) -> Duration` — `duration` stretched by `scale`.

## Used by

- [[codewiki-app]] — from `forget_saved_note`, `notify_user`, `render`, `reveal_note`
- [[Motion Module (mui)]] — from `drawer`, `enter`, `glide`
- [[Ripple Module]] — from `finished`, `frame`, `moving`
- [[Button Module]] — from `ease`, `render`
- [[Spring]] — from `config`, `policy`
- [[Doc View Module]] — from `table_row`
- [[Base Module]] — from `new`
- [[Checkbox Module]] — from `render`

## Gotchas

- The variable is read only once. Changing it while the app runs has no effect.
- Motion is never sped up. A value below 1, zero, a negative number, `inf`, `NaN` or text that is not a number all give 1, with no message.
- A new animation only follows the scale if its code calls `scaled` or `scale`. A fixed duration written elsewhere ignores the variable.

## See also

- [[_index]]
- [[codewiki-app]]
