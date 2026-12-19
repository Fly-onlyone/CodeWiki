//! Client for the CodeLore backend.
//!
//! Clients hold no index of their own. They find a running backend, starting
//! a local one when none is running, and send every request to it.

mod remote;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

pub use remote::Remote;

/// Explicit backend address, for a backend running in Docker or on another
/// machine. Requires `CODELORE_TOKEN`.
const URL_ENV: &str = "CODELORE_URL";
const TOKEN_ENV: &str = "CODELORE_TOKEN";
const BACKEND_FILE: &str = "backend.json";
/// How long a backend started here may take to answer. It answers in under a
/// second on a warm machine; a cold disk or a virus scan of a new program can
/// take much longer.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

/// How a client came to the backend it uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Named by `CODELORE_URL`.
    Env,
    /// The backend saved in the app's settings (`remote.json`).
    Saved,
    /// The backend on this machine, found running or started.
    Local,
}

#[derive(Debug, Clone)]
pub struct Backend {
    url: String,
    token: String,
    origin: Origin,
    agent: ureq::Agent,
    /// What this client says it is in [`cw_core::CLIENT_HEADER`], if anything.
    client: Option<&'static str>,
}

/// What the MCP bridge names itself with [`Backend::with_client`].
pub use cw_core::MCP_CLIENT;

/// How long `GET /v1/status` may take. It is asked every few seconds and
/// answers within about a second (its count of the proposals is bounded), so
/// a backend that takes longer is not answering.
const STATUS_TIMEOUT: Duration = Duration::from_secs(3);

/// How long asking the backend to stop may take to connect. The backend a
/// client stops is on this machine, which accepts at once while it runs. A
/// refused connection takes about two seconds on Windows, and the app asks
/// as it quits, where GPUI waits only 200 ms.
const SHUTDOWN_CONNECT_TIMEOUT: Duration = Duration::from_millis(100);

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        // Error responses carry a JSON message worth showing to the agent.
        .http_status_as_error(false)
        .build()
        .into()
}

fn process_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// The address `CODELORE_URL` names, when it is set. It wins over a saved
/// backend.
pub fn env_remote() -> Option<String> {
    cw_core::env::var_with("URL", process_env)
}

/// Whether clients use a backend in Docker or on another machine, named by
/// `CODELORE_URL` or saved in the app's settings, rather than one on this
/// machine. Such a backend is not this user's to stop.
pub fn uses_remote() -> bool {
    env_remote().is_some() || saved_remote().is_some_and(|remote| remote.in_use)
}

/// The backend saved in the app's settings, without its token.
pub fn saved_remote() -> Option<Remote> {
    remote::saved_in(&cw_core::paths::data_dir())
}

/// The address of the backend that is named, by `CODELORE_URL` or else by
/// the app's settings when they use it, read without a network call. `None`
/// when the backend on this machine is the one to use.
pub fn named_url() -> Option<String> {
    env_remote().or_else(|| saved_remote().filter(|r| r.in_use).map(|r| r.url))
}

/// Whether `url` names this machine by a loopback host: `localhost`, an
/// address in `127.0.0.0/8`, or `[::1]`. Nothing is looked up.
pub fn is_loopback_url(url: &str) -> bool {
    let rest = url.trim();
    let rest = rest.split_once("://").map_or(rest, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host.strip_prefix('[') {
        Some(inner) => inner.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    match host.parse::<std::net::IpAddr>() {
        Ok(ip) => ip.is_loopback(),
        Err(_) => host.eq_ignore_ascii_case("localhost"),
    }
}

/// Check that a CodeLore backend answers at `url` and accepts `token`, and
/// return its version. `token: None` checks with the saved token. Nothing is
/// saved.
pub fn check_remote(url: &str, token: Option<&str>) -> Result<String, String> {
    check_remote_in(&cw_core::paths::data_dir(), url, token)
}

fn check_remote_in(data_dir: &Path, url: &str, token: Option<&str>) -> Result<String, String> {
    let url = remote::normalized(url)?;
    let token = match token.map(str::trim).filter(|token| !token.is_empty()) {
        Some(token) => token.to_string(),
        None => remote::token_in(data_dir)?,
    };
    let version =
        health_version(&url).ok_or_else(|| format!("no CodeLore backend answers at {url}"))?;
    // Health needs no token; a request that does shows a wrong one now, not
    // after it is saved.
    Backend::new(url.clone(), token, Origin::Saved)
        .get("/v1/repos")
        .map_err(|e| format!("the backend at {url} did not accept the token: {e}"))?;
    Ok(version)
}

/// Save a backend's address and token and make every client on this machine
/// use it: the app and an agent's MCP bridge alike. `token: None` keeps the
/// token saved for the same address. Check it with [`check_remote`] first.
pub fn save_remote(url: &str, token: Option<&str>) -> Result<(), String> {
    remote::save_in(&cw_core::paths::data_dir(), url, token)
}

/// Go back to the backend on this machine. The saved address and token are
/// kept for the next time.
pub fn use_local() -> Result<(), String> {
    remote::set_in_use_in(&cw_core::paths::data_dir(), false)
}

/// Forget the saved backend and its token.
pub fn forget_remote() -> Result<(), String> {
    remote::forget_in(&cw_core::paths::data_dir())
}

/// Percent-encode a query-string value.
pub fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn read_backend_file(data_dir: &Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(data_dir.join(BACKEND_FILE)).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    Some((
        value["url"].as_str()?.to_string(),
        value["token"].as_str()?.to_string(),
    ))
}

/// The version a backend reports, when it answers `/v1/health`. A backend
/// that answers without a version reports an empty string.
fn health_version(url: &str) -> Option<String> {
    let mut response = agent(Duration::from_secs(2))
        .get(&format!("{url}/v1/health"))
        .call()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body: Value = response.body_mut().read_json().unwrap_or_default();
    Some(body["version"].as_str().unwrap_or_default().to_string())
}

/// Whether a backend reporting `theirs` is older than this program. One that
/// cannot be compared counts as not older, so it is kept.
fn is_older(theirs: &str, ours: &str) -> bool {
    match (semver::Version::parse(theirs), semver::Version::parse(ours)) {
        (Ok(theirs), Ok(ours)) => theirs < ours,
        _ => false,
    }
}

/// How long an old backend may take to stop after it is asked to: it first
/// finishes the requests it is running.
const STOP_TIMEOUT: Duration = Duration::from_secs(30);

/// A backend this process started.
#[derive(Debug)]
struct Started {
    child: Child,
    /// Whether `backend.json` has named its process: it listened once.
    published: bool,
}

impl Started {
    fn new(child: Child) -> Self {
        Self {
            child,
            published: false,
        }
    }
}

/// The backends this process starts.
#[derive(Debug, Default)]
struct Starts {
    /// The backend this process started last. Until `backend.json` names its
    /// process it may still be starting, however long that takes (a cold
    /// disk, a virus scan of a new program), and a second start would only
    /// race it: `codelore serve` takes no lock of its own, and the two would
    /// write `backend.json` in turn. The app may try twice at once, by itself
    /// and by the user's "Try again". One that listened once and does not
    /// answer now is ending or hung, and a new one may start beside it: a
    /// backend that ends deletes `backend.json` only while the file is its
    /// own.
    last: Option<Started>,
    /// A call is starting a backend outside the lock; the others wait for it.
    spawning: bool,
    /// No backend is started while this is set ([`hold_starts`]).
    held: bool,
}

static STARTS: Mutex<Starts> = Mutex::new(Starts {
    last: None,
    spawning: false,
    held: false,
});

/// The process that `backend.json` in `data_dir` names, if it names one.
fn published_pid(data_dir: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(data_dir.join(BACKEND_FILE)).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok())
}

fn starts() -> MutexGuard<'static, Starts> {
    lock(&STARTS)
}

fn lock(starts: &Mutex<Starts>) -> MutexGuard<'_, Starts> {
    starts.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keep this process from starting a backend, or let it again. The app holds
/// starts while an update replaces the programs: a backend started then
/// would run the program being replaced.
pub fn hold_starts(held: bool) {
    starts().held = held;
}

impl Starts {
    /// Note when `backend.json` in `data_dir` names the backend started last.
    fn notice_published(&mut self, data_dir: &Path) {
        if let Some(last) = &mut self.last
            && !last.published
            && published_pid(data_dir) == Some(last.child.id())
        {
            last.published = true;
        }
    }

    /// Whether a backend this process started may still be starting: one is
    /// being started, or the one started last runs and has never been named
    /// in `backend.json`.
    fn starting(&mut self, data_dir: &Path) -> bool {
        if self.spawning {
            return true;
        }
        self.notice_published(data_dir);
        self.last
            .as_mut()
            .is_some_and(|last| !last.published && matches!(last.child.try_wait(), Ok(None)))
    }

    /// The process of the backend started last and how it ended, once it
    /// has. `None` while a start is under way.
    fn ended(&mut self) -> Option<(u32, std::process::ExitStatus)> {
        if self.spawning {
            return None;
        }
        let last = self.last.as_mut()?;
        let status = last.child.try_wait().ok().flatten()?;
        Some((last.child.id(), status))
    }

    /// Take a start on: delete `backend.json` in `data_dir` and mark the
    /// start under way, for [`spawn_claimed`] to make. Refused while starts
    /// are held.
    fn claim(&mut self, data_dir: &Path) -> Result<(), String> {
        if self.held {
            return Err("no backend is started while CodeLore is being updated".into());
        }
        // The file names no backend that answers, or one that is ending: it
        // would only mislead the wait for the new one. A backend that ends
        // later leaves the new one's file alone.
        let _ = std::fs::remove_file(data_dir.join(BACKEND_FILE));
        self.spawning = true;
        Ok(())
    }
}

/// Make the start that [`Starts::claim`] took on, and keep its child.
fn spawn_claimed(
    starts: &Mutex<Starts>,
    spawn: &mut impl FnMut() -> Result<Child, String>,
) -> Result<(), String> {
    // Outside the lock: starting a program can take a while (a virus scan of
    // it), and the app calls `hold_starts` on its UI thread. `spawning` keeps
    // the other calls waiting meanwhile.
    let child = spawn();
    let mut starts = lock(starts);
    starts.spawning = false;
    starts.last = Some(Started::new(child?));
    Ok(())
}

/// `CreateProcess` flags: no console window, and the normal priority.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;

/// Start `codelore serve` in the background.
fn spawn_backend(data_dir: &Path) -> Result<Child, String> {
    let binary = codelore_binary();
    log::info!("starting a backend: {}", binary.display());
    let mut serve = Command::new(&binary);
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
    serve.spawn().map_err(|e| start_failure(&binary, &e))
}

/// What the user is told when the backend program could not be started. The
/// operating system's own words (`program not found`, a code) stay in the log:
/// a banner that quotes them says nothing a person can act on.
fn start_failure(binary: &Path, error: &std::io::Error) -> String {
    log::warn!(
        "could not start the backend ({}): {error}",
        binary.display()
    );
    let name = binary.file_name().map_or_else(
        || binary.display().to_string(),
        |n| n.to_string_lossy().into(),
    );
    if error.kind() == std::io::ErrorKind::NotFound {
        format!("CodeLore's backend program ({name}) is missing. Reinstall CodeLore.")
    } else {
        format!("CodeLore's backend program ({name}) could not be started: {error}")
    }
}

/// What the user is told when a request to the backend failed in transport.
/// A backend that ended or hangs is the common cause, and the operating
/// system's words ("actively refused it", a code) say nothing a person can act
/// on, so those cases get one plain sentence; the rest keep the error text.
fn request_failure(error: &ureq::Error) -> String {
    use std::io::ErrorKind;
    let not_answering = match error {
        ureq::Error::Io(io) => matches!(
            io.kind(),
            ErrorKind::ConnectionRefused
                | ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::TimedOut
                | ErrorKind::BrokenPipe
        ),
        ureq::Error::Timeout(_) | ureq::Error::ConnectionFailed => true,
        _ => false,
    };
    if not_answering {
        // No log line here: the status poll asks every few seconds, and the
        // app logs once when the backend stops answering.
        "CodeLore's backend is not answering. The app is reconnecting; try again in a moment."
            .to_string()
    } else {
        format!("backend request failed: {error}")
    }
}

/// The `codelore` binary: beside this executable when installed together,
/// otherwise whatever `PATH` provides.
fn codelore_binary() -> PathBuf {
    let name = if cfg!(windows) {
        "codelore.exe"
    } else {
        "codelore"
    };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .filter(|candidate| candidate.exists())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// The part of a request's `path` a log may hold: the route, without the
/// query string, which carries what the user searched for.
fn route(path: &str) -> &str {
    path.split_once('?').map_or(path, |(route, _)| route)
}

/// Note a request in the log at Debug: its method, its route and how it
/// ended. Never the query string, the token or a body. The HTTP client's own
/// lines hold all three, and the logger keeps none of them
/// (`cw_core::logs`).
fn noted<T>(
    method: &str,
    path: &str,
    response: Result<ureq::http::Response<T>, ureq::Error>,
) -> Result<ureq::http::Response<T>, ureq::Error> {
    match &response {
        Ok(answer) => log::debug!("{method} {} {}", route(path), answer.status().as_u16()),
        Err(_) => log::debug!("{method} {} failed", route(path)),
    }
    response
}

impl Backend {
    /// The backend that was named: by `CODELORE_URL`, or else by the app's
    /// settings. `None` when neither names one, and the backend on this
    /// machine is the one to use.
    ///
    /// A named backend that cannot be used is an error, never a reason to
    /// fall back to this machine: the user chose where their wikis are, and a
    /// local backend started in its place would show other ones, or none.
    fn named(
        data_dir: &Path,
        env: impl Fn(&str) -> Option<String>,
    ) -> Option<Result<Self, String>> {
        if let Some(url) = cw_core::env::var_with("URL", &env) {
            return Some(
                cw_core::env::var_with("TOKEN", &env)
                    .ok_or_else(|| format!("{URL_ENV} is set but {TOKEN_ENV} is not"))
                    .map(|token| {
                        Self::new(url.trim_end_matches('/').to_string(), token, Origin::Env)
                    }),
            );
        }
        let saved = remote::saved_in(data_dir).filter(|remote| remote.in_use)?;
        let url = saved.url;
        Some(
            remote::token_in(data_dir)
                .map_err(|e| format!("the backend at {url} cannot be used: {e}"))
                .and_then(|token| {
                    if health_version(&url).is_none() {
                        return Err(format!(
                            "the backend at {url}, chosen in Settings, does not answer"
                        ));
                    }
                    Ok(Self::new(url.clone(), token, Origin::Saved))
                }),
        )
    }

    /// Find a backend that runs, and never start one: the one named by
    /// `CODELORE_URL` or in the app's settings, or else the one on this
    /// machine that `backend.json` names, when it answers `/v1/health`.
    /// `Ok(None)` when nothing is named and no backend runs here.
    pub fn find() -> Result<Option<Self>, String> {
        Self::find_in(&cw_core::paths::data_dir(), process_env)
    }

    fn find_in(
        data_dir: &Path,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>, String> {
        if let Some(named) = Self::named(data_dir, env) {
            return named.map(Some);
        }
        Ok(Self::running_in(data_dir).map(|(backend, _)| backend))
    }

    /// The backend that `backend.json` in `data_dir` names, with the version
    /// it reports, when it answers.
    fn running_in(data_dir: &Path) -> Option<(Self, String)> {
        let (url, token) = read_backend_file(data_dir)?;
        let version = health_version(&url)?;
        Some((Self::new(url, token, Origin::Local), version))
    }

    /// Find a backend, starting a local one if needed.
    pub fn connect() -> Result<Self, String> {
        let data_dir = cw_core::paths::data_dir();
        if let Some(named) = Self::named(&data_dir, process_env) {
            match &named {
                Ok(backend) => log::info!(
                    "using the backend at {}, named by {}",
                    backend.url,
                    if backend.origin == Origin::Env {
                        URL_ENV
                    } else {
                        "the app's settings"
                    }
                ),
                Err(error) => log::warn!("{error}"),
            }
            return named;
        }
        if let Some((backend, version)) = Self::running_in(&data_dir) {
            // A backend from before an update keeps serving the old code.
            // Replace it, but never one that is newer: an older client must
            // not stop the backend a newer one started.
            if !is_older(&version, cw_core::VERSION) || !backend.stop() {
                // Its log stays where it was started, which may not be the
                // folder this program logs to.
                log::info!("using the running backend {version} at {}", backend.url);
                return Ok(backend);
            }
            log::info!("stopped the older backend {version} at {}", backend.url);
        }
        Self::start(&data_dir)
    }

    /// Start the backend on this machine and wait until it answers.
    fn start(data_dir: &Path) -> Result<Self, String> {
        Self::start_in(
            data_dir,
            &STARTS,
            || spawn_backend(data_dir),
            STARTUP_TIMEOUT,
        )
    }

    /// Start a backend with `spawn` and wait up to `timeout` for the
    /// `backend.json` in `data_dir` to name one that answers. While the one
    /// started last may still be starting, that one is waited for instead.
    fn start_in(
        data_dir: &Path,
        starts: &Mutex<Starts>,
        mut spawn: impl FnMut() -> Result<Child, String>,
        timeout: Duration,
    ) -> Result<Self, String> {
        let live = || Self::running_in(data_dir).map(|(backend, _)| backend);
        let claimed = {
            let mut starts = lock(starts);
            if starts.starting(data_dir) {
                false
            } else {
                starts.claim(data_dir)?;
                true
            }
        };
        if claimed {
            spawn_claimed(starts, &mut spawn)?;
        } else {
            log::info!("waiting for the backend this program started");
        }
        let mut spawned = claimed;
        let log = cw_core::logs::path("backend");
        let mut waited = Instant::now();
        while waited.elapsed() < timeout {
            // The health checks below run without the lock: each may take
            // seconds, and the app calls `hold_starts` on its UI thread.
            if let Some(backend) = live() {
                lock(starts).notice_published(data_dir);
                log::info!(
                    "the backend at {} answered after {} ms",
                    backend.url,
                    waited.elapsed().as_millis()
                );
                return Ok(backend);
            }
            // A backend that has ended will never answer; say so now rather
            // than at the end of the wait.
            let ended = lock(starts).ended();
            let Some((pid, status)) = ended else {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            };
            // Another client may have started one at the same moment.
            if let Some(backend) = live() {
                return Ok(backend);
            }
            if spawned {
                return Err(format!(
                    "the backend stopped before it answered ({status}); see {}",
                    log.display()
                ));
            }
            // The one waited for was ending, not starting: a backend asked to
            // stop finishes its requests first. Start one now, once, unless
            // another call has since: it is still the same one, ended.
            let claimed = {
                let mut starts = lock(starts);
                if starts.ended().is_some_and(|(now, _)| now == pid) {
                    starts.claim(data_dir)?;
                    true
                } else {
                    false
                }
            };
            if claimed {
                log::info!("the backend this program started ended ({status}); starting another");
                spawn_claimed(starts, &mut spawn)?;
                spawned = true;
                waited = Instant::now();
            }
        }
        Err(format!(
            "the backend did not start within {} seconds; see {}",
            timeout.as_secs(),
            log.display()
        ))
    }

    /// Base URL of the backend this client talks to.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// How this client came to its backend.
    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// Whether the backend was named, by `CODELORE_URL` or in the app's
    /// settings, rather than found or started on this machine. A named
    /// backend is not this client's to stop.
    pub fn is_remote(&self) -> bool {
        self.origin != Origin::Local
    }

    /// Ask the backend to stop once its running requests are done.
    pub fn shutdown(&self) -> Result<(), String> {
        Self::finish(
            self.authorized(self.agent.post(&format!("{}/v1/shutdown", self.url)))
                .config()
                .timeout_connect(Some(SHUTDOWN_CONNECT_TIMEOUT))
                .build()
                .send_empty(),
        )
        .map(|_| ())
    }

    /// Whether the backend still answers `/v1/health`.
    pub fn answers(&self) -> bool {
        health_version(&self.url).is_some()
    }

    /// Stop the backend and wait until it no longer answers. Returns false
    /// when it could not be asked or is still running after [`STOP_TIMEOUT`].
    pub fn stop(&self) -> bool {
        if self.shutdown().is_err() {
            return false;
        }
        let asked = Instant::now();
        while asked.elapsed() < STOP_TIMEOUT {
            if !self.answers() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        false
    }

    fn new(url: String, token: String, origin: Origin) -> Self {
        Self {
            url,
            token,
            origin,
            // Generation on a large repository can take minutes.
            agent: agent(Duration::from_secs(600)),
            client: None,
        }
    }

    /// The same backend, with every request saying what this client is. The
    /// MCP bridge passes [`MCP_CLIENT`], so the backend can tell the app when
    /// an agent last called. The app itself sends nothing.
    pub fn with_client(mut self, client: &'static str) -> Self {
        self.client = Some(client);
        self
    }

    /// `request` with the token, and with what this client is when it says.
    fn authorized<B>(&self, request: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        let request = request.header("Authorization", &format!("Bearer {}", self.token));
        match self.client {
            Some(client) => request.header(cw_core::CLIENT_HEADER, client),
            None => request,
        }
    }

    /// What the backend is doing (`GET /v1/status`): the wiki updates that
    /// are running and when a bridge last called. `None` from a backend too
    /// old to have the route.
    pub fn status(&self) -> Result<Option<Value>, String> {
        let mut response = self
            .authorized(agent(STATUS_TIMEOUT).get(&format!("{}/v1/status", self.url)))
            .call()
            .map_err(|e| request_failure(&e))?;
        let status = response.status();
        if status == ureq::http::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(format!("backend returned {status}"));
        }
        response
            .body_mut()
            .read_json()
            .map(Some)
            .map_err(|e| format!("reading the backend response failed: {e}"))
    }

    fn finish(
        response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<Value, String> {
        let (status, value) = Self::read(response)?;
        Self::judge(status, value)
    }

    /// The status and the body of an answer; a body that is not JSON is its
    /// text.
    fn read(
        response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<(ureq::http::StatusCode, Value), String> {
        let mut response = response.map_err(|e| request_failure(&e))?;
        let status = response.status();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("reading the backend response failed: {e}"))?;
        Ok((
            status,
            serde_json::from_str(&text).unwrap_or(Value::String(text)),
        ))
    }

    /// The body of an answer that succeeded, else the backend's error.
    fn judge(status: ureq::http::StatusCode, value: Value) -> Result<Value, String> {
        if status.is_success() {
            Ok(value)
        } else {
            Err(value["error"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("backend returned {status}")))
        }
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        Self::finish(noted(
            "GET",
            path,
            self.authorized(self.agent.get(&format!("{}{path}", self.url)))
                .call(),
        ))
    }

    /// [`Self::get`] for a route whose 404 says that what it looks for is
    /// not there, such as coverage with no report: `None` then, not an
    /// error. Any other failure is the backend's error, as with `get`.
    pub fn get_optional(&self, path: &str) -> Result<Option<Value>, String> {
        let (status, value) = Self::read(noted(
            "GET",
            path,
            self.authorized(self.agent.get(&format!("{}{path}", self.url)))
                .call(),
        ))?;
        if status == ureq::http::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Self::judge(status, value).map(Some)
    }

    pub fn put(&self, path: &str, body: &Value) -> Result<Value, String> {
        Self::finish(noted(
            "PUT",
            path,
            self.authorized(self.agent.put(&format!("{}{path}", self.url)))
                .send_json(body),
        ))
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        Self::finish(noted(
            "POST",
            path,
            self.authorized(self.agent.post(&format!("{}{path}", self.url)))
                .send_json(body),
        ))
    }

    pub fn delete(&self, path: &str) -> Result<Value, String> {
        Self::finish(noted(
            "DELETE",
            path,
            self.authorized(self.agent.delete(&format!("{}{path}", self.url)))
                .call(),
        ))
    }

    /// Id of the repository at `path`, registering it on first use.
    pub fn repo_id(&self, path: &str) -> Result<String, String> {
        let added = self.post("/v1/repos", &serde_json::json!({ "path": path }));
        match added {
            Ok(repo) => repo["id"]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| "backend returned a repository without an id".to_string()),
            // A remote backend does not see this machine's paths; match the
            // repositories it knows by id or folder name instead.
            Err(add_error) => {
                let wanted = path.replace('\\', "/");
                let name = wanted
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap_or("");
                let repos = self.get("/v1/repos")?;
                repos
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|r| {
                        r["id"] == path
                            || r["name"]
                                .as_str()
                                .is_some_and(|n| n.eq_ignore_ascii_case(name))
                    })
                    .and_then(|r| r["id"].as_str().map(str::to_string))
                    .ok_or(add_error)
            }
        }
    }

    /// Approve (`approve` true) or reject several proposals of `repo` in one
    /// call. One result per id, in the order given: a proposal that cannot be
    /// decided does not stop the others. An older backend has no such route;
    /// the error says so, and the proposals can still be decided one by one.
    pub fn decide_proposals(
        &self,
        repo: &str,
        approve: bool,
        ids: &[String],
    ) -> Result<Vec<DecideResult>, String> {
        let body = serde_json::json!({
            "decision": if approve { "approve" } else { "reject" },
            "ids": ids,
        });
        let url = format!("{}/v1/repos/{repo}/proposals/decide", self.url);
        let (status, answer) = Self::read(self.authorized(self.agent.post(&url)).send_json(&body))?;
        // An older backend's router answers 404, or 405 when the route of one
        // proposal takes the path, and gives no error of its own.
        let unknown = matches!(
            status,
            ureq::http::StatusCode::NOT_FOUND | ureq::http::StatusCode::METHOD_NOT_ALLOWED
        );
        if unknown && answer["error"].is_null() {
            return Err(
                "this backend cannot decide several proposals at once; update it".to_string(),
            );
        }
        parse_decide_results(&Self::judge(status, answer)?)
    }

    /// The proposals of `repo` that wait, as the backend lists them.
    pub fn proposals(&self, repo: &str) -> Result<Value, String> {
        self.get(&format!("/v1/repos/{repo}/proposals"))
    }

    /// One proposal of `repo` with its patch, the text it proposes and the
    /// pictures it would add.
    pub fn proposal(&self, repo: &str, id: &str) -> Result<Value, String> {
        self.get(&format!("/v1/repos/{repo}/proposals/{id}"))
    }

    /// A reviewing agent's decision about the pending proposal `id` of
    /// `repo`: `decision` is `approve` or `hold`, `by` says who decides and
    /// `reason` why a person has to decide (required for `hold`). A hold
    /// leaves the proposal pending. The backend refuses to approve a proposal
    /// that deletes notes, whatever the client. An older backend has no such
    /// route; the error says so.
    pub fn review_proposal(
        &self,
        repo: &str,
        id: &str,
        decision: &str,
        by: &str,
        reason: Option<&str>,
    ) -> Result<Value, String> {
        let url = format!("{}/v1/repos/{repo}/proposals/{id}/review", self.url);
        let body = serde_json::json!({ "decision": decision, "by": by, "reason": reason });
        let (status, answer) = Self::read(self.authorized(self.agent.post(&url)).send_json(&body))?;
        // An older backend's router answers 404, or 405 when the route of one
        // proposal takes the path, and gives no error of its own.
        let unknown = matches!(
            status,
            ureq::http::StatusCode::NOT_FOUND | ureq::http::StatusCode::METHOD_NOT_ALLOWED
        );
        if unknown && answer["error"].is_null() {
            return Err("this backend cannot take a reviewer's decision; update it".to_string());
        }
        Self::judge(status, answer)
    }
}

/// What the backend did with one proposal of a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecideResult {
    pub id: String,
    pub ok: bool,
    /// Vault-relative path of the note, when the decision went through.
    pub note_path: Option<String>,
    /// Why the decision did not go through.
    pub error: Option<String>,
}

fn parse_decide_results(answer: &Value) -> Result<Vec<DecideResult>, String> {
    let results = answer["results"]
        .as_array()
        .ok_or("the backend answered without results")?;
    let text = |item: &Value, key: &str| item[key].as_str().map(str::to_string);
    Ok(results
        .iter()
        .map(|item| DecideResult {
            id: text(item, "id").unwrap_or_default(),
            ok: item["ok"].as_bool().unwrap_or(false),
            note_path: text(item, "note_path"),
            error: text(item, "error"),
        })
        .collect())
}

#[cfg(test)]
mod tests;
