---
tags: [core, codelore-app, module]
---

# Win32 Module

> The Win32 calls GPUI has no way to make.

## What it does

GPUI, the UI toolkit, cannot do a few things Windows needs: hide a window to the tray, keep the tray icon alive on Alt+F4, read the mouse wheel setting, let a second launch take the foreground, catch Ctrl+C from an IDE's Stop button, draw the tray icon's menu dark when the theme is dark, let Windows save power on the app's process while it is idle, and bring a window back that lies beside every screen. It also keeps GPUI drawing after a window was minimized, which GPUI 0.3.0 can stop doing for good. This module does them with raw Win32 calls. It also reads and writes Windows shortcut files (`.lnk`), which [[Legacy Entries Module]] uses to move the shortcuts of an older CodeWiki install over to CodeLore.

It is the only module of the workspace allowed to use `unsafe`. Each call sits behind a safe function, and each has a SAFETY comment that says what it needs.

## Source

- `crates/codelore-app/src/win32.rs` — module `codelore_app::win32`

## How it works

`hwnd` turns a GPUI `Window` into an `Hwnd`, a small wrapper that only this function can make. Every other window call takes an `Hwnd`, which is how the safe functions know the window is real.

`set_efficiency_mode(on)` sets or clears execution-speed power throttling (EcoQoS). `main` calls `set_normal_priority` once, because a process inherits a low priority from the one that starts it.

`put_in_front` puts a window procedure before the one a window has, and `hand_on` passes messages to the old one. Two users:

- `keep_open`: `tray_procedure` answers `WM_CLOSE` of the tray icon's hidden window with 0.
- `keep_drawing`: `window_procedure` counts for the app's window how often GPUI is told a size (`times_told`). A repeated "minimized" is dropped, since GPUI 0.3.0 would lose its frame callback. The first size after it is told twice, since GPUI resizes its picture only at the second.

`keep_on_screen` runs before the app shows the window, and after an activation beside every screen: the taskbar restores it without telling the app. `place_to_show` decides from its rectangle, the place it is restored to, and the screens. One that shows less than 40 pixels goes to `first_place` of `main.rs`. A minimized or maximized one keeps its own place when that is on a screen. Windows moves no maximized window, so that one is restored first and maximized again. With no screen on, it stays.

`on_console_stop` stores a callback that `console_handler` calls on Ctrl+C or Ctrl+Break, so the normal quit hook runs.

`prefer_menu_mode(dark)` makes this process's menus dark or light, through two unnamed exports of `uxtheme.dll`. Before Windows 10 1903, or when the lookup fails, they stay light.

`read_shortcut` and `write_shortcut` set up COM (`Com`) and read or write a `.lnk` file.

`small_icon_size` and `wheel_scroll_lines` fall back to 16 and 3 when Windows does not answer.

## Items

- `pub fn hwnd(window: &Window) -> Option<Hwnd>` — what Windows calls `window`.
- `pub fn hide(window: Hwnd)` — take the window off the screen and off the taskbar. It keeps everything: its place, its page, what was typed.
- `pub fn show(window: Hwnd)` — put a window that `hide` took away back where it was. It does not bring it to the front; GPUI's `activate_window` does.
- `pub fn is_visible(window: Hwnd) -> bool` — whether the window is on screen, minimized or not; false once hidden.
- `pub fn is_minimized(window: Hwnd) -> bool` — whether the window is minimized to the taskbar.
- `pub fn is_on_a_screen(window: Hwnd) -> bool` — whether the window lies on a screen, so that someone can see it. One can be "visible" to Windows and lie beside every screen (`keep_on_screen`).
- `pub struct Area` — A rectangle in the pixels of the screens, as Windows counts them over all of them: the main screen's left top corner is at 0, 0.
- `pub fn main_work_area() -> Option<Area>` — the main screen without its taskbar.
- `pub fn keep_on_screen(window: Hwnd, home: Area)` — move a window that lies beside every screen to `home`, on the main one; any other stays. Call before a window is shown again, and when it was activated, since the taskbar restores it without the app. A window gets there when its monitor was unplugged. It was also seen after the app had hung: its normal place had become -32000, -32000, where Windows keeps minimized windows, and no click brought it back.
- `pub fn set_efficiency_mode(on: bool)` — put this process in Windows' efficiency mode, or take it out. On, Windows runs the process on its most frugal cores and speeds (EcoQoS). Off, it decides by itself again. A failure changes nothing but the speed, so it is only logged. The priority stays as it is, unlike with Task Manager's "Efficiency mode", which lowers it as well. Never lower it here, not even to "below normal": while programs of normal priority keep every core busy, a process below them gets no time, without an end. The window then hangs, and the app cannot wake either, because leaving this mode takes processor time of its own. Up to 0.11.2 the idle app had idle priority, and beside a virtual machine it left a folder handed to it waiting for two minutes.
- `pub fn set_normal_priority()` — give this process normal priority. Call once, when the program starts: a process inherits a low priority from the one that starts it, and a CodeLore up to 0.11.2 has idle priority while nobody uses it. Why the app must not run below normal says `set_efficiency_mode`.
- `pub fn keep_drawing(window: Hwnd)` — keep GPUI drawing the app's window after it was minimized. GPUI 0.3.0 puts its frame callback aside when it is told that the window is minimized. Told so twice, which Windows does when the screens change meanwhile, it puts nothing aside in its place and never draws the window again: it takes clicks and keys and shows its last picture until the app ends (https://github.com/zed-industries/gpui/issues/1089). It also keeps the size of its picture when the window is restored to another one (https://github.com/zed-industries/gpui/pull/492). Remove this when the GPUI in use has both repairs. Call it once, for the app's one window, from the thread that made it.
- `pub fn keep_open(window: HWND)` — make the window behind the tray icon ignore a request to close. The tray icon lives in a window of its own that never shows. Opening the icon's menu makes that window the one that has the keyboard, and it stays so after the menu closes. Alt+F4 then goes to it. Windows' own answer to that is to destroy the window, and the icon went with it while the app ran on, with nothing left on screen to reach it by. The window must end only when the icon is dropped, which destroys it directly and asks nobody. `window` is what `TrayIcon::window_handle` returns: a window of this process that lives as long as the icon. Call this once, from the thread that made the icon, before that thread handles another message.
- `pub fn small_icon_size() -> u32` — the side of a small icon, as in the notification area, in pixels on the main screen.
- `pub fn wheel_scroll_lines() -> u32` — how many lines one notch of the mouse wheel scrolls, as set in Windows. GPUI reports a notch as that many lines; zoom counts notches.
- `pub fn prefer_menu_mode(dark: bool)` — draw the menus Windows draws for this process dark or light: the tray icon's menu, which `tray-icon` shows with `TrackPopupMenu` and which follows nothing of GPUI. Call it with the theme's mode, at the start and after each change of theme; the next menu opened takes it. The mode is the whole process's. Windows has no documented call for it: these are `SetPreferredAppMode` and `FlushMenuThemes`, exports 135 and 136 of `uxtheme.dll`, found by number, as Notepad++ (`DarkMode.cpp`), ysc3839's win32-darkmode (`DarkMode.h`) and gpui-component's native menu (`native_menu/windows.rs`, the text fields' Cut/Copy/Paste menu) call them. Where they are missing, or the build is older than 1903, the menus stay light and one warning is logged.
- `pub fn allow_foreground(pid: u32)` — let the process `pid` bring one of its windows to the front. Windows lets only the process the user is working with take the foreground. A second launch of the app is that process: the user has just started it. It hands its request to the app that is already running, and that one, in the background until now, could only flash its taskbar button. The second launch calls this first, with the running app's id. It fails when this process may not take the foreground either; the window then flashes, which is all that can be done.
- `pub fn on_console_stop(stop: impl Fn() + Send + Sync + 'static)` — call `stop` when the console the app runs in sends Ctrl+C or Ctrl+Break, as an IDE's Stop button does, instead of letting Windows end the process. Windows' own answer ends the process at once, with exit code 0xc000013a. That skips `on_app_quit`, so the backend is never asked to stop: started with no console, it never sees the Ctrl+C and runs on, serving the old build and keeping its file locked. `stop` runs on a thread Windows makes for the event; it should hand the request over and return. A release build has no console, so there the handler never runs. The first call counts; later ones do nothing.
- `pub fn read_shortcut(path: &Path) -> Result<Shortcut, String>` — read the shortcut at `path`.
- `pub fn write_shortcut(path: &Path, shortcut: &Shortcut) -> Result<(), String>` — write `shortcut` to `path`, over a file that is there.

And 29 more items.

## Used by

- [[codelore-app]] — from `AppView`, `assemble`, `first_place`, `in_screen_pixels`
- [[Legacy Entries Module]] — from `ShortcutMove`, `move_shortcut`, `shortcut_move`
- [[Efficiency Module]] — from `init`, `settle`
- [[Backdrop Module]] — from `render`
- [[Instance Module]] — from `hand_over`
- [[Themes Module]] — from `apply`
- [[Tray Module]] — from `new`

## Tested by

12 tests inline in `crates/codelore-app/src/win32.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app win32::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/win32.rs` run real Windows calls.

- Efficiency mode sets EcoQoS and leaves the priority normal, and a process that inherited idle priority gets the normal one.
- An idle program answers within a second while every core is busy. The test starts itself a second time as that program. With idle priority the answer took five seconds on a GitHub runner.
- A window told several times that it is minimized hears it once, and hears twice that it is back. A plain window stands in for GPUI's.
- A window beside every screen goes home; one on a screen, half off it, or with no screen on stays. A real hidden window is moved and then left alone, and a lost maximized one is maximized on a screen again and keeps its own place.
- A theme maps to its menu mode, the mode is used from Windows 10 1903 on, and the calls behind it are found and run.
- A shortcut reads back as it was written, and a missing file is an error.

`crates/codelore-app/src/app/tests.rs` holds the scaling of the first place to a screen's own pixels and which events wake the app.

Unprotected: that GPUI itself keeps drawing behind `keep_drawing`, the placement of a minimized window, the check after an activation (the guest case LW1 holds both), `keep_open` against Alt+F4, `on_console_stop` against Ctrl+C, `allow_foreground`, and the two fallback values. The menu test proves the calls run, not that the menu is drawn dark.

## Gotchas

- `show` and `hide` make Windows call back into GPUI before they return. Call them from the app's event task between updates, never inside a GPUI update.
- Never lower the priority of the process, not even to "below normal": on a busy computer it then gets no time, and the window hangs.
- `keep_drawing` repairs GPUI 0.3.0 from outside. Its comment names the two upstream changes that make it needless. It serves one window, because its state is static.
- "Visible" to Windows does not mean on a screen. `is_on_a_screen` tells.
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
