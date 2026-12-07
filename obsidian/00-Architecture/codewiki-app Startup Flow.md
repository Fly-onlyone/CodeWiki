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
    p0->>p7: lend()
    p0->>p8: lend()
    p0->>p9: init()
    p0->>p10: init()
    p0->>p11: init()
    p0->>p12: register()
    p0->>p8: init()
```

`main` runs in two parts: setup before GPUI, then setup inside the GPUI run loop.

The first line reads `CODEWIKI_MOTION_SCALE` and passes it to `motion_scale::set`. The motion code lives in the published `gpui-mui` crate (its own repository, version 0.1.0 on crates.io, re-exported by the app as `crate::mui`). That crate does not read the environment, so the app reads it once and hands it over.

Then it reads the log level from the settings through the [[Prefs Module]] and turns the name into a level with the logs code of [[cw-core]]. Next it starts [[cw-telemetry]], which sends error reports only if the user turned them on.

It makes a channel for events from outside GPUI. It asks the [[Instance Module]] for the single-instance slot, passing the launch request from the [[Startup Module]]. If another copy already runs, the request is handed over as an `Event::Handover` and `main` returns with no window. The [[Win32 Module]] makes a console stop (Ctrl+C) push `Event::Quit`.

Inside the run loop, `gpui_kit::init` comes first. Then the app builds a `mui::Host` with its name and logo, lets the [[Glass Module]] and the [[Themes Module]] lend their glass and brand colors (`glass::lend`, `themes::lend`) and registers it with `host.set`. Then come the [[Motion Module]], the [[Backdrop Module]], the [[Tab Prefs Module]], the [[Fonts Module]], the Themes Module and the [[Zoom Module]]. The key bindings are set. The window opens with the Mica backdrop, and `AppView` is wrapped in a `backdrop::Shell` with the title bar. Three hooks are set: window close, notification click and app quit. The first two only send events; the work runs later in the view's `listen` task. On quit the app frees the instance slot, flushes the telemetry queue and asks the backend to stop. Last, the window root's theme background is cleared.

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
- Closing the window only hides it when a tray icon exists. Without one, close ends the app, unless unsaved edits keep the window open.
- Hide and show are never done inside the close hook, since GPUI is in the middle of a message there. The hook sends `Event::Hide`.
- A focused input on the generated page, such as Home's search, is not under the root, so its shortcuts stay dead until a click elsewhere.
- Ctrl+F does nothing on a page that is no note, or under the palette, the diagram viewer or a menu. In the note's editor it opens the editor's own search. Otherwise it opens the find card.
- The sidebar's filter field folds (`fold_filter`) when the left button is released outside the sidebar's header and the field, or when the field loses focus. The press only notes itself (`filter_pressed_out`); `filter_released_out` folds, because folding at the press moved the tree and the row under the pointer was never clicked. A press that began in the field and was dragged out leaves it shown. Another button folds at once.
- GPUI paints the theme background over the whole window and would hide the backdrop. `main` clears it after the window opens.
- On quit the app does not wait for the backend: GPUI waits only 200 ms for the quit hook.
- GPUI may end the process before `main` drops the telemetry guard, so the quit hook flushes it.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
