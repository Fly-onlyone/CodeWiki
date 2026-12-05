---
tags: [core, gpui-mui]
---

# Spring

> A spring as Framer Motion describes one.

## What it does

A spring described the way Framer Motion does it (Motion 15.0.1 in this crate): stiffness, damping and mass. The presets `SNAPPY`, `BOUNCY`, `GENTLE` and `PAGE` in [[Motion Module (mui)]] are values of this type. It turns that description into what GPUI and gpui-kit need, either a fixed animation or a spring that follows a moving target. It lives in the `gpui-mui` crate.

## Source

- `crates/gpui-mui/src/motion.rs` — definition of `Spring`

## How it works

`new` and `mass` build a spring in const context. `response` is the time of one undamped swing, and `damping_ratio` says whether it overshoots (below 1 it does). `slowed` makes the same motion slower by a factor: stiffness divides by the factor squared and damping by the factor, so the damping ratio stays and only the speed changes.

`config` applies the motion scale through `slowed` and returns a GPUI `SpringConfig`. `animation` samples that config from rest at 0 to rest at 1 into an `Animation`. Entrances (`Enter`, such as the menu's and the toast's) use it, and so does a figure that counts up: the doc view's stat tile runs `GENTLE.animation()`. `policy` makes a gpui-kit spring from the response time (scaled) and damping ratio, with an epsilon for when it counts as arrived. Controls use `policy` for springs that chase a changing target, such as a row's or a button's hover (`SNAPPY`), the selected row's bar (the knob's bouncy spring) or the tab bar's place.

Not every motion in the module is a spring. The scroll glide to an outline heading (`glide`) is a timed ease-in-out curve, so that it ends exactly on its target.

## Items

Declared as `pub struct Spring`.

Members:

- `pub const fn new(stiffness: f32, damping: f32) -> Self` — public method, returns `Self`; called by `BOUNCY`, `GENTLE`, `PAGE`, `SNAPPY`.
- `pub const fn mass(mut self, mass: f32) -> Self` — public method, returns `Self`.
- `pub fn response(self) -> Duration` — the time one swing would take with no damping: `2π / √(k/m)`.
- `pub fn damping_ratio(self) -> f32` — the damping ratio `c / (2√(km))`. Below 1 the spring overshoots.
- `fn slowed(self, factor: f32) -> Self` — the same motion, `factor` times slower.
- `pub fn config(self) -> SpringConfig` — for `with_spring` and `sampled_easing`.
- `pub fn animation(self) -> Animation` — one run of the spring from rest at 0 to rest at 1, as an animation.
- `pub fn policy(self, epsilon: f32) -> kit::Spring` — for `gpui_kit::base::motion::spring`, which follows a moving target. `epsilon` is how close counts as arrived, in the unit of the value.

## Depends on

- [[Motion Scale Module]] — uses `scale`, `scaled`
- [[Motion Module (mui)]] — uses `EPSILON`
- [[Tokens Module]] — uses `easing`

## Used by

- [[Motion Module (mui)]] — from `BOUNCY`, `GENTLE`, `PAGE`, `SNAPPY`
- [[Enter]] — from `Enter`, `rise`, `slide`
- [[Doc View Module]] — from `stat_tile`
- [[Interaction Module]] — from `Interaction`
- [[Tabs Module]] — from `render`
- [[Button]] — from `render`
- [[IconButton]] — from `render`
- [[ListItemButton]] — from `render`

## Gotchas

- `policy` takes an epsilon in the unit of the value it follows. The row bar's 0-to-1 progress uses 0.001, a row's or a button's hover uses 0.01, and the tab bar's place and width in pixels use 0.1.
- All three outputs honor the motion scale, the factor the host set through `motion_scale::set` (see [[Motion Scale Module]]). A spring made by hand from `SpringConfig` would not.
- Every preset has a damping ratio below 1, so each overshoots a little. `BOUNCY`, under 0.7, does so visibly. Code that uses a spring's value as a size must clamp it, as the row bar's height and the tab bar's width do.

## See also

- [[_index]]
- [[Motion Module (mui)]]
