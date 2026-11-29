---
tags: [core, codewiki-app, module]
---

# Motion Scale Module

> The factor every motion is stretched by.

## What it does

Set `CODEWIKI_MOTION_SCALE` to a number above 1 to stretch every motion by that factor. A window capture can then catch an animation half way. The zoom indicator holds by it too, so it stands apart from `motion`, which draws in the zoomed unit.

## Source

- `crates/codewiki-app/src/mui/motion_scale.rs` — module `codewiki_app::mui::motion_scale`

## How it works

1. `AppView::notify_user` and `AppView::render` in [[codewiki-app]], and 24 more, call `scaled`. `scaled` calls `scale`.
2. `Spring::config` in [[Spring]] calls `scale`. `scale` calls `parse_scale`.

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

## See also

- [[_index]]
- [[codewiki-app]]
