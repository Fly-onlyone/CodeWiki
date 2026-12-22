//! The backend on this machine: whether it runs, starting one, and stopping
//! one that hung or was replaced.
//!
//! A backend counts as gone only when nothing listens on its port or its
//! process has ended. One whose process lives and whose port is open but that
//! answers slowly is busy, as on a starved machine, and is kept: a client
//! never starts a backend beside a live one for the same data directory. The
//! process is known by the `Child` this program kept when it started it, or
//! else by the lock the backend holds (`cw_core::backend_lock`), which also
//! makes a second `codelore serve` exit at once. A refused connection does
//! not make a backend gone while its process holds the lock: one that is
//! starting, or stalled before it accepts, may refuse.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use cw_core::backend_lock;
use serde_json::Value;

use crate::{
    BACKEND_FILE, Backend, Health, Origin, STARTUP_TIMEOUT, STOP_TIMEOUT, codelore_binary, health,
    is_older, start_failure,
};

/// A backend on this machine: the data directory it serves and, when
/// `backend.json` named it, its process.
#[derive(Debug, Clone)]
pub(crate) struct Process {
    pub(crate) data_dir: PathBuf,
    pub(crate) pid: Option<u32>,
}

/// Whether a backend runs, as far as a client can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// It answers `/v1/health`.
    Answers,
    /// It does not answer in time, but its process lives and its port is
    /// open: it is busy. Keep it.
    Busy,
    /// Nothing listens at its address, or its process has ended.
    Gone,
}

/// [`Presence`], with the version a backend that answers reports.
pub(crate) enum Probe {
    Answers(String),
    Busy,
    Gone,
}

/// How long asking a backend to stop may take when it is being replaced. A
/// busy backend may take the request and answer late; it stops once it gets
/// to it, and the wait for its process covers that. The quit has its own
/// budget ([`stop_started_within`]).
const ASK_TIMEOUT: Duration = Duration::from_secs(2);

/// A backend this process started.
#[derive(Debug)]
pub(crate) struct Started {
    pub(crate) child: Child,
    /// Its address and token, once `backend.json` named its process: it
    /// listened. Quit asks it to stop with them.
    pub(crate) published: Option<(String, String)>,
}

impl Started {
    pub(crate) fn new(child: Child) -> Self {
        Self {
            child,
            published: None,
        }
    }

    fn runs(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

/// The backends this process starts.
#[derive(Debug, Default)]
pub(crate) struct Starts {
    /// Every backend this process started that may still run, the last one
    /// started last. While one runs no other is started, however long it
    /// takes to listen (a cold disk, a virus scan of a new program) and
    /// whether or not it answers now: the app may try twice at once, by
    /// itself and by the user's "Try again".
    pub(crate) children: Vec<Started>,
    /// A call is starting a backend outside the lock; the others wait for it.
    pub(crate) spawning: bool,
    /// No backend is started while this is set ([`hold_starts`]).
    pub(crate) held: bool,
}

pub(crate) static STARTS: Mutex<Starts> = Mutex::new(Starts {
    children: Vec::new(),
    spawning: false,
    held: false,
});

/// `backend.json` in `data_dir`, as JSON.
fn backend_file(data_dir: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(data_dir.join(BACKEND_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// The process that `backend.json` in `data_dir` names, if it names one.
pub(crate) fn published_pid(data_dir: &Path) -> Option<u32> {
    backend_file(data_dir)?["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok())
}

pub(crate) fn starts() -> MutexGuard<'static, Starts> {
    lock(&STARTS)
}

pub(crate) fn lock(starts: &Mutex<Starts>) -> MutexGuard<'_, Starts> {
    starts.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keep this process from starting a backend, or let it again. The app holds
/// starts while an update replaces the programs: a backend started then
/// would run the program being replaced.
pub fn hold_starts(held: bool) {
    starts().held = held;
}

/// Whether a backend ended because another one holds the lock of its data
/// directory: it is no failure, the holder is the one to use.
fn found_lock_held(status: ExitStatus) -> bool {
    status.code() == Some(i32::from(backend_lock::HELD_EXIT))
}

/// What a start does next.
enum Step {
    /// A backend is starting, runs or holds the lock: wait for it to answer.
    Wait,
    /// The start is taken on: make it ([`spawn_claimed`]).
    Spawn,
    /// The backend this call started ended without answering.
    Failed(ExitStatus),
}

impl Starts {
    /// Note the address and token of a backend started here once
    /// `backend.json` in `data_dir` names its process.
    pub(crate) fn notice_published(&mut self, data_dir: &Path) {
        let Some(file) = backend_file(data_dir) else {
            return;
        };
        let pid = file["pid"].as_u64();
        let (Some(url), Some(token)) = (file["url"].as_str(), file["token"].as_str()) else {
            return;
        };
        for started in &mut self.children {
            if started.published.is_none() && pid == Some(u64::from(started.child.id())) {
                started.published = Some((url.to_string(), token.to_string()));
            }
        }
    }

    /// Whether the backend started here with process `pid` still runs;
    /// `None` when this process did not start it.
    fn child_alive(&mut self, pid: u32) -> Option<bool> {
        self.children
            .iter_mut()
            .find(|started| started.child.id() == pid)
            .map(Started::runs)
    }

    /// End the backend started here with process `pid`. False when this
    /// process did not start it.
    fn end_child(&mut self, pid: u32) -> bool {
        let Some(started) = self.children.iter_mut().find(|s| s.child.id() == pid) else {
            return false;
        };
        if started.runs() {
            let _ = started.child.kill();
        }
        let _ = started.child.wait();
        true
    }

    /// Forget the backends that ended, but the last one: how it ended tells
    /// a start whether it failed.
    fn prune(&mut self) {
        let last = self.children.len().saturating_sub(1);
        let mut index = 0;
        self.children.retain_mut(|started| {
            let keep = index == last || started.runs();
            index += 1;
            keep
        });
    }

    /// What a start for `data_dir` does now. `mine` is the process of the
    /// backend this call started, if it started one.
    fn step(&mut self, data_dir: &Path, mine: Option<u32>) -> Result<Step, String> {
        if self.spawning {
            return Ok(Step::Wait);
        }
        self.notice_published(data_dir);
        self.prune();
        // Never beside a backend of this process that still runs, whether
        // it is starting, ending or hung.
        if self.children.iter_mut().any(Started::runs) {
            return Ok(Step::Wait);
        }
        if let Some(last) = self.children.last_mut()
            && Some(last.child.id()) == mine
            && let Ok(Some(status)) = last.child.try_wait()
            && !found_lock_held(status)
        {
            return Ok(Step::Failed(status));
        }
        // Never beside a backend of another process either: one holds the
        // lock while it starts, serves and finishes its requests.
        if backend_lock::held(data_dir) == Some(true) {
            return Ok(Step::Wait);
        }
        self.claim(data_dir)?;
        Ok(Step::Spawn)
    }

    /// Take a start on: delete `backend.json` in `data_dir` and mark the
    /// start under way, for [`spawn_claimed`] to make. Refused while starts
    /// are held.
    pub(crate) fn claim(&mut self, data_dir: &Path) -> Result<(), String> {
        if self.held {
            return Err("no backend is started while CodeLore is being updated".into());
        }
        // No backend runs for the folder (none holds its lock): the file
        // names one that ended, and would only mislead the wait for the new
        // one.
        let _ = std::fs::remove_file(data_dir.join(BACKEND_FILE));
        self.spawning = true;
        Ok(())
    }
}

/// Make the start that [`Starts::claim`] took on, keep its child and return
/// its process.
fn spawn_claimed(
    starts: &Mutex<Starts>,
    spawn: &mut impl FnMut() -> Result<Child, String>,
) -> Result<u32, String> {
    // Outside the lock: starting a program can take a while (a virus scan of
    // it), and the app calls `hold_starts` on its UI thread. `spawning` keeps
    // the other calls waiting meanwhile.
    let child = spawn();
    let mut starts = lock(starts);
    starts.spawning = false;
    let child = child?;
    let pid = child.id();
    starts.children.push(Started::new(child));
    Ok(pid)
}

/// `CreateProcess` flags: no console window, and the normal priority.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;

/// Start `codelore serve` in the background.
pub(crate) fn spawn_backend(data_dir: &Path) -> Result<Child, String> {
    let binary = codelore_binary();
    log::info!("starting a backend: {}", binary.display());
    serve_command(&binary, data_dir)
        .spawn()
        .map_err(|e| start_failure(&binary, &e))
}

/// The command that starts `binary serve` for `data_dir` ([`spawn_backend`]).
pub(crate) fn serve_command(binary: &Path, data_dir: &Path) -> Command {
    let mut serve = Command::new(binary);
    serve
        .arg("serve")
        // The backend writes `backend.json` where this program waits for
        // it. Without the variable, a release `codelore` found on `PATH`
        // would use the installed CodeLore's folder, not a development
        // build's (`cw_core::paths::APP_FOLDER`).
        .env(cw_core::paths::DATA_DIR_ENV, data_dir)
        // The backend writes `backend.log` itself, in the folder this
        // program logs to, a relative `CODELORE_LOG_DIR` included.
        .env(cw_core::logs::LOG_DIR_ENV, cw_core::logs::dir())
        // The mark of a program started under CodeWiki's names, which this
        // one has when a shim started it (`codewiki-mcp`, `codewiki`): the
        // backend serves every client, the app and renamed plugins too, for
        // as long as it runs.
        .env_remove(cw_core::env::LEGACY_ENV)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // Not inherited: a pipe from here that nobody reads any more (an
        // IDE that stopped this program, an agent host) fills up and
        // stalls the backend. Its own log has what it reports.
        .stderr(Stdio::null());
    // `codelore` is a console program. Started by the desktop app, which
    // has no console, it would get a console window of its own: a black
    // terminal on top of the app, and on Windows 11 the backend then waits
    // for that terminal before it serves (147 s on a slow machine, against
    // 0.6 s without one, in a clean-Windows test on 2026-11-13). Closing
    // the terminal would also stop the backend.
    // At normal priority, named: a process inherits the idle priority of the
    // one that starts it, and the desktop app runs at idle priority while
    // nobody uses it (Windows' efficiency mode). The backend scans and syncs
    // for coding agents too, which must not wait for the app's user.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        serve.creation_flags(CREATE_NO_WINDOW | NORMAL_PRIORITY_CLASS);
    }
    serve
}

/// How long the request to stop the backend in use may wait for its answer
/// as the app quits, when this process did not start that backend.
const QUIT_ASK_TIMEOUT: Duration = Duration::from_millis(120);

/// Stop the backends as the app quits, within `budget` in all, for GPUI
/// gives the quit 200 ms: every backend this process started
/// ([`stop_started_within`]), and `in_use` when this process did not start
/// it. That one is only asked, for another program started it and may still
/// use it.
pub fn stop_on_quit(in_use: Option<&Backend>, budget: Duration) {
    stop_on_quit_in(&STARTS, in_use, budget);
}

pub(crate) fn stop_on_quit_in(starts: &Mutex<Starts>, in_use: Option<&Backend>, budget: Duration) {
    let deadline = Instant::now() + budget;
    let foreign = in_use.filter(|backend| !backend.is_remote() && !backend.started_in(starts));
    stop_started_in(starts, budget);
    let Some(backend) = foreign else { return };
    let left = deadline
        .saturating_duration_since(Instant::now())
        .min(QUIT_ASK_TIMEOUT);
    if left.is_zero() {
        log::warn!(
            "no time was left to ask the backend at {} to stop",
            backend.url
        );
        return;
    }
    match backend.shutdown_within(left) {
        Ok(()) => log::info!("asked the backend at {} to stop", backend.url),
        Err(e) => log::warn!("could not ask the backend at {} to stop: {e}", backend.url),
    }
}

/// Stop every backend this process started that still runs, within
/// `budget`, as the app quits. One that listened is asked with its token
/// and, once it said yes, finishes its running requests and exits by
/// itself. One that does not say yes in time (suspended, hung) or never
/// listened is ended, without waiting for its process: a suspended process
/// can still be terminated, and nobody else uses a backend this process
/// started.
pub fn stop_started_within(budget: Duration) {
    stop_started_in(&STARTS, budget);
}

pub(crate) fn stop_started_in(starts: &Mutex<Starts>, budget: Duration) {
    let deadline = Instant::now() + budget;
    // The requests go out without the lock: another thread may be in a
    // start, which takes it.
    let running: Vec<(u32, Option<Backend>)> = lock(starts)
        .children
        .iter_mut()
        .filter_map(|started| {
            started.runs().then(|| {
                let backend = started
                    .published
                    .as_ref()
                    .map(|(url, token)| Backend::new(url.clone(), token.clone(), Origin::Local));
                (started.child.id(), backend)
            })
        })
        .collect();
    let mut to_end = Vec::new();
    for (pid, backend) in running {
        let left = deadline.saturating_duration_since(Instant::now());
        let asked = match &backend {
            Some(backend) if !left.is_zero() => match backend.shutdown_within(left) {
                Ok(()) => {
                    log::info!("asked the backend at {} to stop", backend.url);
                    true
                }
                Err(e) => {
                    log::warn!("the backend at {} did not agree to stop: {e}", backend.url);
                    false
                }
            },
            _ => false,
        };
        if !asked {
            to_end.push(pid);
        }
    }
    let mut starts = lock(starts);
    for started in &mut starts.children {
        if to_end.contains(&started.child.id()) && started.runs() {
            match started.child.kill() {
                Ok(()) => log::info!("ended the backend process {}", started.child.id()),
                Err(e) => log::warn!(
                    "could not end the backend process {}: {e}",
                    started.child.id()
                ),
            }
        }
    }
}

impl Backend {
    /// The backend that `backend.json` in `data_dir` names, not checked:
    /// it may be busy, or gone. See [`Backend::presence`].
    pub fn published_in(data_dir: &Path) -> Option<Self> {
        let file = backend_file(data_dir)?;
        let mut backend = Self::new(
            file["url"].as_str()?.to_string(),
            file["token"].as_str()?.to_string(),
            Origin::Local,
        );
        backend.process = Some(Process {
            data_dir: data_dir.to_path_buf(),
            pid: file["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok()),
        });
        Some(backend)
    }

    /// Whether the backend runs: it answers, it is busy, or it is gone. A
    /// backend that was named, by `CODELORE_URL` or in the app's settings,
    /// is gone when it does not answer: its process cannot be seen from
    /// here.
    pub fn presence(&self) -> Presence {
        match self.probe_in(&STARTS) {
            Probe::Answers(_) => Presence::Answers,
            Probe::Busy => Presence::Busy,
            Probe::Gone => Presence::Gone,
        }
    }

    pub(crate) fn probe_in(&self, starts: &Mutex<Starts>) -> Probe {
        match health(&self.url) {
            Health::Version(version) => Probe::Answers(version),
            Health::Refused | Health::Silent if self.is_remote() => Probe::Gone,
            // A refusal, or a connection to this machine that took longer
            // than its limit, is no proof: a backend whose process holds the
            // lock serves the app, and the MCP bridge stops a backend it
            // finds gone.
            Health::Refused => match self.alive_in(starts) {
                Some(true) => Probe::Busy,
                Some(false) | None => Probe::Gone,
            },
            // Windows takes about two seconds to refuse a connection, so a
            // backend that ended may look silent too: its process says.
            Health::Silent => match self.alive_in(starts) {
                Some(false) => Probe::Gone,
                Some(true) | None => Probe::Busy,
            },
        }
    }

    /// Whether the process of this backend on this machine runs: by the
    /// `Child` kept when this process started it, else by the lock of its
    /// data directory. `None` when it cannot be told.
    pub(crate) fn alive_in(&self, starts: &Mutex<Starts>) -> Option<bool> {
        let process = self.process.as_ref()?;
        if let Some(pid) = process.pid
            && let Some(alive) = lock(starts).child_alive(pid)
        {
            return Some(alive);
        }
        if !backend_lock::held(&process.data_dir)? {
            return Some(false);
        }
        // A backend holds the lock: this one, unless `backend.json` now
        // names another process.
        Some(match (process.pid, published_pid(&process.data_dir)) {
            (Some(ours), Some(named)) => ours == named,
            _ => true,
        })
    }

    /// Ask the backend to stop, waiting [`ASK_TIMEOUT`] at most.
    pub(crate) fn ask_to_stop(&self) -> Result<(), String> {
        self.ask_shutdown(Some(ASK_TIMEOUT))
    }

    /// Whether this backend is one this process started: by its process,
    /// else by its address and token.
    pub(crate) fn started_in(&self, starts: &Mutex<Starts>) -> bool {
        let pid = self.process.as_ref().and_then(|p| p.pid);
        lock(starts).children.iter().any(|started| {
            Some(started.child.id()) == pid
                || started
                    .published
                    .as_ref()
                    .is_some_and(|(url, token)| *url == self.url && *token == self.token)
        })
    }

    /// Find the backend on this machine, starting one only when none runs:
    /// one that answers is used (an older one is replaced), and so is one
    /// that is busy.
    pub(crate) fn connect_local(
        data_dir: &Path,
        starts: &Mutex<Starts>,
        spawn: impl FnMut() -> Result<Child, String>,
        timeout: Duration,
    ) -> Result<Self, String> {
        if let Some(backend) = Self::published_in(data_dir) {
            match backend.probe_in(starts) {
                Probe::Answers(version) => {
                    // A backend from before an update keeps serving the old
                    // code. Replace it, but never one that is newer: an older
                    // client must not stop the backend a newer one started.
                    if !is_older(&version, cw_core::VERSION) || !backend.stop() {
                        // Its log stays where it was started, which may not
                        // be the folder this program logs to.
                        log::info!("using the running backend {version} at {}", backend.url);
                        return Ok(backend);
                    }
                    log::info!("stopped the older backend {version} at {}", backend.url);
                }
                Probe::Busy => {
                    log::info!(
                        "the backend at {} is busy; using it rather than starting another",
                        backend.url
                    );
                    return Ok(backend);
                }
                Probe::Gone => {}
            }
        }
        Self::start_in(data_dir, starts, spawn, timeout)
    }

    /// Wait up to `timeout` for the `backend.json` in `data_dir` to name a
    /// backend that answers, starting one with `spawn` when none runs. While
    /// a backend runs, started here or holding the data directory's lock,
    /// that one is waited for instead. A backend started here that finds the
    /// lock held exits at once; the holder is then waited for.
    pub(crate) fn start_in(
        data_dir: &Path,
        starts: &Mutex<Starts>,
        mut spawn: impl FnMut() -> Result<Child, String>,
        timeout: Duration,
    ) -> Result<Self, String> {
        let live = || Self::running_in(data_dir).map(|(backend, _)| backend);
        let log = cw_core::logs::path("backend");
        let mut mine = None;
        let mut told = false;
        let mut waited = Instant::now();
        while waited.elapsed() < timeout {
            // The health checks run without the lock: each may take seconds,
            // and the app calls `hold_starts` on its UI thread.
            if let Some(backend) = live() {
                lock(starts).notice_published(data_dir);
                log::info!(
                    "the backend at {} answered after {} ms",
                    backend.url,
                    waited.elapsed().as_millis()
                );
                return Ok(backend);
            }
            let step = lock(starts).step(data_dir, mine)?;
            match step {
                Step::Wait => {
                    if !told {
                        log::info!("waiting for the backend that runs or is starting");
                        told = true;
                    }
                    std::thread::sleep(Duration::from_millis(150));
                }
                Step::Spawn => {
                    if mine.is_some() {
                        log::info!("the backend that held the lock ended; starting another");
                    }
                    mine = Some(spawn_claimed(starts, &mut spawn)?);
                    waited = Instant::now();
                }
                Step::Failed(status) => {
                    // Another client may have started one at the same moment.
                    if let Some(backend) = live() {
                        return Ok(backend);
                    }
                    return Err(format!(
                        "the backend stopped before it answered ({status}); see {}",
                        log.display()
                    ));
                }
            }
        }
        Err(format!(
            "the backend did not start within {} seconds; see {}",
            timeout.as_secs(),
            log.display()
        ))
    }

    /// Replace this backend on this machine after it hung, busy for the
    /// app's hang limit (`HANG_LIMIT` in `codelore-app`): stop it first
    /// ([`Backend::retire`]), then start another. One that does not stop is
    /// ended: by the `Child` when this process started it, else by its
    /// process id, but only when that is certain to be the backend
    /// ([`Backend::certain_pid`]), so that a backend left by a program that
    /// has ended can be replaced. Refused when it still runs and cannot be
    /// ended: a second backend beside it would be refused by its lock anyway.
    pub fn replace(&self) -> Result<Self, String> {
        if self.is_remote() {
            return Err("a backend that was named is not this app's to replace".into());
        }
        let data_dir = self
            .process
            .as_ref()
            .map_or_else(cw_core::paths::data_dir, |p| p.data_dir.clone());
        self.replace_in(
            &data_dir,
            &STARTS,
            || spawn_backend(&data_dir),
            &end_backend_process,
            STOP_TIMEOUT,
            STARTUP_TIMEOUT,
        )
    }

    pub(crate) fn replace_in(
        &self,
        data_dir: &Path,
        starts: &Mutex<Starts>,
        spawn: impl FnMut() -> Result<Child, String>,
        end_hung: &dyn Fn(u32) -> bool,
        stop_timeout: Duration,
        start_timeout: Duration,
    ) -> Result<Self, String> {
        log::warn!("replacing the backend at {}, which hung", self.url);
        if !self.retire_in(starts, stop_timeout, Some(end_hung)) {
            return Err(
                "CodeLore's backend does not answer and could not be stopped: this app did not start it. End codelore.exe in Task Manager, or wait for it."
                    .into(),
            );
        }
        Self::start_in(data_dir, starts, spawn, start_timeout)
    }

    /// Stop this backend, which was replaced: ask it to stop with its token,
    /// wait [`STOP_TIMEOUT`] for its process to end, then end the process if
    /// this one started it. Returns false when it still runs. A backend that
    /// was named is not this client's to stop. Blocks; run it off the UI
    /// thread.
    pub fn retire(&self) -> bool {
        self.retire_in(&STARTS, STOP_TIMEOUT, None)
    }

    /// [`Backend::retire`]. With `end_hung`, a backend this process did not
    /// start is ended with it, by process id, when that is certain
    /// ([`Backend::certain_pid`]): [`Backend::replace`] passes it, for a
    /// backend that hung.
    pub(crate) fn retire_in(
        &self,
        starts: &Mutex<Starts>,
        stop_timeout: Duration,
        end_hung: Option<&dyn Fn(u32) -> bool>,
    ) -> bool {
        if self.is_remote() {
            return true;
        }
        // A backend that has gone refuses at once; one that is busy may take
        // the request and get to it later.
        let _ = self.ask_to_stop();
        let asked = Instant::now();
        loop {
            match self.alive_in(starts) {
                // Ended, or there is no way to tell: the lock still keeps a
                // second backend out while it runs.
                Some(false) | None => return true,
                Some(true) if asked.elapsed() >= stop_timeout => break,
                Some(true) => std::thread::sleep(Duration::from_millis(150)),
            }
        }
        let pid = self.process.as_ref().and_then(|p| p.pid);
        if let Some(pid) = pid
            && lock(starts).end_child(pid)
        {
            log::warn!(
                "ended the backend process {pid}, which did not stop within {} s",
                stop_timeout.as_secs()
            );
            return true;
        }
        if let Some(end) = end_hung
            && let Some(pid) = self.certain_pid()
        {
            if end(pid) {
                log::warn!("ended the hung backend process {pid}, which another program started");
                return true;
            }
            log::warn!("could not end the hung backend process {pid}");
        }
        log::warn!(
            "the backend at {} still runs, and this program did not start it",
            self.url
        );
        false
    }

    /// The process of this backend, when it is certain to be the one that
    /// serves its data directory: the process `backend.json` named when this
    /// backend was found, `backend.json` names it still, and it holds the
    /// lock by its own word (`cw_core::backend_lock::holder`). A process id
    /// alone may by now be another program's. Never this process.
    pub(crate) fn certain_pid(&self) -> Option<u32> {
        let process = self.process.as_ref()?;
        let pid = process.pid?;
        let certain = pid != std::process::id()
            && published_pid(&process.data_dir) == Some(pid)
            && backend_lock::holder(&process.data_dir) == Some(pid);
        certain.then_some(pid)
    }
}

/// End the process `pid` of a backend that hung: `codelore.exe` alone.
fn end_backend_process(pid: u32) -> bool {
    #[cfg(windows)]
    {
        crate::win32::end_process_of(pid, &format!("codelore{}", std::env::consts::EXE_SUFFIX))
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

#[cfg(test)]
mod tests;
