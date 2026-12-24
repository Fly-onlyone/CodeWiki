---
tags: [core, codelore-app, module]
---

# Win32 Module

> The Win32 calls GPUI has no way to make.

## What it does

GPUI, the UI toolkit, cannot do a few things Windows needs: hide a window to the tray, keep the tray icon alive on Alt+F4, read the mouse wheel setting, let a second launch take the foreground, catch Ctrl+C from an IDE's Stop button, draw the tray icon's menu dark when the theme is dark, and put the app's process in efficiency mode while it is idle. This module does them with raw Win32 calls. It also reads and writes Windows shortcut files (`.lnk`), which [[Legacy Entries Module]] uses to move the shortcuts of an older CodeWiki install over to CodeLore.

It is the only module of the workspace allowed to use `unsafe`. Each call sits behind a safe function, and each has a SAFETY comment that says what it needs.

## Source

- `crates/codelore-app/src/win32.rs` — module `codelore_app::win32`

## How it works

`hwnd` turns a GPUI `Window` into an `Hwnd`, a small wrapper that only this function can make. Every other window call takes an `Hwnd`, which is how the safe functions know the window is real. `hide`, `show`, `is_visible`, `is_minimized` and `is_foreground` call `ShowWindow`, `IsWindowVisible`, `IsIconic` and `GetForegroundWindow`.

`set_efficiency_mode(on)` changes the current process in two ways: execution-speed power throttling (EcoQoS) with `SetProcessInformation`, and the priority class with `SetPriorityClass`, idle when on and normal when off. Off also clears the throttling mask. [[Efficiency Module]] calls it when the app turns idle or wakes. A refusal is only logged. Processes started afterwards inherit the idle priority, so the backend names its own.

`keep_open` swaps the window procedure of the tray icon's hidden window for `tray_procedure`. That procedure answers `WM_CLOSE` with 0 and passes every other message to the old procedure, saved in `TRAY_PROCEDURE`.

`on_console_stop` stores a callback in `CONSOLE_STOP` and registers `console_handler`. On Ctrl+C or Ctrl+Break the handler calls the callback and reports the event as handled. `main` passes a callback that sends `Event::Quit`, so the normal quit hook runs.

`prefer_menu_mode(dark)` makes the menus Windows draws for this process dark or light. The first call looks up two unnamed exports of `uxtheme.dll` by number, `SetPreferredAppMode` and `FlushMenuThemes`, and keeps the result in `MENU_MODE`. Where the build is older than Windows 10 1903, or the lookup fails, the menus stay light and one warning is logged.

`read_shortcut` and `write_shortcut` set up COM on the calling thread (`Com`), make the shell's link object, and read or write the target, arguments, working folder and description of a `.lnk` file.

`small_icon_size`, `wheel_scroll_lines` and `allow_foreground` read a system setting or pass a process id by value. The first two fall back to 16 and 3 when the call fails.

## Items

- `pub struct Hwnd` — A window of this process, as Windows names it. Only `hwnd` makes one, from a window GPUI has open, so the name is that of a real window for as long as that window lives. The app's one window lives as long as the app.
- `pub fn hwnd(window: &Window) -> Option<Hwnd>` — what Windows calls `window`.
- `pub fn hide(window: Hwnd)` — take the window off the screen and off the taskbar. It keeps everything: its place, its page, what was typed.
- `pub fn show(window: Hwnd)` — put a window that `hide` took away back where it was. It does not bring it to the front; GPUI's `activate_window` does.
- `pub fn is_visible(window: Hwnd) -> bool` — whether the window is on screen, minimized or not; false once hidden.
- `pub fn is_minimized(window: Hwnd) -> bool` — whether the window is minimized to the taskbar.
- `pub fn is_foreground(window: Hwnd) -> bool` — whether the window is the one the user works in: the foreground window. A window on screen behind another is not.
- `pub fn set_efficiency_mode(on: bool)` — put this process in Windows' efficiency mode, or take it out: what Task Manager's "Efficiency mode" sets. On, Windows runs the process on its most frugal cores and speeds (EcoQoS) and after every other process (idle priority). Off, both go back to what Windows decides by itself. A process this one starts after would get the idle priority as well, so whatever it starts names its own (`cl_client::spawn_backend`). A failure changes nothing but the speed, so it is only logged.
- `static TRAY_PROCEDURE: AtomicIsize` — the window procedure the tray icon's window had before `keep_open` replaced it; 0 until then.
- `pub fn keep_open(window: HWND)` — make the window behind the tray icon ignore a request to close. The tray icon lives in a window of its own that never shows. Opening the icon's menu makes that window the one that has the keyboard, and it stays so after the menu closes. Alt+F4 then goes to it. Windows' own answer to that is to destroy the window, and the icon went with it while the app ran on, with nothing left on screen to reach it by. The window must end only when the icon is dropped, which destroys it directly and asks nobody. `window` is what `TrayIcon::window_handle` returns: a window of this process that lives as long as the icon. Call this once, from the thread that made the icon, before that thread handles another message.
- `pub fn small_icon_size() -> u32` — the side of a small icon, as in the notification area, in pixels on the main screen.
- `pub fn wheel_scroll_lines() -> u32` — how many lines one notch of the mouse wheel scrolls, as set in Windows. GPUI reports a notch as that many lines; zoom counts notches.
- `pub fn prefer_menu_mode(dark: bool)` — draw the menus Windows draws for this process dark or light: the tray icon's menu, which `tray-icon` shows with `TrackPopupMenu` and which follows nothing of GPUI. Call it with the theme's mode, at the start and after each change of theme; the next menu opened takes it. The mode is the whole process's. Windows has no documented call for it: these are `SetPreferredAppMode` and `FlushMenuThemes`, exports 135 and 136 of `uxtheme.dll`, found by number, as Notepad++ (`DarkMode.cpp`), ysc3839's win32-darkmode (`DarkMode.h`) and gpui-component's native menu (`native_menu/windows.rs`, the text fields' Cut/Copy/Paste menu) call them. Where they are missing, or the build is older than 1903, the menus stay light and one warning is logged.
- `pub fn allow_foreground(pid: u32)` — let the process `pid` bring one of its windows to the front. Windows lets only the process the user is working with take the foreground. A second launch of the app is that process: the user has just started it. It hands its request to the app that is already running, and that one, in the background until now, could only flash its taskbar button. The second launch calls this first, with the running app's id. It fails when this process may not take the foreground either; the window then flashes, which is all that can be done.
- `static CONSOLE_STOP: OnceLock<Box<dyn Fn() + Send + Sync>>` — what `on_console_stop` was given; unset until then.
- `pub fn on_console_stop(stop: impl Fn() + Send + Sync + 'static)` — call `stop` when the console the app runs in sends Ctrl+C or Ctrl+Break, as an IDE's Stop button does, instead of letting Windows end the process. Windows' own answer ends the process at once, with exit code 0xc000013a. That skips `on_app_quit`, so the backend is never asked to stop: started with no console, it never sees the Ctrl+C and runs on, serving the old build and keeping its file locked. `stop` runs on a thread Windows makes for the event; it should hand the request over and return. A release build has no console, so there the handler never runs. The first call counts; later ones do nothing.
- `pub struct Shortcut` — what a shortcut (`.lnk`) holds, of what the app reads and writes.
- `struct Com` — COM, set up on this thread for as long as it lives. A thread that already has it, in either model, keeps its own: each successful call is matched by one `CoUninitialize`, and a failed one by none.
- `pub fn read_shortcut(path: &Path) -> Result<Shortcut, String>` — read the shortcut at `path`.
- `pub fn write_shortcut(path: &Path, shortcut: &Shortcut) -> Result<(), String>` — write `shortcut` to `path`, over a file that is there.

And 13 more items.

## Used by

- [[codelore-app]] — from `AppView`, `assemble`, `listen`, `main`
- [[Legacy Entries Module]] — from `ShortcutMove`, `move_shortcut`, `shortcut_move`
- [[Efficiency Module]] — from `init`, `settle`
- [[Backdrop Module]] — from `render`
- [[Instance Module]] — from `hand_over`
- [[Themes Module]] — from `apply`
- [[Tray Module]] — from `new`

## Tested by

4 tests inline in `crates/codelore-app/src/win32.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app win32::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/win32.rs` cover the dark-menu feature and the shortcut files.

- A dark theme maps to the force-dark mode and a light theme to the force-light mode.
- `has_preferred_app_mode` is false before Windows 10 1903, including build 17763 where the same export number is another function, and true from build 18362 on.
- On the Windows that runs the tests, the two `uxtheme.dll` exports are found, and calling `prefer_menu_mode` with true and then false neither fails nor ends the process.
- A shortcut written to a temporary folder reads back with the same target, arguments, working folder and description, and reading a file that is not there is an error.

The index also lists `crates/codelore-app/src/app/tests.rs`, but that file calls nothing here: its window checks work on sizes and rules, not on a real window.

Everything else is unprotected. No test hides, shows or reads a window, so those functions are checked only by running the app. Nothing tests `set_efficiency_mode`, `keep_open` against Alt+F4, `on_console_stop` against Ctrl+C, `allow_foreground`, or the fallbacks of `small_icon_size` and `wheel_scroll_lines`. The menu test proves the calls run, not that the menu is drawn dark. The shortcut test does not cover a long path, a shortcut with variables in it, or a thread that already has COM in the other model.

## Gotchas

- `show` and `hide` make Windows call back into GPUI before they return. Call them from the app's event task between updates, never inside a GPUI update.
- `show` does not bring the window to the front. GPUI's `activate_window` does that.
- Call `keep_open` once, on the thread that made the tray icon, before that thread handles another message. The saved old procedure must be stored before any message reaches the new one.
- Without `keep_open`, Alt+F4 on the tray window destroys it and the icon vanishes while the app keeps running.
- `on_console_stop`: the first call wins; later calls do nothing. The callback runs on a thread Windows makes, so hand the request over and return. Release builds have no console, so it never fires there. Without it, Ctrl+C ends the process at once (exit code 0xc000013a), skips the quit hook, and leaves the backend running with its file locked.
- `prefer_menu_mode` relies on undocumented exports found by number. The mode is the whole process's, and the next menu opened takes it. A menu already open does not change.
- `allow_foreground` can fail. Then the window only flashes in the taskbar.
- The shortcut functions need no setup from the caller: each sets up COM on its thread and undoes it, unless the thread already had COM, which it keeps.

## See also

- [[_index]]
- [[codelore-app]]
