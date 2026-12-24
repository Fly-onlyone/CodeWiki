---
tags: [architecture, flow]
---

# codelore-app Startup Flow

> Call sequence from the `main` entry point of `codelore-app` across 13 parts of the codebase.

## Source

- `crates/codelore-app/src/main.rs` — entry point

## How it works

```mermaid
sequenceDiagram
    autonumber
    participant p0 as codelore-app
    participant p1 as Paths Module
    participant p2 as Env Module
    participant p3 as Prefs Module
    participant p4 as Logs Module
    participant p5 as cl-telemetry
    participant p6 as Instance Module
    participant p7 as Startup Module
    participant p8 as Win32 Module
    participant p9 as Glass Module
    participant p10 as Themes Module
    participant p11 as Motion Module
    participant p12 as Backdrop Module
    p0->>p1: move_legacy_folders_patiently()
    p0->>p2: var()
    p0->>p3: read()
    p0->>p4: level_named()
    p0->>p5: init()
    p0->>p6: acquire()
    p0->>p7: launch()
    p0->>p6: hold()
    p0->>p8: on_console_stop()
    p5->>p4: init_with()
    p0->>p9: lend()
    p0->>p10: lend()
    p0->>p11: init()
    p0->>p12: init()
```

`main` in `crates/codelore-app/src/main.rs` starts the desktop app. The diagram shows the calls that leave the file. In words, in order:

1. It renames the data folders of the old CodeWiki name to CodeLore's (`move_legacy_folders_patiently`). It waits and tries again, because the updater of CodeWiki 0.10 starts the new app before the old one has ended.
2. It reads the motion factor from `CODELORE_MOTION_SCALE` and hands it to the `mui` module, before anything moves.
3. It reads the log level from the settings, unless `CODELORE_LOG` names another, and starts `cl_telemetry::init` under the name `app`. That sets up the log file and error reports.
4. It takes the single-instance slot (`instance::acquire`). If another app is running, this launch hands its request over and returns with no window.
5. It asks Windows to tell it when a console stops, so a stop from an IDE quits the app as the tray's Quit does.
6. It builds the GPUI application with the app's assets and runs it. `init_app` registers the `mui` host (glass and brand colors), then the motion, backdrop, tab, font, theme and zoom setup, then the key bindings.
7. `open_main_window` opens the window, sized to fit the part of the screen the taskbar leaves free, and builds the app's view. Closing the window hides it when a tray icon exists.

On quit, the app handler releases the instance slot, flushes the error reports, and stops its backends in the quit's own future. `cl_client::stop_on_quit` has 150 ms of the 200 ms GPUI gives. The stop is skipped when the backend is a remote one or an update is being installed.

## Depends on

- [[codelore-app]]
- [[Paths Module]]
- [[Env Module]]
- [[Prefs Module]]
- [[Logs Module]]
- [[cl-telemetry]]
- [[Instance Module]]
- [[Startup Module]]
- [[Win32 Module]]
- [[Glass Module]]
- [[Themes Module]]
- [[Motion Module]]
- [[Backdrop Module]]

## Gotchas

- The order inside `init_app` matters. The fonts come before any theme, and zoom comes after the themes because it takes their sizes as the sizes at 100%.
- A second launch ends in step 4 without opening a window. Everything after it runs in the first app only.
- The app does not link the engine crates. Everything else it needs comes from the backend over HTTP, except its own update (`cl-update`).
- A start for the tray (`--tray`) builds the window but does not show it or take the focus.
- The quit budget is 150 ms because GPUI gives every quit handler 200 ms together. A backend this app started that does not agree to stop in time is ended; one another program started is only asked, and a slow machine may drop that request.
- While a tray icon exists, closing the window only hides it, so unsaved edits stay. Without a tray icon, closing ends the app, unless unsaved edits keep the window open.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
