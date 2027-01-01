---
tags: [core, codelore-app, module]
---

# Efficiency Module

> Windows' efficiency mode for the app's own process while nobody uses it.

## What it does

The desktop app runs all day: minimized, behind the editor, or hidden in the tray. While nobody uses it, this module lets Windows save power on the app's own process (EcoQoS) and holds its animations still. The priority of the process stays normal, unlike with Task Manager's "Efficiency mode": an idle app that stood behind every other program got no processor time on a busy computer and could not wake. When the user comes back, the app wakes at once.

Only the app process is throttled. The backend does the scans and syncs, and coding agents share it, so it keeps full speed (see [[Backend]]).

The rules sit in `Idler`, a plain value that knows nothing of GPUI or Windows. The public functions feed it what the window and the tray report, and carry out what it decides, through [[Win32 Module]] and [[Motion Module]].

## Source

- `crates/codelore-app/src/efficiency.rs` — module `codelore_app::efficiency`

## How it works

`Idler` holds three facts: the window has the focus, the window is on screen, and an optional awake-until time. The app is idle when it is not in use (focused and on screen) and the awake-until time has passed.

- A window that is minimized or hidden is idle at once, with no grace.
- A window on screen that lost the focus stays awake for `UNFOCUSED_GRACE`, 30 seconds.
- The window coming back on screen, or the mouse moving, scrolling or clicking over it, restarts that grace. Mouse input over a hidden window changes nothing.
- A press on the tray icon, a row of its menu, or a folder handed over by a second launch wakes the app for `TRAY_GRACE`, 10 seconds, and never shortens a longer grace that already runs.

The callers are `watch_idle` in the app's init code (focus and visibility), the backdrop's mouse capture (`input`), `handle_event` for the events that `Event::is_use` names (`tray`), and `take_notes_rev`, which asks `is_idle` and defers the note list refresh while idle, since only the window shows it. The 5 second status poll itself keeps running.

Every event goes through `feed`: change the `Idler`, then `settle`. `settle` works out whether the app is idle now, and when it could turn idle by itself. It keeps one timer. A new timer is made only if the next change is earlier than the one set, so mouse moves do not arm a timer each. When the timer fires it calls `settle` again.

Only a change of state acts: `set_efficiency_mode`, then `motion::refresh`. The new value is written with `global_mut`, so `observe` callers hear idle and wake changes, and nothing else.

`init` applies the state either way, also when it is awake.

## Items

- `pub const UNFOCUSED_GRACE: Duration` — how long a window on screen that lost the focus, or that the pointer last moved over, stays at full speed.
- `pub const TRAY_GRACE: Duration` — how long a click on the tray icon wakes the app for: its menu opens at full speed, and a row chosen in it runs at full speed. So does what a second launch hands over.
- `pub struct Idler` — when the app is idle. Awake while its window is on screen and has the focus, and for a while after something showed that the user is there: the window lost the focus or came back on screen (`UNFOCUSED_GRACE`), the pointer moved over it, the tray icon was clicked or a second launch handed something over (`TRAY_GRACE`). A window that is minimized or hidden in the tray is idle at once.
- `struct Efficiency` — the app's `Idler`, what was last carried out, and the timer that looks again when the app may turn idle. Its observers hear when the app turns idle or wakes, and only then.
- `pub fn init(visible: bool, active: bool, cx: &mut App)` — start watching, with the window as it is now. Call once, when the window is made.
- `pub fn is_idle(cx: &App) -> bool` — whether the app is idle now: its process in efficiency mode, its animations still. Work that only the window shows can wait until it wakes, which `observe` tells.
- `pub fn activation(active: bool, cx: &mut App)` — the window gained or lost the focus.
- `pub fn visibility(visible: bool, cx: &mut App)` — the window came on screen, or was minimized or hidden.
- `pub fn input(cx: &mut App)` — the pointer moved, scrolled or clicked over the window. Cheap while the window has the focus, as it is called for every move.
- `pub fn tray(cx: &mut App)` — the tray icon was clicked, a row of its menu chosen, or a second launch handed over what to open (`Event::is_use`).
- `fn feed(cx: &mut App, change: impl FnOnce(&mut Idler, Instant))` — change the idler with `change`, and carry out what it then says.
- `fn settle(cx: &mut App)` — carry out what the idler says now: enter or leave efficiency mode when it changed, and look again when it may change by itself.
- `observe` — call `on_change` when the app turns idle or wakes.

## Depends on

- [[Motion Module]] — uses `refresh`
- [[Win32 Module]] — uses `set_efficiency_mode`

## Used by

- [[codelore-app]] — from `handle_event`, `take_notes_rev`, `watch_idle`
- [[Backdrop Module]] — from `render`
- [[Motion Module]] — from `refresh`

## Tested by

11 tests inline in `crates/codelore-app/src/efficiency.rs`.

- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app efficiency::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The tests that check this module are unit tests inside `crates/codelore-app/src/efficiency.rs`. They run on `Idler` alone, with times passed in, so they need no window and no Windows. They hold these promises:

- A focused window on screen is never idle.
- A window that lost the focus turns idle exactly after the grace, and the focus back wakes it at once.
- Minimized or hidden is idle at once, even if Windows leaves the focus on it. Coming back on screen wakes it for a grace.
- Pointer input restarts the grace on a visible window but not on a hidden one.
- A tray press wakes a hidden app for its shorter grace and does not cut a longer one.
- An app started for the tray is idle at once. One started on screen is awake for the grace.

The file `crates/codelore-app/src/settings_pages/tests/mod.rs` is listed as reaching this code, but it asserts nothing about idleness or efficiency mode. The tests of [[Win32 Module]] hold the effect on the process: the mode sets EcoQoS, leaves the priority normal, and an idle program answers at once while every core is busy.

Unprotected: everything that touches GPUI or Windows. No test checks `settle`, the single timer, that observers hear only changes, or `init` applying the state when awake.

## Gotchas

- Never add a lower priority to the mode, not even "below normal". Waking takes processor time, which a process below the others may not get for minutes.
- `input` is called for every mouse move. It returns early while the window is in use, and the timer is not re-armed per move.
- Observers hear a change only because it is written through `global_mut`. Setting the field another way would stay silent.
- `tray` also wakes a hidden app, but only for a short while; a menu row chosen later than that runs at idle speed.
- A refused Windows call is only logged as a warning. The app then runs at its old speed.
- Captures taken without the focus set `CODELORE_BACKDROP_DRIFT`, which keeps animations running while idle (see [[Motion Module]]).

## See also

- [[_index]]
- [[codelore-app]]
