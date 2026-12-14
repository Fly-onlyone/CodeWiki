---
tags: [architecture, flow]
---

# codewiki-app Startup Flow

> Call sequence from the `main` entry point of `codewiki-app` across 13 parts of the codebase.

## Source

- `crates/codewiki-app/src/main.rs` — entry point

## How it works

```mermaid
sequenceDiagram
    autonumber
    participant p0 as codewiki-app
    participant p1 as Prefs Module
    participant p2 as Logs Module
    participant p3 as cw-telemetry
    participant p4 as Instance Module
    participant p5 as Startup Module
    participant p6 as Win32 Module
    participant p7 as Glass Module
    participant p8 as Themes Module
    participant p9 as Motion Module
    participant p10 as Backdrop Module
    participant p11 as Tab Prefs Module
    participant p12 as Fonts Module
    p0->>p1: read()
    p0->>p2: level_named()
    p0->>p3: init()
    p0->>p4: acquire()
    p0->>p5: launch()
    p0->>p4: hold()
    p0->>p6: on_console_stop()
    p3->>p2: init_with()
    p0->>p7: lend()
    p0->>p8: lend()
    p0->>p9: init()
    p0->>p10: init()
    p0->>p11: init()
    p0->>p12: register()
```

`main` does the setup that needs no window. Then it starts GPUI and hands the rest to two functions: `init_app` and `open_main_window`.

The first statement reads `CODEWIKI_MOTION_SCALE`, turns it into a number with `mui::motion::parse_scale` and hands it to `mui::motion::speed::set`. The motion code lives in the published `gpui-mui` crate (GPUI MUI, built on GPUI Kinetic, re-exported by the app as `crate::mui`). That crate does not read the environment, so the app reads it once and hands it over.

Then `main` reads the log level from the settings through the [[Prefs Module]] and turns the name into a level with the logs code of [[cw-core]]. Next it starts [[cw-telemetry]], which sends error reports only if the user turned them on.

It makes a channel for events from outside GPUI. It asks the [[Instance Module]] for the single-instance slot, passing the launch request from the [[Startup Module]]. If another copy already runs, the request is handed over as an `Event::Handover` and `main` returns with no window. The [[Win32 Module]] makes a console stop (Ctrl+C) push `Event::Quit`.

Inside the run loop, `init_app` runs first. It calls `gpui_kit::init`, builds a `mui::Host` with the app's name and logo, lets the [[Glass Module]] and the [[Themes Module]] lend their glass and brand colors and registers it with `host.set`. Then come the [[Motion Module]], the [[Backdrop Module]], the [[Tab Prefs Module]], the [[Fonts Module]], the Themes Module and the [[Zoom Module]]. The zoom actions and the key bindings are set last.

`open_main_window` opens the window with the Mica backdrop and wraps `AppView` in a `backdrop::Shell` with the title bar. Three hooks are set: window close, notification click and app quit. On quit the app frees the instance slot, flushes the telemetry queue and asks the backend to stop. Last, the window root's theme background is cleared.

## Depends on

- [[codewiki-app]]
- [[Prefs Module]]
- [[Logs Module]]
- [[cw-telemetry]]
- [[Instance Module]]
- [[Startup Module]]
- [[Win32 Module]]
- [[Glass Module]]
- [[Themes Module]]
- [[Motion Module]]
- [[Backdrop Module]]
- [[Tab Prefs Module]]
- [[Fonts Module]]

## Gotchas

- Instance handover must run before anything of GPUI. A handed-over launch ends with no window.
- The `Host` must be set right after `gpui_kit::init` and before any control draws, or controls use plain defaults.
- Fonts register before the themes, which name the font families. The Zoom Module comes after the themes, because it takes their sizes as its 100% sizes.
- Close hides the window only when a tray icon exists; otherwise it ends the app, unless unsaved edits keep it open.
- Hide and show never run inside the close hook (GPUI is mid-message there). The hook sends `Event::Hide`.
- A focused input on the generated page, such as Home's search, is not under the root, so its shortcuts stay dead until a click elsewhere.
- Ctrl+F does nothing on a page that is no note, or under the palette, the diagram viewer or a menu. In the note's editor it opens the editor's own search; otherwise the find card.
- The find card never leaves the box it floats in. `find_bar` is told that box's width (the pane, or half of it beside the editor's source). With less room the card drops the two step buttons first (Enter and Shift+Enter still step), then the counter, then narrows its field down to `FIND_FIELD_LEAST`.
- The sidebar's filter folds (`fold_filter`) when the left button is released outside its header and field, or when the field loses focus. Folding at the press moved the tree, so the clicked row was never hit.
- GPUI paints the theme background over the whole window and would hide the backdrop. `main` clears it after the window opens.
- On quit the app does not wait for the backend: GPUI waits only 200 ms for the quit hook and may end the process early, so the hook flushes telemetry.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
