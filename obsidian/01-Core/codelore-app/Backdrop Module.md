---
tags: [core, codelore-app, module]
---

# Backdrop Module

> The drifting backdrop: soft color under the glass.

## What it does

This module draws the soft, slowly drifting color that sits under the app's glass surfaces. When the wallpaper behind the window is plain, the glass would show nothing; the backdrop gives it something to show.

A shape is a stack of faint discs, each smaller than the last, because gpui-kit has no radial gradient. In the clear margins beside the reading column it also draws a sky of notes and the links between them, with light that runs along the links, often while a wiki is being written. The user can turn the whole backdrop off in Settings, Appearance.

A zoomed or narrow window has no margins, so the sky is also drawn behind the sidebar and the details pane. Those carry text, so there each color of the sky is only as strong as that text allows (`glass::sky_behind_chrome`), and nothing moves along the links. None of it is behind the column, where it would pull the eye off the text.

`Shell` is the window's outermost view. It draws the shapes, then the app and the generated page as cached views, so a drifting frame redraws only the shell. The shell draws the title bar itself in every frame, because GPUI forgets the window control areas of a cached view. It also takes Ctrl+wheel for zoom.

The drift stops when the window is inactive, under reduced motion, and when Direct3D draws on the processor.

The module also holds `debug_backdrop`: with `CODELORE_BACKDROP=#RRGGBB` set, the shell paints that opaque color instead of the real backdrop, so a window capture, which cannot see Mica, shows what each surface lets through.

## Source

- `crates/codelore-app/src/backdrop.rs` — module `codelore_app::backdrop`

## How it works

Setup: `init_app` calls `init`, which reads the "backdrop" setting from [[Prefs Module]] into a global `Shown`. Only the value "off" turns it off. `set_shown` writes the setting and the global. `open_main_window` builds the `Shell`, which makes the sky and its traffic from [[Constellation Module]].

Each frame, `Shell` takes a step of at most `MAX_STEP` seconds (`step`), moves the clock, and draws:

1. Four `Blob`s, each a stack of 48 faint discs (`RINGS`). `ring_radius` and `ring_alpha` make their sum reach the shape's share of `STRENGTH` at the middle and nothing at the rim. With 18 discs the steps showed as faint rings.
2. The sky, in the two `Margins` the app sets beside the reading column. Links, nodes, pulses and the pointer's light are painted there. Behind the sidebar and the details pane, only links and nodes are painted.
3. The app and the generated page, each as a cached view, on top.
4. The title bar, redrawn in every frame by the shell itself.

`set_writing` tells the shell whether a wiki is being written. While it is, pulses come often. The shell hears of a change only when the value changes.

The drift stops when the window is inactive, under reduced motion, and when `draws_on_processor` says Direct3D runs on the processor. That check goes by the software flag, by Microsoft's vendor ID, or by the name "Microsoft Basic Render".

## Items

- `const MAX_STEP: f32` — the longest step one frame may take, so that a stalled frame does not show as a jump.
- `const RINGS: usize` — discs in one shape. With 18 the steps between them showed as faint rings; at 48 each step is smaller than one level of an 8-bit display.
- `struct Shown` — whether the backdrop is drawn, as the setting says. A global, so that the shell and the app read it in every frame without a file.
- `pub fn init(cx: &mut App)` — read the setting. Call once at start.
- `pub fn shown(cx: &App) -> bool` — whether the backdrop is drawn: on until the user turns it off.
- `pub fn set_shown(on: bool, cx: &mut App)` — turn the backdrop on or off, and remember it.
- `struct Writing` — whether a wiki is being written: the app's own sync, or an update the backend runs for anybody, a coding agent included.
- `fn writing(cx: &App) -> bool` — private function, returns `bool`; called by `Shell::drift`, `Shell::new`, `set_writing`.
- `pub fn set_writing(on: bool, cx: &mut App)` — say whether a wiki is being written. Cheap to call often: the shell hears of it only when it changes.
- `pub struct Margins` — where the sky is drawn, in window coordinates: the clear margins on the left and right of the reading column, and the side panes. The app, which lays the window out, writes them; the shell reads them.
- `pub const SIDEBAR: usize` — the sidebar's place in `Margins::set_pane`.
- `pub const DETAILS: usize` — the details pane's place in `Margins::set_pane`.
- `const MICROSOFT_VENDOR: &str` — how GPUI names an adapter from Microsoft's vendor ID, 0x1414.
- `fn draws_on_processor(software_flag: bool, device: &str, vendor: &str) -> bool` — whether an adapter draws on the processor, from what GPUI reports of it. DXGI's software flag is not enough. Without a graphics driver (a virtual machine without a graphics card, some remote sessions) Windows renders with the "Microsoft Basic Render Driver", which is software but does not carry the flag. Microsoft's own adapters are known by their vendor ID.
- `struct Blob` — one shape: where it rests, how far it wanders, and how fast.
- `pub type TitleBarFn = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>` — draws the window's title bar.
- `pub struct Shell<V: Render>` — the window's outermost view: the drifting shapes, and `content` over them.
- `type At = (f32, f32)` — A point in the screen's pixels, from the window's top left corner.
- `struct Sky` — the sky of one frame, in the screen's pixels, ready to paint.
- `fn debug_backdrop() -> Option<Hsla>` — an opaque color to paint under every surface instead of the real backdrop, from `CODELORE_BACKDROP=#RRGGBB`. A window capture cannot see Mica, so this is how the glass is checked: with a known color behind it, a capture shows exactly what each surface lets through.

And 28 more items.

## Depends on

- [[Constellation Module]] — uses `CLUSTERS`, `Constellation`, `Pulse`, `Traffic`
- [[Zoom Module]] — uses `Indicator`, `Wheel`, `base_rem`, `feed`
- [[Doc View Module]] — uses `DocPage`, `PageSlot`, `bounds`, `notify_after_draw`
- [[Env Module]] — uses `var`, `var_os`
- [[Glass Module]] — uses `BACKDROP_STRENGTH`, `sky_behind_chrome`
- [[Prefs Module]] — uses `read`, `write`
- [[Efficiency Module]] — uses `input`
- [[Themes Module]] — uses `of`

## Used by

- [[codelore-app]] — from `AppView`, `body`, `finish_frame`, `init_app`

## Tested by

8 tests inline in `crates/codelore-app/src/backdrop.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app backdrop::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests check the arithmetic of the drift and of the soft shapes. The drift closes its loop, so a shape ends each period where it began. Every shape moves and stays within its reach. A long stalled frame moves things by one capped step and time never runs backwards. Each shape rests behind the chrome and not behind the page. The discs of a shape shrink toward its middle, and stacked together they reach the strength asked for, which is what the glass module assumes. No shape's weight is zero or above the full strength. The software-adapter check is tested for a Hyper-V guest without the flag, for a flagged adapter and for real cards.

Nothing tests `Shell`, the cached views, the title bar drawn in every frame, Ctrl+wheel zoom, or the painting of the sky: those need a window. A mistake there, such as the title bar buttons dying again, shows only in the running app. The setting's read and write and `CODELORE_BACKDROP` are not tested either. The tests in `app/tests.rs` are about the app's view and its window; none of them checks the backdrop.

## Gotchas

- The title bar must stay out of the cached app view. GPUI keeps the hit areas of a cached view but clears the window control areas each frame, so the buttons and the drag area died in every frame where only the shapes moved.
- `STRENGTH` is asserted at most 0.3 at compile time. `glass` widens what it expects behind the chrome by this amount, and a stronger backdrop would force the chrome nearly opaque.
- The sky's alphas and widths were chosen by eye on 2026-11-24; the links were made stronger on 2026-11-29. The margins carry no text, so no contrast limit applies to them.
- Ctrl+wheel is taken by the shell before anything under the pointer, for zoom. The title bar is drawn at 100 percent whatever the zoom, through `zoom::FixedRem`.
- The shapes show only because the app clears gpui-kit's opaque root background when it opens the window (`open_main_window` in `main.rs`), or they sit under an opaque layer.
- With software drawing, an idle window once kept both cores of a clean-Windows test machine busy, which is why the drift stands still there.
- A capture taken without focusing the window sees a still window. Set `CODELORE_BACKDROP_DRIFT` to any value and the shell drifts while the window is inactive, and on a software adapter too (reduced motion and the setting still stop it).
- The shell also takes every pointer move, press and wheel turn before anything under the pointer, and tells `efficiency`: the pointer over a window without the focus wakes the app from efficiency mode. While the app is idle, reduced motion holds the drift still as well, except with `CODELORE_BACKDROP_DRIFT` set (`motion::refresh`).
- With the backdrop off, the page is as dense as its column and plain Mica is behind the glass.

## See also

- [[_index]]
- [[codelore-app]]
