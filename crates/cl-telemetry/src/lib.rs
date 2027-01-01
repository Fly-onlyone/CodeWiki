//! Error reports to Sentry from the programs that run for a long time: the
//! app, the backend and the MCP bridge.
//!
//! A program reports only when one of these holds:
//! - `SENTRY_DSN` is set in its environment, as on a developer's machine;
//! - the program was built with a DSN (`CODELORE_SENTRY_DSN` at compile time,
//!   which the release workflow sets) and the user turned on "Send error
//!   reports" in Settings → Diagnostics, which writes [`CONSENT_FILE`] in
//!   `%APPDATA%\CodeLore`.
//!
//! Each program reads that file itself, so the MCP bridge and a backend an
//! agent started follow the switch too. Turning it on takes effect at each
//! program's next start. Turning it off holds at once, because every report
//! is checked against the file again first.
//!
//! [`init`] replaces `cl_core::logs::init`: records still go to the log file,
//! and an Error record also becomes a report, while Info and Warn records go
//! along with the next report as its trail. The Error records of a lost
//! graphics device that the UI recovers from are only trail too, and so is
//! the pointer's place refused while Windows shows another desktop, and a
//! display change while no screen is on. A panic is reported with its
//! backtrace. Before anything leaves the machine it is scrubbed ([`scrub`]):
//! no host name, no absolute path, and no query string, headers or body of a
//! request.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use log::LevelFilter;
use sentry::integrations::log::{
    LogFilter, RecordMapping, SentryLogger, breadcrumb_from_record, event_from_record,
};

pub mod group;
pub mod scrub;

/// The SDK, for the backend's request traces.
pub use sentry;

/// Environment variable naming the project to report to. It needs no
/// switch: whoever sets it chose to report.
pub const DSN_ENV: &str = "SENTRY_DSN";

/// Environment variable naming the environment of the reports. Without it,
/// `development` for a debug build and `production` for a release build.
pub const ENVIRONMENT_ENV: &str = "SENTRY_ENVIRONMENT";

/// Environment variable with the share of backend requests traced, from 0
/// to 1. [`DEFAULT_TRACES_RATE`] without it.
pub const TRACES_RATE_ENV: &str = "SENTRY_TRACES_SAMPLE_RATE";

/// The share of backend requests traced when [`TRACES_RATE_ENV`] is unset.
pub const DEFAULT_TRACES_RATE: f32 = 0.1;

/// The file in `%APPDATA%\CodeLore` that holds the user's choice: `on`, or
/// absent.
pub const CONSENT_FILE: &str = "error_reports.txt";

/// The DSN the build carries, set by the release workflow:
/// `CODELORE_SENTRY_DSN` at compile time, else the legacy
/// `CODEWIKI_SENTRY_DSN`.
const BUILT_IN_DSN: Option<&str> = pick_dsn(
    option_env!("CODELORE_SENTRY_DSN"),
    option_env!("CODEWIKI_SENTRY_DSN"),
);

/// `new` unless it is missing or empty, else `legacy`: a workflow that has no
/// DSN to give still sets the variable, empty.
const fn pick_dsn<'a>(new: Option<&'a str>, legacy: Option<&'a str>) -> Option<&'a str> {
    match new {
        Some(dsn) if !dsn.is_empty() => Some(dsn),
        _ => legacy,
    }
}

/// How long the switch, once read, is trusted before it is read again.
const RECHECK: Duration = Duration::from_secs(5);

/// Whether and how this program can report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reporting {
    /// `SENTRY_DSN` names a project: reports go there, whatever the switch
    /// says.
    Environment,
    /// The build carries a DSN, and the switch decides.
    Switch,
    /// Neither: this build never reports.
    Unavailable,
}

/// How this program can report, for the Settings page.
pub fn reporting() -> Reporting {
    match (env_dsn(), built_in_dsn()) {
        (Some(_), _) => Reporting::Environment,
        (None, Some(_)) => Reporting::Switch,
        (None, None) => Reporting::Unavailable,
    }
}

fn env_dsn() -> Option<String> {
    std::env::var(DSN_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn built_in_dsn() -> Option<&'static str> {
    // A workflow that has no DSN to give still sets the variable, empty.
    BUILT_IN_DSN.filter(|value| !value.trim().is_empty())
}

/// The DSN to report to, if any, and what governs it: `env` (the value of
/// `SENTRY_DSN`) always wins; the one the build carries is used only while
/// the user's switch is on.
fn choose(
    env: Option<String>,
    built_in: Option<&str>,
    consent: bool,
) -> Option<(String, Reporting)> {
    if let Some(dsn) = env {
        return Some((dsn, Reporting::Environment));
    }
    match built_in {
        Some(dsn) if consent => Some((dsn.to_string(), Reporting::Switch)),
        _ => None,
    }
}

/// Where the user's choice is kept: `%APPDATA%\CodeLore\error_reports.txt`,
/// or under `CodeLore-Dev` in a development build
/// ([`cl_core::paths::APP_FOLDER`]).
pub fn consent_path() -> Option<PathBuf> {
    cl_core::paths::roaming_dir().map(|dir| dir.join(CONSENT_FILE))
}

/// Whether the user turned on "Send error reports".
pub fn consent() -> bool {
    consent_path().is_some_and(|path| read_consent(&path))
}

fn read_consent(path: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|text| text.trim() == "on")
}

/// Keep the user's choice. Off removes the file.
pub fn set_consent(on: bool) -> io::Result<()> {
    let path = consent_path().ok_or_else(|| io::Error::other("APPDATA is not set"))?;
    write_consent(&path, on)
}

fn write_consent(path: &Path, on: bool) -> io::Result<()> {
    if on {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, "on")
    } else {
        match fs::remove_file(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

/// What governs the reports of this process, once [`init`] started them.
static MODE: OnceLock<Reporting> = OnceLock::new();

/// Whether a report may leave now: always under `SENTRY_DSN`, and under the
/// switch while it is still on.
fn allowed() -> bool {
    match MODE.get() {
        Some(Reporting::Environment) => true,
        Some(Reporting::Switch) => switch_on(),
        Some(Reporting::Unavailable) | None => false,
    }
}

/// The switch, read again at most every [`RECHECK`]: a backend traces
/// requests, and need not read a file for each.
fn switch_on() -> bool {
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, on)) = *last
        && at.elapsed() < RECHECK
    {
        return on;
    }
    let on = consent();
    *last = Some((Instant::now(), on));
    on
}

/// Whether this process sends reports now: [`init`] started them and the
/// user has not turned them off since. The backend traces a request only
/// then.
pub fn sending() -> bool {
    sentry::Hub::current()
        .client()
        .is_some_and(|client| client.is_enabled())
        && allowed()
}

/// Keeps the reports going; hold it until `main` returns, whose end sends
/// what is still queued.
#[must_use = "reports stop when the guard is dropped"]
pub struct Guard {
    _client: Option<sentry::ClientInitGuard>,
}

/// Start the logs of program `name` as `cl_core::logs::init` does, and its
/// error reports when they are allowed (see the crate's documentation).
/// Call first in `main`.
pub fn init(name: &'static str, default: LevelFilter) -> Guard {
    let guard = start(name);
    let reporting = guard.is_some();
    cl_core::logs::init_with(name, default, |file| {
        if reporting {
            Box::new(
                SentryLogger::with_dest(file)
                    .filter(log_filter)
                    .mapper(map_record),
            )
        } else {
            file
        }
    });
    if let Some(mode) = MODE.get() {
        log::info!("error reports are on ({mode:?})");
    }
    Guard { _client: guard }
}

fn start(name: &'static str) -> Option<sentry::ClientInitGuard> {
    let (dsn, mode) = choose(env_dsn(), built_in_dsn(), consent())?;
    // A DSN that does not parse reports nothing, rather than stopping the
    // program.
    let dsn = dsn.trim().parse().ok()?;
    let mut options = sentry::ClientOptions::new()
        .release(format!("codelore@{}", cl_core::VERSION))
        .environment(environment())
        .send_default_pii(false)
        // An Error record has no backtrace of its own; this gives it the
        // one of the thread that logged it.
        .attach_stacktrace(true)
        .traces_sample_rate(traces_rate(std::env::var(TRACES_RATE_ENV).ok()))
        .before_send(move |event| {
            allowed().then(|| {
                let mut event = scrub::event(event, name);
                group::fingerprint(&mut event);
                event
            })
        })
        .before_breadcrumb(|breadcrumb| Some(scrub::breadcrumb(breadcrumb)));
    options.dsn = Some(dsn);
    let guard = sentry::init(options);
    let _ = MODE.set(mode);
    Some(guard)
}

fn environment() -> String {
    std::env::var(ENVIRONMENT_ENV)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| {
            if cfg!(debug_assertions) {
                "development"
            } else {
                "production"
            }
            .to_string()
        })
}

/// The share of requests traced, from the value of [`TRACES_RATE_ENV`]. A
/// value that is not a number from 0 to 1 is ignored.
fn traces_rate(value: Option<String>) -> f32 {
    value
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|rate| (0.0..=1.0).contains(rate))
        .unwrap_or(DEFAULT_TRACES_RATE)
}

/// What becomes of a log record: an Error is a report, Info and Warn are
/// the trail of the next one. A panic is reported by Sentry's own hook,
/// with its backtrace, so the record `cl_core::logs` writes of it is left
/// out. So are the records of the crates that send the reports, which could
/// otherwise report about their own sending.
fn log_filter(metadata: &log::Metadata<'_>) -> LogFilter {
    let target = metadata.target();
    // "page" is the app's line about the page it drew (`ready.rs` in
    // `codelore-app`), which names the note: it stays on the machine.
    if target == "panic"
        || target == "page"
        || ["sentry", "ureq", "rustls"]
            .iter()
            .any(|own| target.starts_with(own))
    {
        return LogFilter::Ignore;
    }
    match metadata.level() {
        log::Level::Error => LogFilter::Event,
        log::Level::Warn | log::Level::Info => LogFilter::Breadcrumb,
        log::Level::Debug | log::Level::Trace => LogFilter::Ignore,
    }
}

/// What a log record sends: what [`log_filter`] says, except that the
/// records of a recovered graphics device loss, of a pointer that another
/// desktop holds, and of a screen that is turned off go only as trail.
fn map_record(record: &log::Record<'_>) -> Vec<RecordMapping> {
    if cl_core::logs::is_font_probe(record) {
        return Vec::new();
    }
    if is_recovered_gpu_reset(record)
        || is_pointer_on_another_desktop(record)
        || is_screen_turned_off(record)
    {
        return vec![RecordMapping::Breadcrumb(breadcrumb_from_record(record))];
    }
    let filter = log_filter(record.metadata());
    let mut items = Vec::new();
    if filter.contains(LogFilter::Breadcrumb) {
        items.push(RecordMapping::Breadcrumb(breadcrumb_from_record(record)));
    }
    if filter.contains(LogFilter::Event) {
        items.push(RecordMapping::Event(Box::new(event_from_record(record))));
    }
    items
}

/// Whether a record is a step of a graphics device loss that gpui recovers
/// from by itself: the device removed, as a driver update does
/// (DXGI_ERROR_DEVICE_REMOVED, `0x887A0005`), and the resize and draw that
/// fail until the devices are made again. gpui panics when it cannot make
/// them again, and Sentry's hook reports that panic with these records as
/// its trail. A device that hung or was reset (`0x887A0006`, `0x887A0007`)
/// can mean the app's own drawing stalled the GPU, so that stays a report.
/// gpui's `log_err` leaves the target of the draw's record empty.
///
/// The records are gpui's, whatever crate of it writes them: gpui 0.3 moved
/// them from `gpui_windows` to `gpui_renderer_d3d11`, and a rule that named
/// the old crate let every driver update through as a report.
fn is_recovered_gpu_reset(record: &log::Record<'_>) -> bool {
    if record.level() != log::Level::Error {
        return false;
    }
    let from_gpui = record.target().starts_with("gpui_");
    let message = record.args().to_string();
    (from_gpui
        && message.starts_with("DirectX device lost detected")
        && message.contains("0x887A0005"))
        || (from_gpui && message.starts_with("Failed to resize renderer, invalidating devices"))
        || message == "missing render target view"
}

/// Whether a record is gpui's failed read of the pointer's place while
/// Windows shows a desktop that is not the user's: the sign-in screen, where
/// an app started with Windows already draws, the lock screen or a UAC
/// prompt. `GetCursorPos` then answers "Access is denied" (`0x80070005`),
/// gpui goes on without the place, and nothing is wrong with the app: with
/// "Start with Windows" on it was a report at every sign-in (the guest run of
/// 2026-11-29, case AS2). Any other failure of that read stays a report.
/// gpui's `log_err` leaves the record's target empty.
fn is_pointer_on_another_desktop(record: &log::Record<'_>) -> bool {
    if record.level() != log::Level::Error {
        return false;
    }
    let message = record.args().to_string();
    message.starts_with("unable to get cursor position") && message.contains("0x80070005")
}

/// Whether a record is gpui's word that the window is on no monitor when the
/// displays change. That is so while the only screen is off: Windows turns it
/// off after some minutes without input, and a DisplayPort screen then counts
/// as unplugged. gpui keeps the display it knew and goes on, so with the app
/// in the tray it was a report each time the screen went dark. Only this
/// message of this module: any other error of gpui stays a report.
fn is_screen_turned_off(record: &log::Record<'_>) -> bool {
    record.level() == log::Level::Error
        && record.target() == "gpui_platform_windows::events"
        && record.args().to_string() == "No monitor detected!"
}

/// Send what is queued, waiting up to two seconds. For a program that is
/// about to end by a path that skips the end of `main`.
pub fn flush() {
    if let Some(client) = sentry::Hub::current().client() {
        client.flush(Some(Duration::from_secs(2)));
    }
}

/// A report that a check can look for: an Error record, which becomes an
/// event when reports are on.
pub fn send_test_report(name: &str) {
    log::error!("test report from {name}, sent on request");
}

/// The hub a task of its own reports through, so that what one request
/// adds to its scope stays out of the others.
pub fn task_hub() -> Arc<sentry::Hub> {
    Arc::new(sentry::Hub::new_from_top(sentry::Hub::current()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_built_in_dsn_is_the_new_variable_then_the_legacy_one() {
        use super::pick_dsn;
        assert_eq!(pick_dsn(Some("new"), Some("old")), Some("new"));
        assert_eq!(pick_dsn(None, Some("old")), Some("old"));
        assert_eq!(pick_dsn(Some(""), Some("old")), Some("old"));
        assert_eq!(pick_dsn(Some(""), None), None);
        assert_eq!(pick_dsn(None, None), None);
    }

    use super::*;

    /// A fresh folder under the system's temporary folder, removed when the
    /// test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("codelore-telemetry-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_environment_wins_and_the_built_in_dsn_needs_the_switch() {
        let env = "https://key@example.invalid/1".to_string();
        let built = "https://key@example.invalid/2";
        assert_eq!(
            choose(Some(env.clone()), Some(built), false),
            Some((env.clone(), Reporting::Environment))
        );
        assert_eq!(
            choose(Some(env.clone()), None, true),
            Some((env, Reporting::Environment))
        );
        assert_eq!(
            choose(None, Some(built), true),
            Some((built.to_string(), Reporting::Switch))
        );
        assert_eq!(choose(None, Some(built), false), None);
        assert_eq!(choose(None, None, true), None);
    }

    #[test]
    fn the_switch_is_a_file_that_says_on() {
        let scratch = Scratch::new("consent");
        let path = scratch.0.join("CodeLore").join(CONSENT_FILE);
        assert!(!read_consent(&path));
        write_consent(&path, true).unwrap();
        assert!(read_consent(&path));
        assert_eq!(fs::read_to_string(&path).unwrap(), "on");
        write_consent(&path, false).unwrap();
        assert!(!path.exists());
        assert!(!read_consent(&path));
        // Turning off what is off is no error.
        write_consent(&path, false).unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "off").unwrap();
        assert!(!read_consent(&path));
        fs::write(&path, " on\r\n").unwrap();
        assert!(read_consent(&path));
    }

    #[test]
    fn the_trace_rate_is_a_share_or_the_default() {
        assert_eq!(traces_rate(None), DEFAULT_TRACES_RATE);
        assert_eq!(traces_rate(Some("1".into())), 1.0);
        assert_eq!(traces_rate(Some(" 0.25 ".into())), 0.25);
        assert_eq!(traces_rate(Some("0".into())), 0.0);
        assert_eq!(traces_rate(Some("2".into())), DEFAULT_TRACES_RATE);
        assert_eq!(traces_rate(Some("-1".into())), DEFAULT_TRACES_RATE);
        assert_eq!(traces_rate(Some("half".into())), DEFAULT_TRACES_RATE);
    }

    fn filtered(level: log::Level, target: &str) -> LogFilter {
        log_filter(&log::Metadata::builder().level(level).target(target).build())
    }

    #[test]
    fn errors_are_reports_and_info_is_their_trail() {
        assert_eq!(filtered(log::Level::Error, "cl_server"), LogFilter::Event);
        assert_eq!(
            filtered(log::Level::Warn, "cl_server"),
            LogFilter::Breadcrumb
        );
        assert_eq!(
            filtered(log::Level::Info, "codelore_app"),
            LogFilter::Breadcrumb
        );
        assert_eq!(filtered(log::Level::Debug, "cl_wiki"), LogFilter::Ignore);
        assert_eq!(filtered(log::Level::Trace, "cl_wiki"), LogFilter::Ignore);
    }

    #[test]
    fn panics_and_the_senders_own_records_are_left_out() {
        assert_eq!(filtered(log::Level::Error, "panic"), LogFilter::Ignore);
        assert_eq!(
            filtered(log::Level::Error, "ureq::unversioned"),
            LogFilter::Ignore
        );
        assert_eq!(
            filtered(log::Level::Warn, "rustls::conn"),
            LogFilter::Ignore
        );
        assert_eq!(filtered(log::Level::Error, "sentry"), LogFilter::Ignore);
    }

    #[test]
    fn the_line_about_a_drawn_page_is_left_out() {
        assert_eq!(filtered(log::Level::Info, "page"), LogFilter::Ignore);
    }

    /// What `map_record` sends of a record: `B` a breadcrumb, `E` an event.
    fn mapped(level: log::Level, target: &str, message: &str) -> String {
        map_record(
            &log::Record::builder()
                .level(level)
                .target(target)
                .args(format_args!("{message}"))
                .build(),
        )
        .iter()
        .map(|item| match item {
            RecordMapping::Breadcrumb(_) => 'B',
            RecordMapping::Event(_) => 'E',
            _ => '?',
        })
        .collect()
    }

    #[test]
    fn the_font_probe_of_the_ui_toolkit_is_not_even_trail() {
        let warn = log::Level::Warn;
        let probe = format!(
            "failed to load font Font {{ family: \"{}\" }}: not found",
            cl_core::logs::FONT_PROBE_FAMILY
        );
        assert_eq!(mapped(warn, "gpui::text_system", &probe), "");
        assert_eq!(
            mapped(
                warn,
                "gpui::text_system",
                "failed to load font Font { family: \"Segoe UI\" }"
            ),
            "B"
        );
    }

    #[test]
    fn a_recovered_gpu_device_loss_is_only_trail() {
        let error = log::Level::Error;
        // The records of the NVIDIA driver update of 2026-11-25, as Sentry
        // received them.
        assert_eq!(
            mapped(
                error,
                "gpui_renderer_d3d11",
                "DirectX device lost detected: Error { code: HRESULT(0x887A0005), message: \
                 \"The GPU device instance has been suspended. Use GetDeviceRemovedReason to \
                 determine the appropriate action.\" }"
            ),
            "B"
        );
        assert_eq!(
            mapped(
                error,
                "gpui_renderer_d3d11::directx_renderer",
                "Failed to resize renderer, invalidating devices: Failed to resize swap chain"
            ),
            "B"
        );
        assert_eq!(mapped(error, "", "missing render target view"), "B");
        // The same words from another crate are not gpui's recovery.
        assert_eq!(
            mapped(
                error,
                "wgpu_core::device",
                "DirectX device lost detected: Error { code: HRESULT(0x887A0005) }"
            ),
            "E"
        );
    }

    #[test]
    fn a_hung_gpu_device_is_still_a_report() {
        assert_eq!(
            mapped(
                log::Level::Error,
                "gpui_renderer_d3d11",
                "DirectX device lost detected: Error { code: HRESULT(0x887A0006) }"
            ),
            "E"
        );
    }

    #[test]
    fn a_pointer_held_by_another_desktop_is_only_trail() {
        let error = log::Level::Error;
        // As Sentry received it from an app that Windows started at sign-in.
        assert_eq!(
            mapped(
                error,
                "",
                "unable to get cursor position: Access is denied. (0x80070005)"
            ),
            "B"
        );
        assert_eq!(
            mapped(
                error,
                "",
                "unable to get cursor position: The handle is invalid. (0x80070006)"
            ),
            "E"
        );
    }

    #[test]
    fn a_screen_that_is_turned_off_is_only_trail() {
        let error = log::Level::Error;
        let events = "gpui_platform_windows::events";
        assert_eq!(mapped(error, events, "No monitor detected!"), "B");
        // Any other error of that module, and these words from elsewhere.
        assert_eq!(
            mapped(error, events, "unable to create timer: Access is denied."),
            "E"
        );
        assert_eq!(
            mapped(error, events, "No monitor detected! Closing the window"),
            "E"
        );
        assert_eq!(
            mapped(
                error,
                "gpui_platform_windows::display",
                "No monitor detected!"
            ),
            "E"
        );
        assert_eq!(mapped(error, "codelore_app", "No monitor detected!"), "E");
    }

    #[test]
    fn other_records_map_as_the_filter_says() {
        assert_eq!(mapped(log::Level::Error, "cl_server", "failed"), "E");
        assert_eq!(mapped(log::Level::Warn, "cl_server", "slow"), "B");
        assert_eq!(mapped(log::Level::Info, "codelore_app", "started"), "B");
        assert_eq!(mapped(log::Level::Debug, "cl_wiki", "detail"), "");
        assert_eq!(mapped(log::Level::Error, "panic", "boom"), "");
        assert_eq!(mapped(log::Level::Error, "ureq::unversioned", "x"), "");
        assert_eq!(mapped(log::Level::Error, "sentry", "x"), "");
    }

    #[test]
    fn a_process_that_never_started_reports_sends_nothing() {
        assert!(!sending());
    }
}
