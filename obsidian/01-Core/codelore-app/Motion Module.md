---
tags: [core, codelore-app, module]
---

# Motion Module

> Motion: whether things move at all.

## What it does

gpui-kit reads the Windows "animation effects" setting at startup and holds animations still when it is off. This module lets the user override that. There are three choices, see [[MotionPref]]: follow Windows (the default), always reduce, or always animate. The choice is saved between runs.

Animations need no check of their own. Under reduced motion a one-shot animation is drawn in its end state, a repeating one in its start state, and a spring at its target. None asks for more frames.

## Source

- `crates/codelore-app/src/motion.rs` — module `codelore_app::motion`

## How it works

`main` calls `init` right after `gpui_kit::init`, which is what reads the Windows setting. `init` records what Windows said (`system_reduces`) in a global `State`. It then reads the saved choice from the preferences, with `MotionPref::parse`. A missing or unknown value means "follow Windows". It then calls `refresh`.

`refresh` sets `set_reduce_motion` on the app. Motion is held still when the choice says so (`MotionPref::reduces`), or when the app is idle (`efficiency::is_idle`), where nobody sees animations. [[Efficiency Module]] calls `refresh` each time the app turns idle or wakes. The exception is a process started with `CODELORE_BACKDROP_DRIFT` set (the old name `CODEWIKI_BACKDROP_DRIFT` is read too, through `cl_core::env`): a capture taken without the focus turns idle after a while, and it needs the motion. The variable is read once.

`current` returns the choice, for the settings page. `set` does the same steps for a new choice and also writes it with `prefs::write`. It is called from `run_action` (settings page) and `run_command` (palette).

## Items

- `const SETTING: &str` — name of the setting in `prefs`.
- [[MotionPref]] — what the user asked for.
- `pub fn init(cx: &mut App)` — apply the remembered choice. Call after `gpui_kit::init`, which is what reads the Windows setting.
- `pub fn refresh(cx: &mut App)` — hold animations still or let them run: still when the choice says so, and while the app is idle (`efficiency`), where nobody sees them. Not while idle with `CODELORE_BACKDROP_DRIFT` set: a capture taken without the focus, which turns the app idle after a while, sets it to see motion.
- `pub fn current(cx: &App) -> MotionPref` — the current choice.
- `pub fn set(pref: MotionPref, cx: &mut App)` — make a choice, apply it and remember it.

And 1 more private item with no comment.

## Depends on

- [[MotionPref]] — uses `MotionPref`, `key`, `parse`, `reduces`
- [[Prefs Module]] — uses `read`, `write`
- [[Env Module]] — uses `var_os`
- [[Efficiency Module]] — uses `is_idle`

## Used by

- [[codelore-app]] — from `init_app`, `run_action_with`, `run_command`, `settings_doc`
- [[Efficiency Module]] — from `init`, `settle`

## Tested by

5 tests inline in `crates/codelore-app/src/motion.rs`.

- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app motion::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/motion.rs` run on plain values, with no window and no preferences file. They test the decision rule and the stored text of [[MotionPref]] only.

They hold these promises:

- Every choice survives being stored: its key parses back to itself.
- Stored text is trimmed but not guessed: a capital letter, an empty string and an unknown word give no choice, so the caller falls back to the default.
- The default follows Windows. `System` gives Windows's answer back, and `Reduced` and `Full` override it in both cases.
- Keys and labels are different for each choice.

The settings page tests in `crates/codelore-app/src/settings_pages/tests/mod.rs` check what the user sees of these choices. The Appearance page offers all of them under the names "follow Windows", "reduced" and "full", and each option sends its own action. When animations are off, the page says so. These tests hand the page a ready-made choice and state; they never call this module's functions.

Unprotected: `init`, `refresh`, `current` and `set`, the functions that use GPUI. No test checks that `init` reads the saved choice, that `set` writes and applies it, that the Windows value is kept so a return to `System` works, that idleness adds to the reduction, or that `init` must run after `gpui_kit::init`. Nor does a test check that an animation really stays still under reduced motion.

## Gotchas

- `init` must run after `gpui_kit::init`. Before that, there is no Windows value to remember.
- The module keeps the Windows value itself. The app's own choice overwrites the flag that gpui-kit set from it, so without a copy a return to "follow Windows" would not know what Windows says.
- The Windows value is read once, at startup. A change in Windows while the app runs is not seen until the next start.
- Saved text is read with trimming but not guessed: "Reduced" with a capital letter is not accepted and falls back to the default.
- Idleness only adds to the reduction. Choosing "always animate" does not keep animations running while the app is idle.
- With `CODELORE_BACKDROP_DRIFT` set, idleness no longer holds animations still.

## See also

- [[_index]]
- [[codelore-app]]
