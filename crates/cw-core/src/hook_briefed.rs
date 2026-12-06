//! The projects an agent hook has already judged for a session.
//!
//! `codewiki hook tool-use` runs before every file and shell call. When a call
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
//! There is no lock. Two hooks that run at the same moment (parallel tool
//! calls) may both read the file before either writes it. If they judge the
//! same root, both brief once, which repeats one message. If they judge
//! different roots, the later write can lose the earlier root, so that
//! project may be briefed a second time. Neither breaks anything.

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

/// What a session's file holds: the roots judged, for each agent.
type Roots = BTreeMap<String, Vec<String>>;

fn read(data_dir: &Path, session: &str) -> Roots {
    std::fs::read_to_string(file(data_dir, session))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Whether `agent` of `session` was judged for `root` before. A missing or
/// unreadable file says no.
pub fn seen(data_dir: &Path, session: &str, agent: &str, root: &Path) -> bool {
    let key = folder_key(root);
    read(data_dir, session)
        .get(agent)
        .is_some_and(|roots| roots.contains(&key))
}

/// Keep `root` as judged for `agent` of `session`. Creates the folder when it
/// is missing, writes through a draft so a reader never sees half a file, and
/// deletes the oldest sessions when a new one takes the number past
/// [`MAX_SESSIONS`].
pub fn mark(data_dir: &Path, session: &str, agent: &str, root: &Path) -> Result<()> {
    let path = file(data_dir, session);
    let dir = data_dir.join(DIR);
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let fresh = !path.exists();
    let mut roots = read(data_dir, session);
    let kept = roots.entry(agent.to_string()).or_default();
    let key = folder_key(root);
    if !kept.contains(&key) {
        kept.push(key);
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
    Ok(())
}

/// How old a draft must be before it is taken for left over: a hook killed
/// between its write and its rename leaves one, and no one reads it.
const DRAFT_AGE: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Delete the drafts left over for a day, then the oldest session files
/// beyond [`MAX_SESSIONS`], never `keep`.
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

/// Delete the `*.tmp` drafts in `dir` that are older than `age`.
fn prune_drafts(dir: &Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.elapsed().ok())
            .is_some_and(|elapsed| elapsed >= age);
        if path.extension().is_some_and(|ext| ext == "tmp") && old {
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
