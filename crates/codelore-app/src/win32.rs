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
use std::sync::atomic::{AtomicIsize, Ordering};

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetForegroundWindow,
    GetSystemMetrics, IsIconic, IsWindowVisible, SM_CXSMICON, SPI_GETWHEELSCROLLLINES, SW_HIDE,
    SW_SHOW, SetWindowLongPtrW, ShowWindow, SystemParametersInfoW, WM_CLOSE, WNDPROC,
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

/// Whether the window is the one the user works in: the foreground window.
/// A window on screen behind another is not.
pub fn is_foreground(window: Hwnd) -> bool {
    // SAFETY: the call takes no argument and only reads which window is in
    // front; the handle it returns is compared, never used.
    unsafe { GetForegroundWindow() == window.raw() }
}

/// Put this process in Windows' efficiency mode, or take it out: what Task
/// Manager's "Efficiency mode" sets. On, Windows runs the process on its
/// most frugal cores and speeds (EcoQoS) and after every other process
/// (idle priority). Off, both go back to what Windows decides by itself.
/// A process this one starts after would get the idle priority as well, so
/// whatever it starts names its own (`cl_client::spawn_backend`). A failure
/// changes nothing but the speed, so it is only logged.
pub fn set_efficiency_mode(on: bool) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetPriorityClass,
        SetProcessInformation,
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
    let class = if on {
        IDLE_PRIORITY_CLASS
    } else {
        NORMAL_PRIORITY_CLASS
    };
    // SAFETY: as above for the handle; the call takes no memory of ours.
    if unsafe { SetPriorityClass(GetCurrentProcess(), class) } == 0 {
        log::warn!(
            "Windows refused the efficiency mode's priority: {}",
            std::io::Error::last_os_error()
        );
    }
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
    let replacement: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
        tray_procedure;
    // SAFETY: `window` is a live window of this process (see above), and
    // `tray_procedure` has the signature Windows asks of a window procedure.
    // The call returns the procedure it replaces. No message reaches the new
    // one before that is stored: messages for the window are handled on this
    // thread, which handles none until this function has returned.
    let previous =
        unsafe { SetWindowLongPtrW(window, GWLP_WNDPROC, replacement as usize as isize) };
    if previous == 0 {
        log::warn!("the tray icon's window keeps its own answer to a close request");
        return;
    }
    TRAY_PROCEDURE.store(previous, Ordering::Relaxed);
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
    let previous = TRAY_PROCEDURE.load(Ordering::Relaxed);
    // SAFETY: Windows calls this for the tray icon's window with a message
    // meant for it. `previous` is 0, or the value `SetWindowLongPtrW`
    // returned for that window's procedure in `keep_open`, which is a window
    // procedure by that function's contract; `WNDPROC` is an optional
    // pointer to one and has the size of `isize`. Each call passes the
    // message on unchanged.
    unsafe {
        match std::mem::transmute::<isize, WNDPROC>(previous) {
            Some(procedure) => CallWindowProcW(Some(procedure), window, message, wparam, lparam),
            None => DefWindowProcW(window, message, wparam, lparam),
        }
    }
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
    use super::{has_preferred_app_mode, menu_mode, menu_mode_calls, prefer_menu_mode};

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
