//! Log files of the programs, under `<data dir>/logs`.
//!
//! The desktop app has no console, and the backend it starts has none either,
//! so what they report would otherwise be lost. Each program appends to its
//! own file. A file that grows past [`LIMIT`] is moved aside to
//! `<name>.old.log`, replacing the one before, so a program never keeps more
//! than two.
//!
//! [`init`] sends a program's `log` records to its file and to standard
//! error, so that a program run from a terminal or an IDE shows them there
//! as well. `CODELORE_LOG_DIR` moves the folder (a development run puts it in
//! the repository); `CODELORE_LOG` sets the level.
//!
//! Below Info only CodeLore's own records and GPUI's are kept ([`kept`]),
//! whatever the level: at Debug and Trace an HTTP client writes the address
//! it calls with its query string, and every byte it sends, the token
//! included.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use log::{LevelFilter, Log, Metadata, Record};

use crate::paths::data_dir;

/// Largest a log file grows before it is moved aside.
pub const LIMIT: u64 = 1024 * 1024;

/// Environment variable naming the folder of the log files. A relative path
/// is taken from the working folder.
pub const LOG_DIR_ENV: &str = "CODELORE_LOG_DIR";

/// Environment variable setting the level: `error`, `warn`, `info`, `debug`,
/// `trace` or `off`.
pub const LEVEL_ENV: &str = "CODELORE_LOG";

/// The folder of the log files: `CODELORE_LOG_DIR` (or the legacy
/// `CODEWIKI_LOG_DIR`) when set, otherwise `<data dir>/logs`.
pub fn dir() -> PathBuf {
    dir_in(|name| std::env::var_os(name), data_dir)
}

/// [`dir`], with the environment read through `env` and the data folder
/// given by `data_dir`, which is asked only when no variable names a folder.
fn dir_in(env: impl Fn(&str) -> Option<OsString>, data_dir: impl FnOnce() -> PathBuf) -> PathBuf {
    let legacy_default = crate::paths::default_folders(&env).1.join("logs");
    match crate::env::var_os_with("LOG_DIR", &env) {
        // CodeWiki's default log folder, which a 0.10 bridge passes on: the
        // default one, moved (`crate::paths::names_legacy_default`).
        Some(_) if crate::paths::names_legacy_default(&env, "LOG_DIR", &legacy_default) => {
            crate::paths::default_data_dir_in(&env, crate::paths::moving()).join("logs")
        }
        Some(value) => {
            let dir = PathBuf::from(value);
            // A program this one starts may run in another folder.
            std::path::absolute(&dir).unwrap_or(dir)
        }
        None => data_dir().join("logs"),
    }
}

/// The log file of program `name`: `<log dir>/<name>.log`.
pub fn path(name: &str) -> PathBuf {
    path_in(&dir(), name)
}

fn path_in(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.log"))
}

/// Open the log at `path` for appending, creating its folder, after moving it
/// aside when it is over [`LIMIT`].
pub fn open(path: &Path) -> io::Result<File> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    rotate(path);
    OpenOptions::new().create(true).append(true).open(path)
}

/// Move `path` to `<name>.old.log` beside it when it is over [`LIMIT`].
/// Returns whether it was moved. The file must not be open in this process,
/// or Windows refuses the move.
pub fn rotate(path: &Path) -> bool {
    if !fs::metadata(path).is_ok_and(|meta| meta.len() > LIMIT) {
        return false;
    }
    let old = path.with_extension("old.log");
    let _ = fs::remove_file(&old);
    fs::rename(path, &old).is_ok()
}

/// The length of a log file at which the next move aside is tried. A file
/// still over [`LIMIT`] after a try was held open by another process, which
/// Windows does not let move; reopening it for every line would only repeat
/// the failure, so the next try waits for another [`LIMIT`] of growth.
fn next_rotation(len: u64) -> u64 {
    if len > LIMIT {
        len.saturating_add(LIMIT)
    } else {
        LIMIT
    }
}

/// The open file, how long it is, and when to try moving it aside.
struct Sink {
    file: File,
    len: u64,
    rotate_at: u64,
}

impl Sink {
    fn open(path: &Path) -> Option<Self> {
        let file = open(path).ok()?;
        let len = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        Some(Self {
            file,
            len,
            rotate_at: next_rotation(len),
        })
    }
}

/// The level of a logger, which can change while the program runs.
#[derive(Clone)]
struct Level(Arc<AtomicUsize>);

/// The levels from the quietest to the most detailed, with the name
/// `CODELORE_LOG` and the settings use for each.
const LEVELS: [(LevelFilter, &str); 6] = [
    (LevelFilter::Off, "off"),
    (LevelFilter::Error, "error"),
    (LevelFilter::Warn, "warn"),
    (LevelFilter::Info, "info"),
    (LevelFilter::Debug, "debug"),
    (LevelFilter::Trace, "trace"),
];

impl Level {
    fn new(level: LevelFilter) -> Self {
        let cell = Self(Arc::new(AtomicUsize::new(0)));
        cell.set(level);
        cell
    }

    fn get(&self) -> LevelFilter {
        LEVELS[self.0.load(Ordering::Relaxed).min(LEVELS.len() - 1)].0
    }

    fn set(&self, level: LevelFilter) {
        let index = LEVELS.iter().position(|(l, _)| *l == level).unwrap_or(0);
        self.0.store(index, Ordering::Relaxed);
    }
}

/// The level of the logger [`init`] installed, kept so that [`set_level`]
/// can change it.
static INSTALLED: OnceLock<Level> = OnceLock::new();

/// A `log` logger that appends to a file and echoes to standard error.
struct Logger {
    /// `None` for a logger that only prints.
    path: Option<PathBuf>,
    level: Level,
    console: bool,
    /// `None` after a failed reopen; file records are then dropped.
    sink: Mutex<Option<Sink>>,
}

impl Logger {
    fn new(path: Option<PathBuf>, level: LevelFilter, console: bool) -> Self {
        let sink = path.as_deref().and_then(Sink::open);
        Self {
            path,
            level: Level::new(level),
            console,
            sink: Mutex::new(sink),
        }
    }

    fn write_file(&self, line: &str) {
        let Some(path) = &self.path else {
            return;
        };
        // A panic while the lock was held must not silence the log.
        let mut sink = self
            .sink
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if sink.as_ref().is_some_and(|s| s.len > s.rotate_at) {
            // Close the file first: Windows will not move an open one.
            *sink = None;
            *sink = Sink::open(path);
        }
        if let Some(sink) = sink.as_mut()
            && sink.file.write_all(line.as_bytes()).is_ok()
        {
            sink.len += line.len() as u64;
        }
    }
}

/// One log line: time, level, where it came from, and the message.
fn line(time: SystemTime, record: &Record) -> String {
    format!(
        "{} {:<5} {}: {}\n",
        timestamp(time),
        record.level(),
        record.target(),
        record.args()
    )
}

/// Whether a record's `target` is CodeLore's own or GPUI's, by the crate it
/// names first: a crate of this workspace (`codelore`, `codelore_app`,
/// `cl_core`, `openui_lang`, …) or one of the UI toolkit (`gpui`,
/// `gpui_renderer_d3d11`, …).
fn own(target: &str) -> bool {
    let krate = target.split("::").next().unwrap_or(target);
    krate == "codelore"
        || krate == "openui_lang"
        || krate == "legacy_names"
        || krate == "gpui"
        || ["codelore_", "cl_", "gpui_"]
            .iter()
            .any(|prefix| krate.starts_with(prefix))
}

/// Whether a record at `level` from `target` may be kept at all, before the
/// chosen level is asked: every record at Info and above, and below that
/// only CodeLore's own and GPUI's ([`own`]). What another crate says at Debug
/// or Trace is never kept. `ureq` writes there the address of each request
/// with its query string, and each byte it sends and receives: the backend's
/// token, a key of an embedding server, the text of a note.
fn kept(level: log::Level, target: &str) -> bool {
    level <= log::Level::Info || own(target)
}

/// The family `gpui-component` asks gpui for on purpose, to learn the
/// fallback font (`theme/mono_font.rs`, `MISSING_FONT_FAMILY`).
pub const FONT_PROBE_FAMILY: &str = "gpui-kit-font-that-is-not-installed";

/// Whether a record is gpui's `failed to load font` about [`FONT_PROBE_FAMILY`]
/// (`text_system.rs`, target `gpui::text_system`): a probe that fails by
/// design, noise in the log and in the trail of a report. A real missing font
/// is another record and stays.
pub fn is_font_probe(record: &Record) -> bool {
    record.target().starts_with("gpui") && record.level() == log::Level::Warn && {
        let message = record.args().to_string();
        message.starts_with("failed to load font") && message.contains(FONT_PROBE_FAMILY)
    }
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level.get() && kept(metadata.level(), metadata.target())
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) || is_font_probe(record) {
            return;
        }
        let line = line(SystemTime::now(), record);
        if self.console {
            // No console (a release build of the app) or a closed pipe: the
            // file still has the line.
            let _ = io::stderr().write_all(line.as_bytes());
        }
        self.write_file(&line);
    }

    fn flush(&self) {}
}

/// The level named by `value` (the value of `CODELORE_LOG`), or `default`
/// when it is unset or unknown.
pub fn level_from(value: Option<&str>, default: LevelFilter) -> LevelFilter {
    value.and_then(level_named).unwrap_or(default)
}

/// The level `name` names, as `CODELORE_LOG` and the settings spell it.
pub fn level_named(name: &str) -> Option<LevelFilter> {
    let name = name.trim().to_ascii_lowercase();
    LEVELS
        .iter()
        .find(|(_, known)| *known == name)
        .map(|(level, _)| *level)
}

/// The name of `level`, as `CODELORE_LOG` and the settings spell it.
pub fn level_name(level: LevelFilter) -> &'static str {
    LEVELS
        .iter()
        .find(|(known, _)| *known == level)
        .map_or("info", |(_, name)| name)
}

/// The level `CODELORE_LOG` names, when it names one. It wins over a level
/// the program would choose itself.
pub fn level_in_env() -> Option<LevelFilter> {
    level_in(|name| std::env::var(name).ok())
}

/// [`level_in_env`], with the environment read through `env`: `CODELORE_LOG`,
/// else the legacy `CODEWIKI_LOG`.
fn level_in(env: impl Fn(&str) -> Option<String>) -> Option<LevelFilter> {
    crate::env::var_with("LOG", env).and_then(|value| level_named(&value))
}

/// The variable that sets the level ([`level_in_env`]): `CODELORE_LOG`, or
/// `CODEWIKI_LOG` when only that one names a level.
pub fn level_set_by() -> Option<String> {
    level_set_by_in(|name| std::env::var(name).ok())
}

fn level_set_by_in(env: impl Fn(&str) -> Option<String>) -> Option<String> {
    level_in(&env)?;
    crate::env::set_name_with(LEVEL_ENV, env)
}

fn level(default: LevelFilter) -> LevelFilter {
    level_in_env().unwrap_or(default)
}

/// The level of the installed logger: records at it and above are kept.
pub fn current_level() -> LevelFilter {
    INSTALLED
        .get()
        .map_or_else(log::max_level, |level| level.get())
}

/// Change the level of the logger [`init`] installed, from the next record
/// on. Nothing happens in a program that installed none.
pub fn set_level(level: LevelFilter) {
    if let Some(installed) = INSTALLED.get() {
        installed.set(level);
        // The `log` macros check this before they reach the logger.
        log::set_max_level(level);
    }
}

/// Records made before a logger was installed, such as the move of the data
/// folder ([`crate::paths::migrated`]), which happens when the log's own
/// folder is first asked for. [`install`] writes them.
static EARLY: Mutex<Vec<(log::Level, String)>> = Mutex::new(Vec::new());

/// Log `message` at `level` now, or, before [`init`] installed a logger,
/// as soon as it does.
pub(crate) fn note(level: log::Level, message: String) {
    if INSTALLED.get().is_some() {
        log::log!(level, "{message}");
    } else if let Ok(mut early) = EARLY.lock() {
        early.push((level, message));
    }
}

/// Install `logger`, whose level is `level`, as the process logger. False
/// when one is set already.
fn install(logger: Box<dyn Log>, level: Level) -> bool {
    if log::set_boxed_logger(logger).is_err() {
        return false;
    }
    log::set_max_level(level.get());
    let _ = INSTALLED.set(level);
    let early = EARLY.lock().map(|mut early| std::mem::take(&mut *early));
    for (level, message) in early.unwrap_or_default() {
        log::log!(level, "{message}");
    }
    true
}

/// Send the `log` records of program `name` at `default` and above (or at
/// the level in `CODELORE_LOG`) to `<log dir>/<name>.log` and to standard
/// error, and log every panic. Call first in `main`. Returns the file's path,
/// or `None` when the folder is not writable (the records then go to
/// standard error only) or a logger was installed already.
pub fn init(name: &str, default: LevelFilter) -> Option<PathBuf> {
    init_with(name, default, |logger| logger)
}

/// [`init`], with the file logger passed through `wrap` before it is
/// installed: `cl-telemetry` puts it inside the logger that also hands
/// records to Sentry. The level stays the file logger's, so [`set_level`]
/// still changes it.
pub fn init_with(
    name: &str,
    default: LevelFilter,
    wrap: impl FnOnce(Box<dyn Log>) -> Box<dyn Log>,
) -> Option<PathBuf> {
    let path = path(name);
    let logger = Logger::new(Some(path.clone()), level(default), true);
    let writing = logger.sink.lock().is_ok_and(|sink| sink.is_some());
    let level = logger.level.clone();
    if !install(wrap(Box::new(logger)), level) {
        return None;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!(target: "panic", "{info}");
        previous(info);
    }));
    // `scripts/vm/test-release.ps1` finds the start by "started with".
    log::info!(
        "{name} {} started with {:?} (pid {}); logs in {}",
        crate::VERSION,
        std::env::args().skip(1).collect::<Vec<_>>(),
        std::process::id(),
        dir().display()
    );
    writing.then_some(path)
}

/// Send `log` records at `default` and above (or at the level in
/// `CODELORE_LOG`) to standard error only, for a command run in a terminal.
pub fn init_console(default: LevelFilter) {
    let logger = Logger::new(None, level(default), true);
    let level = logger.level.clone();
    install(Box::new(logger), level);
}

/// `time` in UTC as `2026-11-13T20:03:13.123Z`, the form every log line
/// starts with.
pub fn timestamp(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = since.as_secs();
    let (year, month, day) = civil_date((seconds / 86_400) as i64);
    let of_day = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60,
        since.subsec_millis()
    )
}

/// The calendar date `days` days after 1970-01-01, in the proleptic
/// Gregorian calendar (Howard Hinnant's `civil_from_days`).
fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// A fresh folder under the system's temporary folder, removed when the
    /// test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("codelore-logs-{test}-{}", std::process::id()));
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
    fn dates_are_counted_from_1970() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(-1), (1969, 12, 31));
        // A leap day, and the first day of a year.
        assert_eq!(civil_date(11_016), (2000, 2, 29));
        assert_eq!(civil_date(19_723), (2024, 1, 1));
        assert_eq!(civil_date(20_405), (2025, 11, 13));
    }

    #[test]
    fn a_timestamp_is_utc_to_the_millisecond() {
        let time = UNIX_EPOCH + Duration::from_millis(1_704_067_200_000 + 3_723_045);
        assert_eq!(timestamp(time), "2024-01-01T01:02:03.045Z");
        assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
    }

    #[test]
    fn opening_creates_the_folder_and_appends() {
        let scratch = Scratch::new("append");
        let log = scratch.0.join("logs").join("app.log");
        writeln!(open(&log).unwrap(), "one").unwrap();
        writeln!(open(&log).unwrap(), "two").unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "one\ntwo\n");
    }

    #[test]
    fn a_full_log_is_moved_aside_and_the_older_one_dropped() {
        let scratch = Scratch::new("rotate");
        fs::create_dir_all(&scratch.0).unwrap();
        let log = scratch.0.join("backend.log");
        let old = scratch.0.join("backend.old.log");
        fs::write(&old, "oldest").unwrap();
        fs::write(&log, vec![b'x'; LIMIT as usize + 1]).unwrap();
        writeln!(open(&log).unwrap(), "fresh").unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "fresh\n");
        assert_eq!(fs::metadata(&old).unwrap().len(), LIMIT + 1);
    }

    #[test]
    fn a_log_under_the_limit_stays_where_it_is() {
        let scratch = Scratch::new("small");
        fs::create_dir_all(&scratch.0).unwrap();
        let log = scratch.0.join("app.log");
        fs::write(&log, "small").unwrap();
        assert!(!rotate(&log));
        assert!(!scratch.0.join("app.old.log").exists());
    }

    #[test]
    fn each_program_has_its_own_file_in_the_logs_folder() {
        let dir = std::env::temp_dir().join("codelore-logs");
        let app = path_in(&dir, "app");
        assert_eq!(app.file_name().unwrap(), "app.log");
        assert_eq!(app.parent().unwrap(), dir);
        assert_ne!(path_in(&dir, "app"), path_in(&dir, "backend"));
    }

    /// The environment `vars` describes, with `LOG_DIR` named by its suffix.
    fn log_dir_env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let vars: Vec<(String, OsString)> = vars
            .iter()
            .map(|(name, value)| (name.to_string(), OsString::from(value)))
            .collect();
        move |name| {
            vars.iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn the_folder_is_the_data_folder_unless_the_environment_names_one() {
        let data = std::env::temp_dir().join("codelore-data-for-logs");
        let data_dir = || data.clone();
        assert_eq!(dir_in(log_dir_env(&[]), data_dir), data.join("logs"));
        assert_eq!(
            dir_in(log_dir_env(&[(LOG_DIR_ENV, "")]), data_dir),
            data.join("logs")
        );
        // A relative folder is fixed against the working folder, so that a
        // program started from here writes to the same place.
        let relative = dir_in(log_dir_env(&[(LOG_DIR_ENV, "logs")]), data_dir);
        assert!(relative.is_absolute(), "{}", relative.display());
        assert_eq!(relative, std::env::current_dir().unwrap().join("logs"));
        let absolute = std::env::temp_dir().join("codelore-logs");
        let named = absolute.to_str().unwrap();
        assert_eq!(
            dir_in(log_dir_env(&[(LOG_DIR_ENV, named)]), data_dir),
            absolute
        );
        // The legacy name works alone; the new one wins over it.
        let old = std::env::temp_dir().join("codewiki-logs");
        let old_named = old.to_str().unwrap();
        assert_eq!(
            dir_in(log_dir_env(&[("CODEWIKI_LOG_DIR", old_named)]), data_dir),
            old
        );
        assert_eq!(
            dir_in(
                log_dir_env(&[(LOG_DIR_ENV, named), ("CODEWIKI_LOG_DIR", old_named)]),
                data_dir
            ),
            absolute
        );
    }

    #[test]
    fn the_old_default_log_folder_under_the_legacy_name_alone_is_the_default() {
        let local = std::env::temp_dir().join("codelore-local-for-logs");
        let old = local.join(crate::paths::LEGACY_APP_FOLDER).join("logs");
        let old_named = format!("{}\\", old.display());
        let local_named = local.to_str().unwrap();
        let data = std::env::temp_dir().join("codelore-chosen-data");
        let data_dir = || data.clone();
        // A CodeWiki 0.10 bridge passed it on: the default folder's logs.
        assert_eq!(
            dir_in(
                log_dir_env(&[
                    ("CODEWIKI_LOG_DIR", &old_named),
                    ("LOCALAPPDATA", local_named)
                ]),
                data_dir
            ),
            local.join(crate::paths::APP_FOLDER).join("logs")
        );
        // Named under the new name, it is a choice.
        let chosen = dir_in(
            log_dir_env(&[(LOG_DIR_ENV, &old_named), ("LOCALAPPDATA", local_named)]),
            data_dir,
        );
        assert_eq!(
            chosen.to_string_lossy().trim_end_matches('\\'),
            old.to_string_lossy()
        );
    }

    #[test]
    fn the_level_is_read_under_the_new_name_then_the_legacy_one() {
        let env = |vars: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                vars.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.to_string())
            }
        };
        assert_eq!(
            level_in(env(&[("CODEWIKI_LOG", "debug")])),
            Some(LevelFilter::Debug)
        );
        assert_eq!(
            level_in(env(&[("CODELORE_LOG", "warn"), ("CODEWIKI_LOG", "debug")])),
            Some(LevelFilter::Warn)
        );
        assert_eq!(
            level_in(env(&[("CODELORE_LOG", ""), ("CODEWIKI_LOG", "trace")])),
            Some(LevelFilter::Trace)
        );
        assert_eq!(level_in(env(&[])), None);
        // And the variable that set it is named.
        assert_eq!(
            level_set_by_in(env(&[("CODEWIKI_LOG", "debug")])).as_deref(),
            Some("CODEWIKI_LOG")
        );
        assert_eq!(
            level_set_by_in(env(&[("CODELORE_LOG", "warn"), ("CODEWIKI_LOG", "debug")])).as_deref(),
            Some("CODELORE_LOG")
        );
        assert_eq!(level_set_by_in(env(&[("CODEWIKI_LOG", "loud")])), None);
        assert_eq!(level_set_by_in(env(&[])), None);
    }

    #[test]
    fn the_level_comes_from_the_environment_or_the_default() {
        assert_eq!(level_from(None, LevelFilter::Info), LevelFilter::Info);
        assert_eq!(level_from(None, LevelFilter::Warn), LevelFilter::Warn);
        assert_eq!(
            level_from(Some("debug"), LevelFilter::Info),
            LevelFilter::Debug
        );
        assert_eq!(
            level_from(Some(" TRACE "), LevelFilter::Info),
            LevelFilter::Trace
        );
        assert_eq!(
            level_from(Some("info"), LevelFilter::Warn),
            LevelFilter::Info
        );
        assert_eq!(level_from(Some("off"), LevelFilter::Info), LevelFilter::Off);
        assert_eq!(
            level_from(Some("loud"), LevelFilter::Warn),
            LevelFilter::Warn
        );
    }

    #[test]
    fn a_failed_move_is_tried_again_only_after_more_growth() {
        assert_eq!(next_rotation(0), LIMIT);
        assert_eq!(next_rotation(LIMIT), LIMIT);
        assert_eq!(next_rotation(LIMIT + 10), 2 * LIMIT + 10);
    }

    fn send(logger: &Logger, level: log::Level, message: &str) {
        send_from(logger, level, "test", message);
    }

    fn send_from(logger: &Logger, level: log::Level, target: &str, message: &str) {
        logger.log(
            &Record::builder()
                .args(format_args!("{message}"))
                .level(level)
                .target(target)
                .build(),
        );
    }

    #[test]
    fn below_info_only_our_own_records_are_kept() {
        use log::Level::{Debug, Error, Info, Trace, Warn};
        // Info and above, whoever says it.
        for level in [Error, Warn, Info] {
            assert!(kept(level, "ureq::run"));
            assert!(kept(level, "panic"));
            assert!(kept(level, "page"));
        }
        for level in [Debug, Trace] {
            // The crates of this workspace and of the UI toolkit.
            for target in [
                "codelore",
                "codelore::main",
                "codelore_app::review_view",
                "codelore_mcp",
                "cl_client",
                "cl_server::api",
                "openui_lang::parse",
                "gpui::arena",
                "gpui_renderer_d3d11::directx_renderer",
            ] {
                assert!(kept(level, target), "{target}");
            }
            // Everything else: the HTTP client and TLS above all, and any
            // name that only looks like ours.
            for target in [
                "ureq::run",
                "ureq_proto::util",
                "ureq::unversioned::transport::tcp",
                "rustls::client::hs",
                "hyper::proto",
                "sentry",
                "test",
                "page",
                "",
                "codelorex::main",
                "cl",
                "gpuikit",
                "x::cl_core",
            ] {
                assert!(!kept(level, target), "{target}");
            }
        }
    }

    /// A crate added to the workspace logs like the others.
    #[test]
    fn every_crate_of_the_workspace_is_our_own() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut seen = 0;
        for entry in fs::read_dir(crates).unwrap() {
            let dir = entry.unwrap().path();
            if !dir.join("Cargo.toml").is_file() {
                continue;
            }
            let name = dir.file_name().unwrap().to_string_lossy().replace('-', "_");
            assert!(own(&name), "{name}");
            assert!(own(&format!("{name}::module")), "{name}");
            seen += 1;
        }
        assert!(seen > 10, "{seen} crates found in {}", crates.display());
    }

    #[test]
    fn another_crates_details_never_reach_the_file() {
        let scratch = Scratch::new("foreign");
        let log = scratch.0.join("logs").join("app.log");
        let logger = Logger::new(Some(log.clone()), LevelFilter::Trace, false);
        send_from(
            &logger,
            log::Level::Trace,
            "ureq_proto::util",
            "authorization: Bearer secret",
        );
        send_from(
            &logger,
            log::Level::Debug,
            "ureq::run",
            "GET http://host/v1/search?q=secret",
        );
        send_from(&logger, log::Level::Trace, "cl_client", "our own detail");
        send_from(&logger, log::Level::Warn, "ureq::pool", "a warning stays");
        let text = fs::read_to_string(&log).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(!text.contains("secret"), "{text}");
        assert!(lines[0].ends_with(" TRACE cl_client: our own detail"));
        assert!(lines[1].ends_with(" WARN  ureq::pool: a warning stays"));
    }

    #[test]
    fn gpuis_failure_to_load_the_probe_family_is_not_written() {
        let scratch = Scratch::new("font-probe");
        let log = scratch.0.join("logs").join("app.log");
        let logger = Logger::new(Some(log.clone()), LevelFilter::Trace, false);
        send_from(
            &logger,
            log::Level::Warn,
            "gpui::text_system",
            &format!("failed to load font Font {{ family: \"{FONT_PROBE_FAMILY}\" }}: not found"),
        );
        send_from(
            &logger,
            log::Level::Warn,
            "gpui::text_system",
            "failed to load font Font { family: \"Segoe UI\" }: not found",
        );
        let text = fs::read_to_string(&log).unwrap();
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(text.contains("Segoe UI"), "{text}");
    }

    #[test]
    fn records_at_the_level_and_above_reach_the_file() {
        let scratch = Scratch::new("logger");
        let log = scratch.0.join("logs").join("backend.log");
        let logger = Logger::new(Some(log.clone()), LevelFilter::Info, false);
        send(&logger, log::Level::Info, "listening");
        send(&logger, log::Level::Debug, "too detailed");
        send(&logger, log::Level::Warn, "slow");
        let text = fs::read_to_string(&log).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].ends_with(" INFO  test: listening"), "{}", lines[0]);
        assert!(lines[1].ends_with(" WARN  test: slow"), "{}", lines[1]);
        // Each line starts with its time.
        assert_eq!(&lines[0][4..5], "-");
        assert_eq!(&lines[0][23..24], "Z");
    }

    #[test]
    fn the_level_changes_while_the_logger_is_in_use() {
        let scratch = Scratch::new("level");
        let log = scratch.0.join("logs").join("app.log");
        let logger = Logger::new(Some(log.clone()), LevelFilter::Info, false);
        send_from(&logger, log::Level::Debug, "cl_core", "dropped");
        logger.level.set(LevelFilter::Debug);
        send_from(&logger, log::Level::Debug, "cl_core", "kept");
        logger.level.set(LevelFilter::Warn);
        send(&logger, log::Level::Info, "dropped again");
        send(&logger, log::Level::Error, "kept too");
        logger.level.set(LevelFilter::Off);
        send(&logger, log::Level::Error, "nothing is kept");
        let text = fs::read_to_string(&log).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].ends_with(" DEBUG cl_core: kept"), "{}", lines[0]);
        assert!(lines[1].ends_with(" ERROR test: kept too"), "{}", lines[1]);
    }

    #[test]
    fn a_level_has_one_name_everywhere() {
        for (level, name) in LEVELS {
            assert_eq!(level_named(name), Some(level));
            assert_eq!(level_name(level), name);
            assert_eq!(Level::new(level).get(), level);
        }
        assert_eq!(level_named(" Debug "), Some(LevelFilter::Debug));
        assert_eq!(level_named("verbose"), None);
        assert_eq!(level_named(""), None);
    }

    #[test]
    fn a_logger_without_a_file_only_prints() {
        let logger = Logger::new(None, LevelFilter::Info, false);
        send(&logger, log::Level::Info, "nothing to write to");
        assert!(logger.sink.lock().unwrap().is_none());
    }

    #[test]
    fn a_full_file_is_moved_aside_while_logging() {
        let scratch = Scratch::new("full");
        fs::create_dir_all(&scratch.0).unwrap();
        let log = scratch.0.join("app.log");
        let logger = Logger::new(Some(log.clone()), LevelFilter::Info, false);
        send(&logger, log::Level::Info, &"x".repeat(LIMIT as usize + 1));
        send(&logger, log::Level::Info, "fresh");
        assert!(fs::read_to_string(&log).unwrap().ends_with("test: fresh\n"));
        assert!(scratch.0.join("app.old.log").exists());
    }

    /// Another process holds the file and Windows refuses the move: the
    /// logger goes on appending and does not try again on the next line.
    #[cfg(windows)]
    #[test]
    fn a_file_held_elsewhere_is_kept_and_appended_to() {
        use std::os::windows::fs::OpenOptionsExt as _;
        const FILE_SHARE_READ: u32 = 1;
        const FILE_SHARE_WRITE: u32 = 2;

        let scratch = Scratch::new("held");
        fs::create_dir_all(&scratch.0).unwrap();
        let log = scratch.0.join("mcp.log");
        fs::write(&log, vec![b'x'; LIMIT as usize + 1]).unwrap();
        // Open without FILE_SHARE_DELETE, so the file cannot be renamed.
        let _held = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&log)
            .unwrap();
        let logger = Logger::new(Some(log.clone()), LevelFilter::Info, false);
        send(&logger, log::Level::Info, "still here");
        assert!(!scratch.0.join("mcp.old.log").exists());
        assert!(
            fs::read_to_string(&log)
                .unwrap()
                .ends_with("test: still here\n")
        );
        let sink = logger.sink.lock().unwrap();
        let sink = sink.as_ref().unwrap();
        assert!(sink.rotate_at > sink.len + LIMIT / 2);
    }
}
