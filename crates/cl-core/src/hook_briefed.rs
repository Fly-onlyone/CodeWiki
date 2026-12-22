//! The projects an agent hook has already judged for a session.
//!
//! `codelore hook tool-use` runs before every file and shell call. When a call
//! touches another project that has a wiki, the hook tells the agent about it
//! once. Without a memory it would say the same thing at every call, so each
//! session has one small file in `hook-briefed` under the data directory. It
//! holds, for the main agent and for each subagent, the project roots that were
//! judged: a subagent has a context of its own, so it is briefed on its own.
//!
//! A root is kept whether the hook spoke or not (a linked worktree is judged
//! silent, and judging it again would cost a git call at every tool call).
//! Only the newest [`MAX_SESSIONS`] sessions are kept. It is never in the
//! repository.
//!
//! The same list keeps what the hook said about the session's own project,
//! each value with a prefix, so that a project root, a file and the reminder
//! of the search tools do not mix: [`CARD`] for a file given a full card of
//! what the wiki says about it, [`LINE`] for a file given one line, and
//! [`SEARCH`] for the reminder, and [`NONE`] for a file the wiki has no note
//! for, so that its next edits end here and never read the wiki again. A
//! project root is a folder key and never starts with a prefix. The count of
//! an agent's full cards is the number of its [`CARD`] values. The format is
//! the one older versions wrote and still read: they see the prefixed values
//! as roots that match no folder.
//!
//! A hook reads the file once ([`kept`]) and changes it once ([`update`]).
//! Hooks of parallel tool calls run at the same moment, so a change holds a
//! lock: a file `<session>.lock` beside the session's file, made with
//! `create_new`, around the read, the choice and the write. A hook that cannot
//! take the lock within [`LOCK_TRIES`] tries keeps nothing, and its caller
//! says nothing (the card then comes at the next edit). A lock older than
//! [`LOCK_STALE`] was left by a hook that was killed, and is taken over. Two
//! hooks that both find it stale at the same instant may both take it; the
//! worst that does is one lost value, which repeats one message.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::hash::sha256_hex;

/// Name of the folder inside the data directory.
pub const DIR: &str = "hook-briefed";

/// How many sessions are kept; older files are deleted when a new one starts.
pub const MAX_SESSIONS: usize = 50;

/// The key of the main agent, which has no `agent_id`.
pub const MAIN: &str = "main";

/// The agent name to keep roots under: its `agent_id`, or [`MAIN`].
pub fn agent_key(agent_id: Option<&str>) -> &str {
    agent_id.filter(|id| !id.is_empty()).unwrap_or(MAIN)
}

/// A folder as text that two spellings of one folder share: separators as `/`,
/// no `\\?\` prefix, no trailing separator, and lower case on Windows, where
/// case does not tell two folders apart. The path should be canonical.
pub fn folder_key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text);
    let text = if text.len() > 1 {
        text.trim_end_matches('/')
    } else {
        text
    };
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

/// Whether `path` is `folder` or lies below it, by whole names.
pub fn within(path: &Path, folder: &Path) -> bool {
    let (path, folder) = (folder_key(path), folder_key(folder));
    path == folder
        || path
            .strip_prefix(&folder)
            .is_some_and(|rest| rest.starts_with('/') || folder.ends_with('/'))
}

/// Path of the file for `session`. A session id that is not a plain name is
/// hashed, so it can never name another folder.
pub fn file(data_dir: &Path, session: &str) -> PathBuf {
    let plain = !session.is_empty()
        && session.len() <= 80
        && session
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let name = if plain {
        session.to_string()
    } else {
        sha256_hex(session)
    };
    data_dir.join(DIR).join(format!("{name}.json"))
}

/// What a session's file holds: the values judged, for each agent. A value is
/// a folder key or one of the prefixed values below.
type Roots = BTreeMap<String, Vec<String>>;

/// Prefix of a file that was given a full card.
pub const CARD: &str = "card:";

/// Prefix of a file that was given one line.
pub const LINE: &str = "line:";

/// The value kept once the agent was reminded of the search tools.
pub const SEARCH: &str = "search";

fn read(data_dir: &Path, session: &str) -> Roots {
    std::fs::read_to_string(file(data_dir, session))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Prefix of a file of the session's project that no note describes: the
/// hook said nothing about it, and says nothing at its next edits either.
/// Never counted as a card.
pub const NONE: &str = "none:";

/// How many times a hook tries to take a session's lock, [`LOCK_WAIT`] apart:
/// 80 ms of pauses, or about 125 ms where the system timer ticks every
/// 15.6 ms, and far below [`LOCK_STALE`].
pub const LOCK_TRIES: u32 = 8;

/// The pause between two tries to take the lock.
pub const LOCK_WAIT: std::time::Duration = std::time::Duration::from_millis(10);

/// How old a lock must be to be taken for one left by a hook that was killed.
/// A hook holds it for a few milliseconds, and the host kills one after 5 s.
pub const LOCK_STALE: std::time::Duration = std::time::Duration::from_secs(5);

/// The value kept for `file` with `prefix` ([`CARD`], [`LINE`], [`NONE`]).
pub fn value(prefix: &str, file: &Path) -> String {
    format!("{prefix}{}", folder_key(file))
}

/// What one agent of a session was given, read once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept(Vec<String>);

impl Kept {
    /// Whether `value` is kept.
    pub fn has(&self, value: &str) -> bool {
        self.0.iter().any(|v| v == value)
    }

    /// Whether the project at `root` was judged.
    pub fn root_seen(&self, root: &Path) -> bool {
        self.has(&folder_key(root))
    }

    /// Whether `file` was dealt with: given a full card or one line, or found
    /// with no note.
    pub fn file_seen(&self, file: &Path) -> bool {
        [CARD, LINE, NONE]
            .iter()
            .any(|prefix| self.has(&value(prefix, file)))
    }

    /// How many full cards the agent was given.
    pub fn cards(&self) -> usize {
        self.0.iter().filter(|v| v.starts_with(CARD)).count()
    }

    /// Whether the agent was reminded of the search tools.
    pub fn search_seen(&self) -> bool {
        self.has(SEARCH)
    }
}

/// What `agent` of `session` was given, with one read and no lock. A missing
/// or unreadable file says nothing was.
pub fn kept(data_dir: &Path, session: &str, agent: &str) -> Kept {
    Kept(read(data_dir, session).remove(agent).unwrap_or_default())
}

/// Whether `agent` of `session` was judged for `root` before. A missing or
/// unreadable file says no.
pub fn seen(data_dir: &Path, session: &str, agent: &str, root: &Path) -> bool {
    kept(data_dir, session, agent).root_seen(root)
}

/// Keep `root` as judged for `agent` of `session`, through [`update`]. `true`
/// when this call kept it, `false` when it was kept already (by a hook of a
/// parallel call).
pub fn mark(data_dir: &Path, session: &str, agent: &str, root: &Path) -> Result<bool> {
    let key = folder_key(root);
    update(data_dir, session, agent, |now| {
        if now.has(&key) {
            (Vec::new(), false)
        } else {
            (vec![key.clone()], true)
        }
    })
}

/// Change what `agent` of `session` was given, under the session's lock: read
/// the file, let `decide` choose from what the agent has now the values to add
/// and the answer, and write them in one write when any is new. Nothing is
/// written when nothing is new. Creates the folder when it is missing, writes
/// through a draft so a reader never sees half a file, and deletes the oldest
/// sessions when a new one takes the number past [`MAX_SESSIONS`]. An error,
/// a lock that cannot be taken included, keeps nothing.
pub fn update<T>(
    data_dir: &Path,
    session: &str,
    agent: &str,
    decide: impl FnOnce(&Kept) -> (Vec<String>, T),
) -> Result<T> {
    let path = file(data_dir, session);
    let dir = data_dir.join(DIR);
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let _lock = Lock::take(&path.with_extension("lock"))?;
    let fresh = !path.exists();
    let mut roots = read(data_dir, session);
    let now = Kept(roots.get(agent).cloned().unwrap_or_default());
    let (values, answer) = decide(&now);
    let kept = roots.entry(agent.to_string()).or_default();
    let before = kept.len();
    for value in values {
        if !kept.contains(&value) {
            kept.push(value);
        }
    }
    if kept.len() == before {
        return Ok(answer);
    }
    let text = serde_json::to_string(&roots).map_err(|e| Error::external("encoding", e))?;
    let draft = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&draft, text + "\n").map_err(|e| Error::io(&draft, e))?;
    std::fs::rename(&draft, &path).map_err(|e| {
        let _ = std::fs::remove_file(&draft);
        Error::io(&path, e)
    })?;
    if fresh {
        prune(&dir, &path);
    }
    Ok(answer)
}

/// A session's lock, held until it is dropped.
struct Lock(PathBuf);

impl Lock {
    /// Take the lock at `path` by making the file, which only one process
    /// can, in at most [`LOCK_TRIES`] tries. A lock older than [`LOCK_STALE`]
    /// is taken over.
    fn take(path: &Path) -> Result<Self> {
        for _ in 0..LOCK_TRIES {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
            {
                Ok(_) => return Ok(Self(path.to_path_buf())),
                // Windows says "access denied" for a file that is being
                // deleted: the lock of a hook that is letting it go.
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::PermissionDenied
                    ) => {}
                Err(e) => return Err(Error::io(path, e)),
            }
            if older_than(path, LOCK_STALE) {
                let _ = std::fs::remove_file(path);
                continue;
            }
            std::thread::sleep(LOCK_WAIT);
        }
        Err(Error::invalid(format!(
            "{} is held by another hook",
            path.display()
        )))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Whether the file at `path` was last changed `age` ago or longer.
fn older_than(path: &Path, age: std::time::Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.elapsed().ok())
        .is_some_and(|elapsed| elapsed >= age)
}

/// How old a draft must be before it is taken for left over: a hook killed
/// between its write and its rename leaves one, and no one reads it.
const DRAFT_AGE: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Delete the drafts and locks left over for a day, then the oldest session
/// files beyond [`MAX_SESSIONS`], never `keep`.
fn prune(dir: &Path, keep: &Path) {
    prune_drafts(dir, DRAFT_AGE);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<_> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    if files.len() <= MAX_SESSIONS {
        return;
    }
    files.sort();
    let surplus = files.len() - MAX_SESSIONS;
    for (_, path) in files.into_iter().filter(|(_, p)| p != keep).take(surplus) {
        let _ = std::fs::remove_file(path);
    }
}

/// Delete the `*.tmp` drafts and `*.lock` locks in `dir` that are older than
/// `age`.
fn prune_drafts(dir: &Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        let left = path
            .extension()
            .is_some_and(|ext| ext == "tmp" || ext == "lock");
        if left && older_than(&path, age) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_spellings_of_a_folder_are_one() {
        assert_eq!(
            folder_key(Path::new(r"\\?\D:\Work\App\")),
            folder_key(Path::new("D:/work/app"))
        );
        assert!(within(
            Path::new("D:/work/app/src"),
            Path::new("D:/work/app")
        ));
        assert!(within(Path::new("D:/work/app"), Path::new("D:/work/app/")));
        // Whole names: a sibling that shares a prefix is outside.
        assert!(!within(Path::new("D:/work/app2"), Path::new("D:/work/app")));
        assert!(!within(Path::new("D:/work"), Path::new("D:/work/app")));
        assert!(within(Path::new("D:/work"), Path::new("D:/")));
    }

    #[cfg(windows)]
    #[test]
    fn case_does_not_tell_folders_apart_on_windows() {
        assert!(within(
            Path::new(r"D:\WORK\App\src"),
            Path::new(r"d:\work\app")
        ));
    }

    #[test]
    fn a_session_name_cannot_leave_the_folder() {
        let data = Path::new("data");
        for session in ["../../x", "a/b", "", "a b", &"x".repeat(200)] {
            let path = file(data, session);
            assert_eq!(path.parent(), Some(data.join(DIR).as_path()), "{session}");
        }
        assert_eq!(
            file(data, "abc-123_X"),
            data.join(DIR).join("abc-123_X.json")
        );
    }

    #[test]
    fn each_agent_of_a_session_is_judged_on_its_own() {
        let data = tempfile::tempdir().unwrap();
        let (data, root) = (data.path(), Path::new("D:/other/Project"));
        assert!(!seen(data, "s1", MAIN, root));
        mark(data, "s1", MAIN, root).unwrap();
        assert!(seen(data, "s1", MAIN, root));
        assert!(seen(data, "s1", MAIN, Path::new(r"d:\OTHER\project\")));
        // Another agent, another session and another root are not.
        assert!(!seen(data, "s1", "agent-7", root));
        assert!(!seen(data, "s2", MAIN, root));
        assert!(!seen(data, "s1", MAIN, Path::new("D:/other/second")));
        mark(data, "s1", "agent-7", root).unwrap();
        mark(data, "s1", MAIN, Path::new("D:/other/second")).unwrap();
        assert!(seen(data, "s1", "agent-7", root));
        assert!(seen(data, "s1", MAIN, Path::new("D:/other/second")));
        assert_eq!(agent_key(None), MAIN);
        assert_eq!(agent_key(Some("")), MAIN);
        assert_eq!(agent_key(Some("a1")), "a1");
    }

    #[test]
    fn only_the_newest_sessions_are_kept() {
        let data = tempfile::tempdir().unwrap();
        let (data, root) = (data.path(), Path::new("D:/other/project"));
        for n in 0..MAX_SESSIONS + 5 {
            mark(data, &format!("s{n}"), MAIN, root).unwrap();
            // File times must differ for "oldest" to mean something.
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let kept = std::fs::read_dir(data.join(DIR)).unwrap().count();
        assert_eq!(kept, MAX_SESSIONS);
        assert!(!seen(data, "s0", MAIN, root), "the oldest went first");
        assert!(seen(data, "s54", MAIN, root), "the newest stays");
    }

    #[test]
    fn a_draft_left_over_for_a_day_is_deleted() {
        let data = tempfile::tempdir().unwrap();
        let dir = data.path().join(DIR);
        std::fs::create_dir_all(&dir).unwrap();
        let (old, young) = (dir.join("a.1.tmp"), dir.join("b.2.tmp"));
        std::fs::write(&old, "x").unwrap();
        std::fs::write(&young, "x").unwrap();
        let day_ago = std::time::SystemTime::now() - DRAFT_AGE - std::time::Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(day_ago)
            .unwrap();
        // The pass that a new session's file starts.
        mark(data.path(), "s1", MAIN, Path::new("D:/x")).unwrap();
        assert!(!old.exists(), "the old draft goes");
        assert!(young.exists(), "a draft that may be in use stays");
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_error() {
        let data = tempfile::tempdir().unwrap();
        let blocked = data.path().join("data");
        std::fs::write(&blocked, "not a folder").unwrap();
        assert!(mark(&blocked, "s1", MAIN, Path::new("D:/x")).is_err());
        assert!(!seen(&blocked, "s1", MAIN, Path::new("D:/x")));
    }

    /// Add `values` for `agent` of `session` through [`update`].
    fn add(data: &Path, session: &str, agent: &str, values: Vec<String>) -> Result<()> {
        update(data, session, agent, |_| (values, ()))
    }

    #[test]
    fn a_file_a_line_and_the_search_reminder_are_kept_apart_from_roots() {
        let data = tempfile::tempdir().unwrap();
        let data = data.path();
        let file = Path::new("D:/work/app/src/lib.rs");
        let other = Path::new("D:/work/app/src/main.rs");
        assert!(!kept(data, "s1", MAIN).file_seen(file));
        assert_eq!(kept(data, "s1", MAIN).cards(), 0);
        add(
            data,
            "s1",
            MAIN,
            vec![value(CARD, file), value(CARD, other)],
        )
        .unwrap();
        let now = kept(data, "s1", MAIN);
        assert!(now.has(&value(CARD, file)));
        assert!(now.file_seen(Path::new(r"d:\Work\App\src\LIB.rs")));
        assert!(!now.has(&value(LINE, file)));
        assert!(now.file_seen(other));
        assert_eq!(now.cards(), 2);
        // Another agent, another session.
        assert!(!kept(data, "s1", "a1").file_seen(file));
        assert!(!kept(data, "s2", MAIN).file_seen(file));
        assert_eq!(kept(data, "s1", "a1").cards(), 0);
        // A line and a file with no note are no cards: the count stays.
        let third = Path::new("D:/work/app/src/third.rs");
        let fourth = Path::new("D:/work/app/src/fourth.rs");
        add(
            data,
            "s1",
            MAIN,
            vec![value(LINE, third), value(NONE, fourth)],
        )
        .unwrap();
        let now = kept(data, "s1", MAIN);
        assert!(now.has(&value(LINE, third)) && !now.has(&value(CARD, third)));
        assert!(now.file_seen(third) && now.file_seen(fourth));
        assert_eq!(now.cards(), 2);
        assert!(!now.search_seen());
        add(data, "s1", MAIN, vec![SEARCH.to_string()]).unwrap();
        assert!(kept(data, "s1", MAIN).search_seen() && !kept(data, "s1", "a1").search_seen());
        // A root of the same agent is not confused with any of them, even a
        // folder that has the name of a file.
        assert!(!seen(data, "s1", MAIN, file));
        assert!(mark(data, "s1", MAIN, file).unwrap());
        assert!(seen(data, "s1", MAIN, file));
        assert_eq!(kept(data, "s1", MAIN).cards(), 2);
    }

    #[test]
    fn a_file_written_before_the_prefixes_still_reads() {
        let data = tempfile::tempdir().unwrap();
        let path = file(data.path(), "s1");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"main":["d:/other/project"],"a1":["d:/x"]}"#).unwrap();
        assert!(seen(data.path(), "s1", MAIN, Path::new("D:/other/Project")));
        assert!(seen(data.path(), "s1", "a1", Path::new("D:/x")));
        assert_eq!(kept(data.path(), "s1", MAIN).cards(), 0);
        add(data.path(), "s1", MAIN, vec![SEARCH.to_string()]).unwrap();
        assert!(seen(data.path(), "s1", MAIN, Path::new("D:/other/Project")));
        // The file keeps the shape older versions read: agent to a list of
        // text values.
        let text = std::fs::read_to_string(&path).unwrap();
        let shape: BTreeMap<String, Vec<String>> = serde_json::from_str(&text).unwrap();
        assert_eq!(shape["main"], ["d:/other/project", "search"]);
    }

    #[test]
    fn a_root_is_marked_once_and_the_second_mark_says_so() {
        let data = tempfile::tempdir().unwrap();
        let root = Path::new("D:/other/project");
        assert!(mark(data.path(), "s1", MAIN, root).unwrap());
        assert!(!mark(data.path(), "s1", MAIN, root).unwrap());
        assert!(mark(data.path(), "s1", "a1", root).unwrap());
    }

    #[test]
    fn nothing_new_writes_nothing() {
        let data = tempfile::tempdir().unwrap();
        let answer = update(data.path(), "s1", MAIN, |_| (Vec::new(), 7)).unwrap();
        assert_eq!(answer, 7);
        assert!(!file(data.path(), "s1").exists(), "no file for nothing");
        add(data.path(), "s1", MAIN, vec![SEARCH.to_string()]).unwrap();
        let path = file(data.path(), "s1");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
        // A value kept before is nothing new either.
        add(data.path(), "s1", MAIN, vec![SEARCH.to_string()]).unwrap();
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(modified, old, "the file was not written again");
    }

    #[test]
    fn a_held_lock_keeps_nothing_and_gives_up_soon() {
        let data = tempfile::tempdir().unwrap();
        add(data.path(), "s1", MAIN, vec!["d:/a".into()]).unwrap();
        let lock = file(data.path(), "s1").with_extension("lock");
        std::fs::write(&lock, "").unwrap();
        let started = std::time::Instant::now();
        assert!(add(data.path(), "s1", MAIN, vec!["d:/b".into()]).is_err());
        // It gives up long before the lock could grow stale. The pauses add up
        // to 80 ms, but Windows sleeps in steps of its timer (often 15.6 ms)
        // and a loaded test runner slows the file calls, so the bound is a
        // second, not the pauses' sum.
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        assert!(!seen(data.path(), "s1", MAIN, Path::new("D:/b")));
        assert!(lock.exists(), "another hook's lock is left alone");
        // The same lock, left by a hook that was killed: taken over.
        let old = std::time::SystemTime::now() - LOCK_STALE - std::time::Duration::from_secs(1);
        std::fs::File::options()
            .write(true)
            .open(&lock)
            .unwrap()
            .set_modified(old)
            .unwrap();
        add(data.path(), "s1", MAIN, vec!["d:/b".into()]).unwrap();
        assert!(seen(data.path(), "s1", MAIN, Path::new("D:/b")));
        assert!(seen(data.path(), "s1", MAIN, Path::new("D:/a")));
        assert!(!lock.exists(), "the lock is let go");
    }

    #[test]
    fn parallel_changes_lose_no_value() {
        let data = tempfile::tempdir().unwrap();
        let data = data.path().to_path_buf();
        let workers: Vec<_> = (0..8)
            .map(|worker| {
                let data = data.clone();
                std::thread::spawn(move || {
                    let mut kept_here = Vec::new();
                    for n in 0..10 {
                        let value = format!("d:/w{worker}/v{n}");
                        // A lock not taken keeps nothing; the caller tries at
                        // its next call, as a hook does.
                        if add(&data, "s1", MAIN, vec![value.clone()]).is_ok() {
                            kept_here.push(value);
                        }
                    }
                    kept_here
                })
            })
            .collect();
        let added: Vec<String> = workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect();
        assert!(!added.is_empty());
        let now = kept(&data, "s1", MAIN);
        for value in &added {
            assert!(now.has(value), "{value} was lost");
        }
        assert_eq!(now.0.len(), added.len());
    }

    #[test]
    fn a_broken_file_says_nothing_was_judged() {
        let data = tempfile::tempdir().unwrap();
        let path = file(data.path(), "s1");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ nope").unwrap();
        assert!(!seen(data.path(), "s1", MAIN, Path::new("D:/x")));
        mark(data.path(), "s1", MAIN, Path::new("D:/x")).unwrap();
        assert!(seen(data.path(), "s1", MAIN, Path::new("D:/x")));
    }
}
