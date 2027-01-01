//! The Win32 calls GPUI has no way to make. This is the only module of the
//! workspace with `unsafe` code: keep every such call here, behind a safe
//! function that says what it needs.
//!
//! [`show`] and [`hide`] make Windows call back into GPUI before they
//! return (it tells the window that it is shown or hidden, and may ask it to
//! draw). Call them only from where GPUI is not in the middle of something:
//! the app's event task, between two updates, never inside one.

#![allow(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetForegroundWindow,
    GetSystemMetrics, GetWindowPlacement, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed,
    SIZE_MAXIMIZED, SIZE_MINIMIZED, SIZE_RESTORED, SM_CXSMICON, SPI_GETWHEELSCROLLLINES,
    SPI_GETWORKAREA, SW_HIDE, SW_SHOW, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, SWP_NOACTIVATE,
    SWP_NOZORDER, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, ShowWindow,
    SystemParametersInfoW, WINDOWPLACEMENT, WM_CLOSE, WM_SIZE, WNDPROC,
};

/// A window of this process, as Windows names it. Only [`hwnd`] makes one,
/// from a window GPUI has open, so the name is that of a real window for as
/// long as that window lives. The app's one window lives as long as the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hwnd(isize);

impl Hwnd {
    fn raw(self) -> HWND {
        self.0 as HWND
    }
}

/// What Windows calls `window`.
pub fn hwnd(window: &Window) -> Option<Hwnd> {
    // `Window` has a method of its own with this name, which returns GPUI's
    // handle; the trait's is the one that names the system's window.
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Some(Hwnd(handle.hwnd.get())),
        _ => None,
    }
}

/// Take the window off the screen and off the taskbar. It keeps everything:
/// its place, its page, what was typed.
pub fn hide(window: Hwnd) {
    // SAFETY: `window` names a window of this process (see `Hwnd`). The call
    // changes whether it shows and touches no memory of ours.
    unsafe { ShowWindow(window.raw(), SW_HIDE) };
}

/// Put a window that [`hide`] took away back where it was. It does not
/// bring it to the front; GPUI's `activate_window` does.
pub fn show(window: Hwnd) {
    // SAFETY: as for `hide`.
    unsafe { ShowWindow(window.raw(), SW_SHOW) };
}

/// Whether the window is on screen, minimized or not; false once hidden.
pub fn is_visible(window: Hwnd) -> bool {
    // SAFETY: as for `hide`; the call only reads the window's state.
    unsafe { IsWindowVisible(window.raw()) != 0 }
}

/// Whether the window is minimized to the taskbar.
pub fn is_minimized(window: Hwnd) -> bool {
    // SAFETY: as for `hide`; the call only reads the window's state.
    unsafe { IsIconic(window.raw()) != 0 }
}

/// Whether the window lies on a screen, so that someone can see it. One can be
/// "visible" to Windows and lie beside every screen ([`keep_on_screen`]).
pub fn is_on_a_screen(window: Hwnd) -> bool {
    let mut rect = RECT::default();
    // SAFETY: as for `hide`; the call writes one `RECT` to `rect`, which lives
    // until it returns.
    let read = unsafe { GetWindowRect(window.raw(), &mut rect) } != 0;
    read && screens().iter().any(|s| Area::from(rect).shows_on(*s))
}

/// How much of a window, across and down, must lie on a screen to count: more
/// than its invisible border, which reaches a few pixels onto the next screen.
const LEAST_SHOWN: i32 = 40;

/// A rectangle in the pixels of the screens, as Windows counts them over all
/// of them: the main screen's left top corner is at 0, 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    fn shows_on(self, screen: Area) -> bool {
        let across = self.right.min(screen.right) - self.left.max(screen.left);
        let down = self.bottom.min(screen.bottom) - self.top.max(screen.top);
        across >= LEAST_SHOWN && down >= LEAST_SHOWN
    }

    fn moved(self, x: i32, y: i32) -> Area {
        Area {
            left: self.left + x,
            top: self.top + y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }
}

impl From<RECT> for Area {
    fn from(rect: RECT) -> Self {
        Area {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }
}

/// Where a window goes that is about to be shown: `home` when it would show
/// on none of `screens`, and `None` when it can stay. `now` is where it is,
/// or `None` while it is minimized and so has no place of its own; `restored`
/// is where Windows puts one that is minimized or maximized, `None` for any
/// other. With no screen at all, as while the only one is turned off, nothing
/// can be said, and it stays.
fn place_to_show(
    now: Option<Area>,
    restored: Option<Area>,
    screens: &[Area],
    home: Area,
) -> Option<Area> {
    let seen = |area: Area| screens.iter().any(|screen| area.shows_on(*screen));
    let lost = !(now.is_none_or(seen) && restored.is_none_or(seen));
    (lost && !screens.is_empty()).then_some(home)
}

/// The main screen without its taskbar.
pub fn main_work_area() -> Option<Area> {
    let mut rect = RECT::default();
    // SAFETY: the call writes one `RECT` to `rect`, which lives until it
    // returns.
    let read = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut rect).cast(), 0) } != 0;
    read.then(|| rect.into())
}

/// Every screen that is on.
fn screens() -> Vec<Area> {
    /// Called by Windows with each screen's rectangle.
    unsafe extern "system" fn add(
        _: HMONITOR,
        _: HDC,
        rect: *mut RECT,
        list: LPARAM,
    ) -> windows_sys::core::BOOL {
        // SAFETY: `list` is the vector `screens` passes below, which nothing
        // else uses until `EnumDisplayMonitors` returns; `rect` is a
        // rectangle of Windows' that is valid during this call.
        unsafe { (*(list as *mut Vec<Area>)).push((*rect).into()) };
        1
    }
    let mut list: Vec<Area> = Vec::new();
    // SAFETY: `add` runs only during this call, on this thread, and gets the
    // address of `list`, which outlives it. No device context and no clip
    // rectangle mean every screen.
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(add),
            (&raw mut list) as LPARAM,
        )
    };
    list
}

/// Move a window that lies beside every screen to `home`, on the main one;
/// any other stays. Call before a window is shown again, and when it was
/// activated, since the taskbar restores it without the app.
///
/// A window gets there when its monitor was unplugged. It was also seen after
/// the app had hung: its normal place had become -32000, -32000, where
/// Windows keeps minimized windows, and no click brought it back.
pub fn keep_on_screen(window: Hwnd, home: Area) {
    let mut rect = RECT::default();
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: as for `hide`; each call writes one struct of its own, and both
    // live until the calls return.
    let read = unsafe {
        GetWindowRect(window.raw(), &mut rect) != 0
            && GetWindowPlacement(window.raw(), &mut placement) != 0
    };
    let Some(work) = main_work_area().filter(|_| read) else {
        return;
    };
    let minimized = is_minimized(window);
    // SAFETY: as for `hide`; the call only reads the window's state.
    let maximized = unsafe { IsZoomed(window.raw()) } != 0;
    let now = (!minimized).then(|| rect.into());
    // A placement counts from the corner of the main screen's work area. That
    // of a window snapped to a side may be stale, and moving the window for it
    // would undo the snap.
    let restored = (minimized || maximized)
        .then(|| Area::from(placement.rcNormalPosition).moved(work.left, work.top));
    let screens = screens();
    let Some(place) = place_to_show(now, restored, &screens, home) else {
        return;
    };
    log::warn!("the window lay beside every screen, at {now:?}, restored {restored:?}: moved back");
    if minimized || maximized {
        // It stays minimized or maximized, and is restored to its own place,
        // or to `place` when that is lost as well.
        let seen = |area: &Area| screens.iter().any(|screen| area.shows_on(*screen));
        let place = restored.filter(seen).unwrap_or(place);
        let place = place.moved(-work.left, -work.top);
        placement.rcNormalPosition = RECT {
            left: place.left,
            top: place.top,
            right: place.right,
            bottom: place.bottom,
        };
        // Windows moves no window that is maximized already, so one that
        // cannot be seen is restored there first and maximized on that screen
        // again. One that can be seen stays on its screen.
        let again = now.is_some_and(|area| !seen(&area));
        if again {
            placement.showCmd = SW_SHOWNORMAL as u32;
        }
        // SAFETY: as for `hide`; the first call reads `placement`, which lives
        // until it returns, and the second takes numbers only.
        unsafe {
            SetWindowPlacement(window.raw(), &placement);
            if again {
                ShowWindow(window.raw(), SW_SHOWMAXIMIZED);
            }
        }
        return;
    }
    // Twice: on the way to a screen of another scale the window is resized to
    // fit that scale, and only the second call gives it the size asked for.
    for _ in 0..2 {
        // SAFETY: as for `hide`; the call takes numbers only.
        unsafe {
            SetWindowPos(
                window.raw(),
                std::ptr::null_mut(),
                place.left,
                place.top,
                place.right - place.left,
                place.bottom - place.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }
}

/// Whether the window is the one the user works in: the foreground window.
/// A window on screen behind another is not.
pub fn is_foreground(window: Hwnd) -> bool {
    // SAFETY: the call takes no argument and only reads which window is in
    // front; the handle it returns is compared, never used.
    unsafe { GetForegroundWindow() == window.raw() }
}

/// Put this process in Windows' efficiency mode, or take it out. On, Windows
/// runs the process on its most frugal cores and speeds (EcoQoS). Off, it
/// decides by itself again. A failure changes nothing but the speed, so it is
/// only logged.
///
/// The priority stays as it is, unlike with Task Manager's "Efficiency mode",
/// which lowers it as well. Never lower it here, not even to "below normal":
/// while programs of normal priority keep every core busy, a process below
/// them gets no time, without an end. The window then hangs, and the app
/// cannot wake either, because leaving this mode takes processor time of its
/// own. Up to 0.11.2 the idle app had idle priority, and beside a virtual
/// machine it left a folder handed to it waiting for two minutes.
pub fn set_efficiency_mode(on: bool) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, SetProcessInformation,
    };
    let throttling = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // Off: control nothing, and Windows decides again.
        ControlMask: if on {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
        StateMask: if on {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    // SAFETY: `GetCurrentProcess` returns a pseudo handle that needs no
    // closing. `SetProcessInformation` reads exactly the size given from
    // `throttling`, which lives until the call returns.
    let throttled = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const throttling).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    } != 0;
    if !throttled {
        log::warn!(
            "Windows refused the efficiency mode's power setting: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// Give this process normal priority. Call once, when the program starts: a
/// process inherits a low priority from the one that starts it, and a
/// CodeLore up to 0.11.2 has idle priority while nobody uses it. Why the app
/// must not run below normal says [`set_efficiency_mode`].
pub fn set_normal_priority() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, NORMAL_PRIORITY_CLASS, SetPriorityClass,
    };
    // SAFETY: `GetCurrentProcess` returns a pseudo handle that needs no
    // closing; the call takes no memory of ours.
    if unsafe { SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS) } == 0 {
        log::warn!(
            "Windows refused the normal priority: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// A window procedure, which Windows calls with each message of a window.
type Procedure = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// Put `procedure` in front of the one `window` has, which goes into `slot`
/// for [`hand_on`]. Returns whether Windows took it.
///
/// `window` is a live window of this process, and the caller is on the thread
/// that made it. `procedure` serves this window alone.
fn put_in_front(window: HWND, procedure: Procedure, slot: &AtomicIsize) -> bool {
    // SAFETY: `window` is a live window of this process (see above), and
    // `procedure` has the signature Windows asks of a window procedure. The
    // call returns the procedure it replaces. No message reaches the new one
    // before that is stored: messages for the window are handled on this
    // thread, which handles none until this function has returned.
    let previous = unsafe { SetWindowLongPtrW(window, GWLP_WNDPROC, procedure as usize as isize) };
    if previous != 0 {
        slot.store(previous, Ordering::Relaxed);
    }
    previous != 0
}

/// Give a message to the procedure the window had before [`put_in_front`].
///
/// # Safety
///
/// Call it only from the procedure that was put in front with this `slot`,
/// with the message Windows called that one with.
unsafe fn hand_on(
    slot: &AtomicIsize,
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let previous = slot.load(Ordering::Relaxed);
    // SAFETY: the message is one Windows sent to `window` (see above).
    // `previous` is 0, or the value `SetWindowLongPtrW` returned for that
    // window's procedure, which is a window procedure by that function's
    // contract; `WNDPROC` is an optional pointer to one and has the size of
    // `isize`.
    unsafe {
        match std::mem::transmute::<isize, WNDPROC>(previous) {
            Some(procedure) => CallWindowProcW(Some(procedure), window, message, wparam, lparam),
            None => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

/// GPUI's window procedure of the app's window, once [`keep_drawing`]
/// replaced it; 0 until then.
static WINDOW_PROCEDURE: AtomicIsize = AtomicIsize::new(0);
/// Whether the last size GPUI was told is that of a minimized window.
static TOLD_MINIMIZED: AtomicBool = AtomicBool::new(false);

/// Keep GPUI drawing the app's window after it was minimized.
///
/// GPUI 0.3.0 puts its frame callback aside when it is told that the window
/// is minimized. Told so twice, which Windows does when the screens change
/// meanwhile, it puts nothing aside in its place and never draws the window
/// again: it takes clicks and keys and shows its last picture until the app
/// ends (https://github.com/zed-industries/gpui/issues/1089). It also keeps
/// the size of its picture when the window is restored to another one
/// (https://github.com/zed-industries/gpui/pull/492). Remove this when the
/// GPUI in use has both repairs.
///
/// Call it once, for the app's one window, from the thread that made it.
pub fn keep_drawing(window: Hwnd) {
    if !put_in_front(window.raw(), window_procedure, &WINDOW_PROCEDURE) {
        log::warn!("the window keeps GPUI's own answer to being minimized");
    }
}

/// How often GPUI is told a size of the kind `kind` (`SIZE_*`), when the last
/// one it was told was a minimized window's if `minimized`. Not at all when it
/// knows; twice after a minimized one, because it only takes its callback back
/// at the first and resizes its picture at the next.
fn times_told(kind: u32, minimized: bool) -> usize {
    match kind {
        SIZE_MINIMIZED if minimized => 0,
        SIZE_RESTORED | SIZE_MAXIMIZED if minimized => 2,
        _ => 1,
    }
}

/// The app's window procedure after [`keep_drawing`].
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut times = 1;
    if message == WM_SIZE {
        let kind = wparam as u32;
        times = times_told(kind, TOLD_MINIMIZED.load(Ordering::Relaxed));
        if matches!(kind, SIZE_MINIMIZED | SIZE_RESTORED | SIZE_MAXIMIZED) {
            TOLD_MINIMIZED.store(kind == SIZE_MINIMIZED, Ordering::Relaxed);
        }
    }
    let mut answer = 0;
    for _ in 0..times {
        // SAFETY: this is the procedure `keep_drawing` put in front with that
        // slot, and the message is the one Windows called it with.
        answer = unsafe { hand_on(&WINDOW_PROCEDURE, window, message, wparam, lparam) };
    }
    answer
}

/// The window procedure the tray icon's window had before [`keep_open`]
/// replaced it; 0 until then.
static TRAY_PROCEDURE: AtomicIsize = AtomicIsize::new(0);

/// Make the window behind the tray icon ignore a request to close.
///
/// The tray icon lives in a window of its own that never shows. Opening the
/// icon's menu makes that window the one that has the keyboard, and it stays
/// so after the menu closes. Alt+F4 then goes to it. Windows' own answer to
/// that is to destroy the window, and the icon went with it while the app
/// ran on, with nothing left on screen to reach it by. The window must end
/// only when the icon is dropped, which destroys it directly and asks nobody.
///
/// `window` is what `TrayIcon::window_handle` returns: a window of this
/// process that lives as long as the icon. Call this once, from the thread
/// that made the icon, before that thread handles another message.
pub fn keep_open(window: HWND) {
    if !put_in_front(window, tray_procedure, &TRAY_PROCEDURE) {
        log::warn!("the tray icon's window keeps its own answer to a close request");
    }
}

/// The tray window's procedure after [`keep_open`]: a close request is
/// answered as handled and does nothing; every other message goes to the
/// procedure the window had before.
unsafe extern "system" fn tray_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_CLOSE {
        return 0;
    }
    // SAFETY: this is the procedure `keep_open` put in front with that slot,
    // and the message is the one Windows called it with.
    unsafe { hand_on(&TRAY_PROCEDURE, window, message, wparam, lparam) }
}

/// The side of a small icon, as in the notification area, in pixels on the
/// main screen.
pub fn small_icon_size() -> u32 {
    // SAFETY: the call reads one system setting and takes no pointer.
    let side = unsafe { GetSystemMetrics(SM_CXSMICON) };
    // 0 means the call failed; 16 is the size at 100% scaling.
    u32::try_from(side)
        .ok()
        .filter(|side| *side > 0)
        .unwrap_or(16)
}

/// How many lines one notch of the mouse wheel scrolls, as set in Windows.
/// GPUI reports a notch as that many lines; zoom counts notches.
pub fn wheel_scroll_lines() -> u32 {
    // Windows' default, kept should the call fail.
    let mut lines: u32 = 3;
    // SAFETY: for SPI_GETWHEELSCROLLLINES Windows writes one u32 through the
    // pointer, which points at `lines`, alive and writable for the call. The
    // last argument is 0: nothing is written to the user's profile.
    let read =
        unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0) };
    if read == 0 { 3 } else { lines }
}

/// The first Windows build on which export 135 of `uxtheme.dll` is
/// `SetPreferredAppMode`: Windows 10 1903. On 1809 (17763) the same number
/// is `AllowDarkModeForApp(bool)`, and before that it is no such function.
const PREFERRED_APP_MODE_BUILD: u32 = 18362;

/// `PreferredAppMode::ForceDark` and `ForceLight`. The others are `Default`
/// (0, always light) and `AllowDark` (1, as Windows is set).
const FORCE_DARK: i32 = 2;
const FORCE_LIGHT: i32 = 3;

/// The mode [`prefer_menu_mode`] asks for: the app's theme, whatever
/// Windows is set to.
fn menu_mode(dark: bool) -> i32 {
    if dark { FORCE_DARK } else { FORCE_LIGHT }
}

/// Whether export 135 of `uxtheme.dll` is `SetPreferredAppMode` on `build`.
fn has_preferred_app_mode(build: u32) -> bool {
    build >= PREFERRED_APP_MODE_BUILD
}

/// The two functions of `uxtheme.dll` that [`prefer_menu_mode`] calls.
#[derive(Clone, Copy)]
struct MenuModeCalls {
    /// Export 135: takes a `PreferredAppMode`, returns the one before.
    set_preferred_app_mode: unsafe extern "system" fn(i32) -> i32,
    /// Export 136: drops the menu theme Windows keeps for the process.
    flush_menu_themes: unsafe extern "system" fn(),
}

/// What [`prefer_menu_mode`] found on its first call; `None` when this
/// Windows lacks it.
static MENU_MODE: OnceLock<Option<MenuModeCalls>> = OnceLock::new();

/// Draw the menus Windows draws for this process dark or light: the tray
/// icon's menu, which `tray-icon` shows with `TrackPopupMenu` and which
/// follows nothing of GPUI. Call it with the theme's mode, at the start and
/// after each change of theme; the next menu opened takes it.
///
/// The mode is the whole process's. Windows has no documented call for it:
/// these are `SetPreferredAppMode` and `FlushMenuThemes`, exports 135 and
/// 136 of `uxtheme.dll`, found by number, as Notepad++ (`DarkMode.cpp`),
/// ysc3839's win32-darkmode (`DarkMode.h`) and gpui-component's native menu
/// (`native_menu/windows.rs`, the text fields' Cut/Copy/Paste menu) call
/// them. Where they are missing, or the build is older than 1903, the menus
/// stay light and one warning is logged.
pub fn prefer_menu_mode(dark: bool) {
    let calls = MENU_MODE.get_or_init(|| match menu_mode_calls() {
        Ok(calls) => Some(calls),
        Err(why) => {
            log::warn!("the tray menu stays light: {why}");
            None
        }
    });
    let Some(calls) = calls else {
        return;
    };
    // SAFETY: `menu_mode_calls` took both from `uxtheme.dll`, which stays
    // loaded, on a build where they have these signatures. The first takes a
    // number and the second nothing; neither reads memory of ours.
    unsafe {
        (calls.set_preferred_app_mode)(menu_mode(dark));
        (calls.flush_menu_themes)();
    }
}

/// The Windows build this runs on, as the kernel reports it whatever the
/// program's manifest says.
fn windows_build() -> Option<u32> {
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..OSVERSIONINFOW::default()
    };
    // SAFETY: the call writes one OSVERSIONINFOW through the pointer, which
    // points at `version`, alive and writable for the call, and whose size
    // field names that structure.
    let status = unsafe { RtlGetVersion(&raw mut version) };
    (status == 0).then_some(version.dwBuildNumber)
}

/// Find `SetPreferredAppMode` and `FlushMenuThemes`, or say why not.
fn menu_mode_calls() -> Result<MenuModeCalls, String> {
    let build = windows_build().ok_or("the Windows build could not be read")?;
    if !has_preferred_app_mode(build) {
        return Err(format!("Windows build {build} is older than 1903"));
    }
    let name: Vec<u16> = "uxtheme.dll".encode_utf16().chain([0]).collect();
    // SAFETY: `name` is a UTF-16 string ending in 0, alive for the call. The
    // flag makes Windows look in System32 alone, so no file of that name
    // elsewhere is loaded. The module is never freed: the functions taken
    // from it are kept for as long as the process runs.
    let module = unsafe {
        LoadLibraryExW(
            name.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    };
    if module.is_null() {
        return Err("uxtheme.dll could not be loaded".into());
    }
    let export = |ordinal: usize| {
        // SAFETY: `module` is loaded and never freed. A name whose value fits
        // in the low word asks for an export by its number, and Windows reads
        // nothing through it.
        unsafe { GetProcAddress(module, std::ptr::without_provenance(ordinal)) }
    };
    let (Some(set), Some(flush)) = (export(135), export(136)) else {
        return Err("uxtheme.dll has no export 135 or 136".into());
    };
    // SAFETY: from build 18362 on, export 135 is `PreferredAppMode
    // SetPreferredAppMode(PreferredAppMode)`, the enum an `int`, and 136 is
    // `void FlushMenuThemes()`, both WINAPI, which is "system" (see
    // `prefer_menu_mode` for the sources). Both are function pointers of the
    // same size; only the signature they are called with changes.
    let calls = unsafe {
        MenuModeCalls {
            set_preferred_app_mode: std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn(i32) -> i32,
            >(set),
            flush_menu_themes: std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn(),
            >(flush),
        }
    };
    Ok(calls)
}

/// Let the process `pid` bring one of its windows to the front.
///
/// Windows lets only the process the user is working with take the
/// foreground. A second launch of the app is that process: the user has just
/// started it. It hands its request to the app that is already running, and
/// that one, in the background until now, could only flash its taskbar
/// button. The second launch calls this first, with the running app's id.
/// It fails when this process may not take the foreground either; the window
/// then flashes, which is all that can be done.
pub fn allow_foreground(pid: u32) {
    // SAFETY: the call takes a process id by value and reads no memory of
    // ours; an id that names no process makes it fail, which is reported.
    let allowed = unsafe { AllowSetForegroundWindow(pid) };
    if allowed == 0 {
        log::info!("could not let process {pid} take the foreground");
    }
}

/// What [`on_console_stop`] was given; unset until then.
static CONSOLE_STOP: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Call `stop` when the console the app runs in sends Ctrl+C or Ctrl+Break,
/// as an IDE's Stop button does, instead of letting Windows end the process.
///
/// Windows' own answer ends the process at once, with exit code 0xc000013a.
/// That skips `on_app_quit`, so the backend is never asked to stop: started
/// with no console, it never sees the Ctrl+C and runs on, serving the old
/// build and keeping its file locked. `stop` runs on a thread Windows makes
/// for the event; it should hand the request over and return. A release
/// build has no console, so there the handler never runs. The first call
/// counts; later ones do nothing.
pub fn on_console_stop(stop: impl Fn() + Send + Sync + 'static) {
    if CONSOLE_STOP.set(Box::new(stop)).is_err() {
        return;
    }
    // SAFETY: `console_handler` has the signature Windows asks of a console
    // control handler and is a function of this program, alive as long as
    // the process. The call takes no other pointer.
    if unsafe { SetConsoleCtrlHandler(Some(console_handler), 1) } == 0 {
        log::warn!("Ctrl+C in the console will end the app without stopping the backend");
    }
}

/// The console control handler [`on_console_stop`] adds: Ctrl+C and
/// Ctrl+Break go to its `stop` and count as handled; every other event
/// (the console closing, logoff, shutdown) goes on to Windows' own answer.
unsafe extern "system" fn console_handler(event: u32) -> windows_sys::core::BOOL {
    match event {
        CTRL_C_EVENT | CTRL_BREAK_EVENT => {
            if let Some(stop) = CONSOLE_STOP.get() {
                stop();
            }
            1
        }
        _ => 0,
    }
}

/// What a shortcut (`.lnk`) holds, of what the app reads and writes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shortcut {
    /// The program it starts.
    pub target: PathBuf,
    /// The words it passes the program, as one line.
    pub arguments: String,
    /// The folder the program starts in.
    pub working_dir: PathBuf,
    /// What the shell shows when the pointer rests on it.
    pub description: String,
}

/// COM, set up on this thread for as long as it lives. A thread that already
/// has it, in either model, keeps its own: each successful call is matched by
/// one `CoUninitialize`, and a failed one by none.
struct Com {
    owned: bool,
}

impl Com {
    fn init() -> Self {
        use windows::Win32::System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
        };
        // SAFETY: no reserved pointer is passed; the call only sets up COM
        // for this thread, and `drop` undoes it on the same thread (`Com` is
        // neither `Send` nor kept past the function that made it).
        let result =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        // RPC_E_CHANGED_MODE: the thread has COM in the other model, which
        // serves the shell's link object as well.
        Self {
            owned: result.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: matches the successful `CoInitializeEx` of `init`, on
            // the same thread; every interface made under it is released.
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

/// The shell's link object, made on a thread that has [`Com`].
fn shell_link(_com: &Com) -> Result<windows::Win32::UI::Shell::IShellLinkW, String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Shell::ShellLink;
    // SAFETY: `ShellLink` is the class id of the shell's link object, which
    // implements `IShellLinkW`; there is no outer object. COM is set up on
    // this thread for as long as `_com` lives, which outlives the call.
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
        .map_err(|e| format!("could not make a shortcut object: {e}"))
}

/// The text of a buffer a shell call filled: up to its first NUL.
fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// Read the shortcut at `path`.
pub fn read_shortcut(path: &Path) -> Result<Shortcut, String> {
    use windows::Win32::System::Com::{IPersistFile, STGM_READ};
    use windows::Win32::UI::Shell::SLGP_RAWPATH;
    use windows::core::{HSTRING, Interface};

    let com = Com::init();
    let link = shell_link(&com)?;
    let file: IPersistFile = link
        .cast()
        .map_err(|e| format!("a shortcut object cannot be read: {e}"))?;
    let failed = |e: windows::core::Error| format!("could not read {}: {e}", path.display());
    // Long enough for any path a shortcut holds (its paths are MAX_PATH at
    // most) and for its arguments (INFOTIPSIZE).
    let mut target = vec![0u16; 4096];
    let mut arguments = vec![0u16; 4096];
    let mut working_dir = vec![0u16; 4096];
    let mut description = vec![0u16; 4096];
    // SAFETY: `file` and `link` are live interfaces of one object, made on
    // this thread under `com`. `Load` reads the path from a string that
    // lives through the call. Each `Get…` writes at most the length of the
    // slice it is given, NUL included; `GetPath` takes no find data (null is
    // allowed) and the raw path, unexpanded.
    unsafe {
        file.Load(&HSTRING::from(path), STGM_READ).map_err(failed)?;
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .map_err(failed)?;
        link.GetArguments(&mut arguments).map_err(failed)?;
        link.GetWorkingDirectory(&mut working_dir).map_err(failed)?;
        link.GetDescription(&mut description).map_err(failed)?;
    }
    Ok(Shortcut {
        target: PathBuf::from(from_wide(&target)),
        arguments: from_wide(&arguments),
        working_dir: PathBuf::from(from_wide(&working_dir)),
        description: from_wide(&description),
    })
}

/// Write `shortcut` to `path`, over a file that is there.
pub fn write_shortcut(path: &Path, shortcut: &Shortcut) -> Result<(), String> {
    use windows::Win32::System::Com::IPersistFile;
    use windows::core::{HSTRING, Interface};

    let com = Com::init();
    let link = shell_link(&com)?;
    let failed = |e: windows::core::Error| format!("could not write {}: {e}", path.display());
    let file: IPersistFile = link.cast().map_err(failed)?;
    // SAFETY: as for `read_shortcut`: live interfaces of one object made
    // under `com`, and each string lives through the call that reads it.
    unsafe {
        link.SetPath(&HSTRING::from(shortcut.target.as_path()))
            .map_err(failed)?;
        link.SetArguments(&HSTRING::from(shortcut.arguments.as_str()))
            .map_err(failed)?;
        link.SetWorkingDirectory(&HSTRING::from(shortcut.working_dir.as_path()))
            .map_err(failed)?;
        link.SetDescription(&HSTRING::from(shortcut.description.as_str()))
            .map_err(failed)?;
        file.Save(&HSTRING::from(path), true).map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, SetPriorityClass,
    };

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, DestroyWindow, GetWindowRect, SIZE_MAXIMIZED, SIZE_MINIMIZED,
        SIZE_RESTORED, SendMessageW, WM_SIZE,
    };

    use super::{
        Area, AtomicIsize, Hwnd, has_preferred_app_mode, is_on_a_screen, is_visible, keep_drawing,
        keep_on_screen, main_work_area, menu_mode, menu_mode_calls, place_to_show,
        prefer_menu_mode, put_in_front, set_efficiency_mode, set_normal_priority,
    };

    #[test]
    fn a_dark_theme_forces_dark_menus_and_a_light_one_light() {
        assert_eq!(menu_mode(true), 2);
        assert_eq!(menu_mode(false), 3);
    }

    /// 1809 has another function under the same number; 1903 is the first
    /// with `SetPreferredAppMode`, and Windows 11 keeps it.
    #[test]
    fn the_mode_is_set_from_windows_10_1903_on() {
        assert!(!has_preferred_app_mode(0));
        assert!(!has_preferred_app_mode(17763));
        assert!(has_preferred_app_mode(18362));
        assert!(has_preferred_app_mode(19045));
        assert!(has_preferred_app_mode(26100));
    }

    /// The calls are found on the Windows that runs the tests, and making
    /// them neither fails nor ends the process.
    #[test]
    fn the_menu_calls_are_found_and_run_here() {
        assert!(menu_mode_calls().is_ok());
        prefer_menu_mode(true);
        prefer_menu_mode(false);
    }

    /// The tests that change this process's mode or measure it take turns.
    static PROCESS_MODE: Mutex<()> = Mutex::new(());

    /// This process's priority class, and whether EcoQoS is on, as Windows
    /// has them.
    fn mode() -> (u32, bool) {
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, GetPriorityClass, GetProcessInformation,
            PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling,
        };
        let mut state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: 0,
            StateMask: 0,
        };
        // SAFETY: `GetCurrentProcess` returns a pseudo handle that needs no
        // closing. `GetProcessInformation` writes at most the size given to
        // `state`, which lives until the call returns.
        let (class, read) = unsafe {
            (
                GetPriorityClass(GetCurrentProcess()),
                GetProcessInformation(
                    GetCurrentProcess(),
                    ProcessPowerThrottling,
                    (&raw mut state).cast(),
                    size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                ),
            )
        };
        assert_ne!(read, 0, "{}", std::io::Error::last_os_error());
        let eco = state.ControlMask & state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
        (class, eco != 0)
    }

    #[test]
    fn efficiency_mode_saves_power_and_keeps_the_priority() {
        let _turn = PROCESS_MODE.lock().unwrap_or_else(|e| e.into_inner());
        set_normal_priority();
        set_efficiency_mode(true);
        let idle = mode();
        set_efficiency_mode(false);
        let awake = mode();
        assert_eq!(idle, (NORMAL_PRIORITY_CLASS, true));
        assert_eq!(awake, (NORMAL_PRIORITY_CLASS, false));
    }

    #[test]
    fn a_process_that_inherited_idle_priority_gets_the_normal_one() {
        let _turn = PROCESS_MODE.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: as in `set_normal_priority`.
        let set = unsafe { SetPriorityClass(GetCurrentProcess(), IDLE_PRIORITY_CLASS) };
        assert_ne!(set, 0);
        set_normal_priority();
        assert_eq!(mode().0, NORMAL_PRIORITY_CLASS);
    }

    /// Set for the process that [`answer_while_idle`] runs in.
    const ANSWERER: &str = "CODELORE_TEST_ANSWERER";

    /// No test of its own: the idle program of the test below, which starts
    /// this test alone in a second process. It answers each line it reads.
    #[test]
    fn answer_while_idle() {
        if std::env::var_os(ANSWERER).is_none() {
            return;
        }
        set_efficiency_mode(true);
        println!("\nready");
        for line in std::io::stdin().lines() {
            println!("answer {}", line.unwrap());
        }
    }

    /// Idle priority fails this: the program then waits until Windows lends
    /// it a moment, which takes seconds. It is asked once, because the moment
    /// lent for a first answer is enough for many more.
    #[test]
    fn an_idle_program_answers_at_once_while_every_core_is_busy() {
        use std::io::{BufRead, BufReader, Write};
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::{Duration, Instant};

        const PATIENCE: Duration = Duration::from_secs(60);
        let _turn = PROCESS_MODE.lock().unwrap_or_else(|e| e.into_inner());
        let mut program = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "--nocapture", "win32::tests::answer_while_idle"])
            .env(ANSWERER, "1")
            .creation_flags(NORMAL_PRIORITY_CLASS)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut ask = program.stdin.take().unwrap();
        let said = BufReader::new(program.stdout.take().unwrap());
        let (heard, hear) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in said.lines().map_while(Result::ok) {
                if heard.send(line).is_err() {
                    return;
                }
            }
        });
        let wait_for = |wanted: &str| {
            let asked = Instant::now();
            while hear.recv_timeout(PATIENCE).expect("the program is silent") != wanted {}
            asked.elapsed()
        };
        wait_for("ready");

        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let stop = AtomicBool::new(false);
        let took = std::thread::scope(|scope| {
            for _ in 0..2 * cores {
                scope.spawn(|| {
                    while !stop.load(Ordering::Relaxed) {
                        std::hint::spin_loop();
                    }
                });
            }
            // Until every core has its work.
            std::thread::sleep(Duration::from_millis(200));
            writeln!(ask, "one").unwrap();
            let took = wait_for("answer one");
            stop.store(true, Ordering::Relaxed);
            took
        });
        // Its input ends, and the program with it.
        drop(ask);
        program.wait().unwrap();
        println!("answered after {took:?}");
        assert!(took < Duration::from_secs(1), "answered after {took:?}");
    }

    /// Two screens side by side, and the usual place on the first.
    const SCREENS: [Area; 2] = [area(0, 0, 1920, 1080), area(1920, 0, 3840, 1080)];
    const HOME: Area = area(192, 110, 1728, 930);

    const fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn a_window_beside_every_screen_goes_home_and_any_other_stays() {
        let to_show = |now, restored| place_to_show(now, restored, &SCREENS, HOME);
        let second = area(2000, 100, 3000, 900);
        // As it was seen on 2027-01-01: neither minimized nor anywhere.
        let parked = area(-32000, -32000, -31024, -31392);
        assert_eq!(to_show(Some(parked), None), Some(HOME));
        // On either screen, or half off one, it stays.
        assert_eq!(to_show(Some(second), None), None);
        let half = area(-500, 900, 500, 1700);
        assert_eq!(to_show(Some(half), None), None);
        // Minimized, only the place it is restored to counts.
        assert_eq!(to_show(None, Some(second)), None);
        assert_eq!(to_show(None, Some(parked)), Some(HOME));
        // Maximized on a screen, and restored to nowhere.
        assert_eq!(to_show(Some(SCREENS[0]), Some(parked)), Some(HOME));
        // The second screen was unplugged. A window at its left edge reached
        // onto the first one with its invisible border alone.
        assert_eq!(
            place_to_show(Some(second), None, &SCREENS[..1], HOME),
            Some(HOME)
        );
        // No screen is on: there is nowhere to go.
        assert_eq!(place_to_show(Some(parked), None, &[], HOME), None);
        let edge = area(1913, 0, 2500, 500);
        assert_eq!(
            place_to_show(Some(edge), None, &SCREENS[..1], HOME),
            Some(HOME)
        );
    }

    /// A real window of this thread, never shown, where Windows keeps
    /// minimized ones. Destroy it with `DestroyWindow`.
    fn hidden_window() -> Hwnd {
        use windows_sys::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW;
        window_with(WS_OVERLAPPEDWINDOW, 0)
    }

    /// [`hidden_window`] of the style `style` and the extended one `extended`.
    fn window_with(style: u32, extended: u32) -> Hwnd {
        use windows_sys::Win32::UI::WindowsAndMessaging::CreateWindowExW;
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: the class is one of Windows' own and its name ends in a
        // zero; no parent, menu, module or parameter is given.
        let raw = unsafe {
            CreateWindowExW(
                extended,
                class.as_ptr(),
                std::ptr::null(),
                style,
                -32000,
                -32000,
                976,
                608,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!raw.is_null(), "{}", std::io::Error::last_os_error());
        Hwnd(raw as isize)
    }

    /// The kinds of the sizes that reached the window behind `keep_drawing`.
    static SIZES: Mutex<Vec<u32>> = Mutex::new(Vec::new());

    unsafe extern "system" fn note_sizes(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_SIZE {
            SIZES.lock().unwrap().push(wparam as u32);
        }
        // SAFETY: the message is the one Windows called this procedure with.
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    /// The window of this test stands in for GPUI's: told twice that it is
    /// minimized, GPUI 0.3.0 never draws again.
    #[test]
    fn the_window_hears_once_that_it_is_minimized_and_twice_that_it_is_back() {
        let window = hidden_window();
        put_in_front(window.raw(), note_sizes, &AtomicIsize::new(0));
        keep_drawing(window);
        for kind in [
            SIZE_RESTORED,
            SIZE_MINIMIZED,
            SIZE_MINIMIZED,
            SIZE_MINIMIZED,
            SIZE_MAXIMIZED,
            SIZE_RESTORED,
            SIZE_MINIMIZED,
            SIZE_RESTORED,
        ] {
            // SAFETY: the window is this test's, and the message holds
            // numbers only.
            unsafe { SendMessageW(window.raw(), WM_SIZE, kind as usize, 0) };
        }
        // SAFETY: the window is this test's, made on this thread.
        unsafe { DestroyWindow(window.raw()) };
        assert_eq!(
            *SIZES.lock().unwrap(),
            [
                SIZE_RESTORED,
                SIZE_MINIMIZED,
                SIZE_MAXIMIZED,
                SIZE_MAXIMIZED,
                SIZE_RESTORED,
                SIZE_MINIMIZED,
                SIZE_RESTORED,
                SIZE_RESTORED,
            ]
        );
    }

    #[test]
    fn a_lost_window_is_moved_and_one_on_a_screen_is_left_alone() {
        let window = hidden_window();
        let place = || {
            let mut rect = RECT::default();
            // SAFETY: the window is this test's; `rect` outlives the call.
            unsafe { GetWindowRect(window.raw(), &mut rect) };
            Area::from(rect)
        };
        let lost = is_on_a_screen(window);
        let work = main_work_area().unwrap();
        let home = area(0, 0, 640, 480).moved(work.left + 20, work.top + 20);
        keep_on_screen(window, home);
        let moved = (place(), is_on_a_screen(window), is_visible(window));
        keep_on_screen(window, home.moved(30, 30));
        let left_alone = place();
        // SAFETY: the window is this test's, made on this thread.
        unsafe { DestroyWindow(window.raw()) };
        assert!(!lost);
        assert_eq!(moved, (home, true, false));
        assert_eq!(left_alone, home);
    }

    /// As the hunt of 0.11.3 found it: Windows does not move a window that is
    /// maximized already for a new normal place alone. It keeps the user's own
    /// place to restore to when that one is on a screen.
    #[test]
    fn a_lost_maximized_window_is_maximized_on_a_screen_again() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            IsZoomed, SW_RESTORE, SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
            SetWindowPos, ShowWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_POPUP, WS_THICKFRAME,
        };
        // Layered and given no opacity, it is on screen and nobody sees it. A
        // popup, because Windows refuses to move a maximized window with a
        // frame of its own, and lets the app's be moved.
        let window = window_with(WS_POPUP | WS_THICKFRAME, WS_EX_LAYERED | WS_EX_NOACTIVATE);
        let work = main_work_area().unwrap();
        let home = area(0, 0, 640, 480).moved(work.left + 20, work.top + 20);
        let own = area(0, 0, 500, 400).moved(work.left + 60, work.top + 50);
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        let none = std::ptr::null_mut();
        let mut rect = RECT::default();
        // SAFETY: the window is this test's, made on this thread; the calls
        // take numbers, and `rect` outlives the last one.
        let (lost, maximized) = unsafe {
            SetWindowPos(window.raw(), none, own.left, own.top, 500, 400, flags);
            ShowWindow(window.raw(), SW_SHOWMAXIMIZED);
            SetWindowPos(window.raw(), none, -32000, -32000, 0, 0, flags | SWP_NOSIZE);
            GetWindowRect(window.raw(), &mut rect);
            let lost = Area::from(rect);
            keep_on_screen(window, home);
            (lost, IsZoomed(window.raw()) != 0)
        };
        let back = is_on_a_screen(window);
        // SAFETY: as above.
        unsafe {
            ShowWindow(window.raw(), SW_RESTORE);
            GetWindowRect(window.raw(), &mut rect);
            DestroyWindow(window.raw());
        }
        assert_eq!((lost.left, lost.top), (-32000, -32000));
        assert!(back);
        assert!(maximized);
        assert_eq!(Area::from(rect), own);
    }

    #[test]
    fn a_shortcut_is_written_and_read_back() {
        use super::{Shortcut, read_shortcut, write_shortcut};
        let dir = std::env::temp_dir().join(format!("codelore-shortcut-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("CodeLore.lnk");
        let shortcut = Shortcut {
            target: dir.join("codelore-app.exe"),
            arguments: "--tray".into(),
            working_dir: dir.clone(),
            description: "CodeLore desktop app".into(),
        };
        let written = write_shortcut(&path, &shortcut);
        let back = read_shortcut(&path);
        let missing = read_shortcut(&dir.join("missing.lnk"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(written, Ok(()));
        assert_eq!(back, Ok(shortcut));
        assert!(missing.is_err());
    }
}
