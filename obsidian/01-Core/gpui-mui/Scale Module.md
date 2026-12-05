---
tags: [core, gpui-mui, module]
---

# Scale Module

> The size factor every component is drawn at: the host's zoom.

## What it does

GPUI cannot change a window's scale, so a host that zooms must do it by hand. A size written as an `f32` in this crate is in design units. `px` is the one way to turn it into GPUI's pixels. It multiplies by the factor the host set with `set_scale`, which is 1 until then. A pixel value turned back into a number (`width / px(1.)`) is in design units again. The app's zoom module re-exports these.

## Source

- `crates/gpui-mui/src/scale.rs` — module `gpui_mui::scale`

## How it works

The factor lives in a thread-local `Cell<f32>`, starting at 1. `set_scale` writes it, `factor` reads it, and `px(n)` calls GPUI's own `px` with `n * factor()`. The host's zoom code calls `set_scale` when the user changes zoom, and the next draw uses the new value everywhere. Components never call GPUI's `px` directly; the module opts out of the lint that forbids it.

## Items

- `pub fn factor() -> f32` — the factor in effect, 1 at 100%.
- `pub fn set_scale(factor: f32)` — draw at `factor` from now on, on this thread: 1.5 draws every size half as large again.
- `pub fn px(n: f32) -> Pixels` — `n` design units in GPUI's pixels, at the current factor.

## Used by

- [[codewiki-app]] — from `body`, `context_menu_view`, `details`, `diagram_viewer_view`
- [[Doc View Module]] — from `caption`, `choices_row`, `code_block`, `column`
- [[Zoom Module]] — from `at_factor`, `rebase_theme`, `rebased`, `scaled`
- [[Feedback Module]] — from `alert_action`, `alert_titled`, `chip`, `dots`
- [[List Module]] — from `bar_glow`, `icon_glow`, `render`, `subheader`
- [[Surfaces Module]] — from `card_content`, `card_shadow`, `divider`, `text`
- [[Glass Module]] — from `hairline`, `reading_surface`
- [[Illustration Module]] — from `flow`, `step`

## Gotchas

- The factor is per thread. Only the main thread draws, so it works for the app. Each test runs on its own thread and sees 1.
- Code that calls GPUI's `px` directly instead of this one ignores the zoom and stays the same size.
- A test that changes the factor should set it back to 1 at the end.

## See also

- [[_index]]
- [[gpui-mui]]
