//! Locations of per-user data.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::DEV_BUILD;
use crate::hash::sha256_hex;

/// Environment variable that overrides the data directory (used in Docker).
pub const DATA_DIR_ENV: &str = "CODELORE_DATA_DIR";

/// The name of CodeLore's folders under `%LOCALAPPDATA%` and `%APPDATA%`. A
/// development build has folders of its own ([`crate::DEV_BUILD`]): a run
/// from the sources would otherwise use, and on Quit stop, the backend of an
/// installed CodeLore, and read and write its index and settings.
pub const APP_FOLDER: &str = if DEV_BUILD {
    "CodeLore-Dev"
} else {
    "CodeLore"
};

/// [`APP_FOLDER`] as it is spelled under `$XDG_DATA_HOME` and `~/.local/share`.
const UNIX_FOLDER: &str = if DEV_BUILD {
    "codelore-dev"
} else {
    "codelore"
};

/// The data folder when the system names no home: relative to the working
/// folder.
const FALLBACK: &str = ".codelore-data";

/// The name [`APP_FOLDER`] had when CodeLore was called CodeWiki. A folder
/// of this name is renamed to the new one once ([`migrated`]); a later
/// release removes the legacy names.
pub const LEGACY_APP_FOLDER: &str = if DEV_BUILD {
    "CodeWiki-Dev"
} else {
    "CodeWiki"
};

/// The name [`UNIX_FOLDER`] had when CodeLore was called CodeWiki.
const LEGACY_UNIX_FOLDER: &str = if DEV_BUILD {
    "codewiki-dev"
} else {
    "codewiki"
};

/// The name [`FALLBACK`] had when CodeLore was called CodeWiki.
const LEGACY_FALLBACK: &str = ".codewiki-data";

/// Directory for indexes and backend state.
///
/// `CODELORE_DATA_DIR` (or the legacy `CODEWIKI_DATA_DIR`) when set,
/// otherwise `%LOCALAPPDATA%\CodeLore` on Windows and `$XDG_DATA_HOME/codelore`
/// or `~/.local/share/codelore` elsewhere. A development build uses
/// `CodeLore-Dev` and `codelore-dev` instead ([`APP_FOLDER`]). A folder left
/// under the CodeWiki name is renamed on the first call ([`migrated`]), so
/// every program reaches its data folder through the move before it opens a
/// file there. A named folder is used as it is, but for the legacy default
/// folder named under the legacy variable alone ([`names_legacy_default`]).
pub fn data_dir() -> PathBuf {
    data_dir_in(|name| std::env::var_os(name), MOVE.load(Ordering::Relaxed))
}

/// Whether [`move_legacy_folders`] was called: only then is a folder moved.
/// A test never calls it, so no test moves a folder of the machine it runs
/// on.
static MOVE: AtomicBool = AtomicBool::new(false);

/// Rename the data folder and the `%APPDATA%` folder from their CodeWiki
/// names to the CodeLore ones ([`migrated`]), now and for every later call of
/// [`data_dir`] and [`roaming_dir`]. Each program calls it first in `main`,
/// before anything (its log, its instance lock, `backend.json`) opens a file
/// in either folder.
pub fn move_legacy_folders() {
    MOVE.store(true, Ordering::Relaxed);
    let _ = data_dir();
    let _ = roaming_dir();
}

/// [`move_legacy_folders`], trying a refused rename again for about five
/// seconds ([`PATIENT_ATTEMPTS`] times, [`PATIENT_PAUSE`] apart) before it
/// falls back to the old folder. The app calls it: CodeWiki 0.10's updater
/// starts it and only then lets the old app end, which still holds files in
/// the folder for a moment, and a fallback would keep the old folder for a
/// run that may last weeks. The command line (a hook, with a time budget, at
/// every session start of an agent) and the MCP server try once.
pub fn move_legacy_folders_patiently() {
    PATIENT.store(true, Ordering::Relaxed);
    move_legacy_folders();
}

/// Whether [`move_legacy_folders_patiently`] was called.
static PATIENT: AtomicBool = AtomicBool::new(false);

/// How often, and how far apart, a patient move tries a refused rename.
const PATIENT_ATTEMPTS: u32 = 20;
const PATIENT_PAUSE: Duration = Duration::from_millis(250);

/// Whether a moved folder is asked for ([`move_legacy_folders`]).
pub(crate) fn moving() -> bool {
    MOVE.load(Ordering::Relaxed)
}

/// [`data_dir`], with the environment read through `env`; `migrate` says
/// whether a folder under its legacy name is moved.
fn data_dir_in(env: impl Fn(&str) -> Option<OsString>, migrate: bool) -> PathBuf {
    let (new, old) = default_folders(&env);
    if let Some(dir) = crate::env::var_os_with("DATA_DIR", &env)
        && !names_legacy_default(&env, "DATA_DIR", &old)
    {
        return PathBuf::from(dir);
    }
    if migrate { migrated(&new, &old) } else { new }
}

/// The default data folder, as [`data_dir`] gives it when no variable names
/// one, with the environment read through `env`.
pub(crate) fn default_data_dir_in(
    env: &impl Fn(&str) -> Option<OsString>,
    migrate: bool,
) -> PathBuf {
    let (new, old) = default_folders(env);
    if migrate { migrated(&new, &old) } else { new }
}

/// Whether the variable `suffix` names `legacy`, a default folder under its
/// legacy name, under the legacy variable alone (`CODEWIKI_<suffix>` set,
/// `CODELORE_<suffix>` not). Such a folder is no choice of the user's: a
/// CodeWiki 0.10 program that still runs, its MCP bridge, passes its own
/// default folder on to the backend it starts (`codewiki serve`, now
/// CodeLore's), after CodeLore moved that folder. Taken as named, it would be
/// made again and a second backend would index the same repositories. Read
/// as the default instead, it goes through the move ([`migrated`]).
///
/// The new variable naming the old folder stays a choice: CodeLore's app
/// passes `CODELORE_DATA_DIR` to its backend, the old folder when its own
/// move fell back to it.
pub(crate) fn names_legacy_default(
    env: &impl Fn(&str) -> Option<OsString>,
    suffix: &str,
    legacy: &Path,
) -> bool {
    let set = |name: String| env(&name).filter(|value| !value.is_empty());
    if set(format!("{}{suffix}", crate::env::PREFIX)).is_some() {
        return false;
    }
    set(format!("{}{suffix}", crate::env::LEGACY_PREFIX))
        .is_some_and(|value| same_folder(Path::new(&value), legacy))
}

/// Whether `a` and `b` name the same folder as written, a trailing separator
/// aside; without regard to case on Windows, as Windows reads paths, where
/// `/` also separates.
fn same_folder(a: &Path, b: &Path) -> bool {
    let text = |path: &Path| {
        let text = path.to_string_lossy();
        let text = text.trim_end_matches(['/', '\\']);
        if cfg!(windows) {
            text.replace('/', "\\").to_lowercase()
        } else {
            text.to_string()
        }
    };
    text(a) == text(b)
}

/// The data folder the system's variables give, and the folder of the same
/// place under its legacy name.
pub(crate) fn default_folders(env: &impl Fn(&str) -> Option<OsString>) -> (PathBuf, PathBuf) {
    let var = |name: &str| env(name).filter(|value| !value.is_empty());
    if let Some(local) = var("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        return (local.join(APP_FOLDER), local.join(LEGACY_APP_FOLDER));
    }
    let unix = |root: PathBuf| (root.join(UNIX_FOLDER), root.join(LEGACY_UNIX_FOLDER));
    if let Some(xdg) = var("XDG_DATA_HOME") {
        return unix(PathBuf::from(xdg));
    }
    match var("HOME") {
        Some(home) => unix(PathBuf::from(home).join(".local").join("share")),
        None => (PathBuf::from(FALLBACK), PathBuf::from(LEGACY_FALLBACK)),
    }
}

/// The data folder CodeWiki 0.10 used on this machine
/// (`%LOCALAPPDATA%\CodeWiki`, `CodeWiki-Dev` for a development build), from
/// the default roots: no override, no move. For a check whether an entry
/// belongs to that copy.
pub fn legacy_data_dir() -> PathBuf {
    default_folders(&|name| std::env::var_os(name)).1
}

/// CodeLore's folder under `%APPDATA%`, for the app's small settings and
/// the error-report switch: `%APPDATA%\CodeLore` (`CodeLore-Dev` for a
/// development build). A folder left under the CodeWiki name is renamed on
/// the first call ([`migrated`]). `None` when `APPDATA` is not set.
pub fn roaming_dir() -> Option<PathBuf> {
    roaming_dir_in(|name| std::env::var_os(name), MOVE.load(Ordering::Relaxed))
}

/// [`roaming_dir`], with the environment read through `env`; `migrate` says
/// whether a folder under its legacy name is moved.
fn roaming_dir_in(env: impl Fn(&str) -> Option<OsString>, migrate: bool) -> Option<PathBuf> {
    let root = PathBuf::from(env("APPDATA").filter(|value| !value.is_empty())?);
    let new = root.join(APP_FOLDER);
    Some(if migrate {
        migrated(&new, &root.join(LEGACY_APP_FOLDER))
    } else {
        new
    })
}

/// The folder to use for `new`, once `old`, its legacy name, has been moved
/// to it: [`migrate_with`] with a rename, done once per process for each
/// folder. Later calls give the same answer without touching the disk.
pub fn migrated(new: &Path, old: &Path) -> PathBuf {
    static DONE: Mutex<BTreeMap<PathBuf, PathBuf>> = Mutex::new(BTreeMap::new());
    let attempts = if PATIENT.load(Ordering::Relaxed) {
        PATIENT_ATTEMPTS
    } else {
        1
    };
    let mut done = DONE.lock().unwrap_or_else(PoisonError::into_inner);
    done.entry(new.to_path_buf())
        .or_insert_with(|| {
            migrate_with(new, old, |from, to| {
                rename_retrying(from, to, attempts, PATIENT_PAUSE, |from, to| {
                    std::fs::rename(from, to)
                })
            })
        })
        .clone()
}

/// Rename `from` to `to` with `rename`, up to `attempts` times, `pause`
/// apart, while it is refused: a program that is ending may still hold a
/// file in the folder, and Windows refuses to rename a folder with an open
/// file in it (checked 2026-12-19, also when the file was opened with Rust's
/// default sharing, which allows a delete). It stops trying once `to`
/// exists or `from` is gone: another program moved it.
fn rename_retrying(
    from: &Path,
    to: &Path,
    attempts: u32,
    pause: Duration,
    mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut attempt = 1;
    loop {
        match rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if attempt >= attempts || to.exists() || !from.is_dir() => return Err(e),
            Err(_) => {
                attempt += 1;
                std::thread::sleep(pause);
            }
        }
    }
}

/// The folder to use for `new`. When only `old` exists, it is renamed to
/// `new` with `rename`, one atomic step on one volume. When the rename fails
/// (a running CodeWiki holds a file in it), a warning goes to the log and
/// `old` is used for this run. When both exist, `new` is used and `old` is
/// left alone. No other folder is touched.
fn migrate_with(
    new: &Path,
    old: &Path,
    rename: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> PathBuf {
    if new.exists() || !old.is_dir() {
        return new.to_path_buf();
    }
    match rename(old, new) {
        Ok(()) => {
            crate::logs::note(
                log::Level::Info,
                format!("moved {} to {}", old.display(), new.display()),
            );
            new.to_path_buf()
        }
        // Another program moved it in the meantime.
        Err(_) if new.exists() => new.to_path_buf(),
        Err(error) => {
            crate::logs::note(
                log::Level::Warn,
                format!(
                    "could not move {} to {}: {error}; using {} for this run \
                     (stop CodeWiki and start CodeLore again to move it)",
                    old.display(),
                    new.display(),
                    old.display()
                ),
            );
            old.to_path_buf()
        }
    }
}

/// Stable identifier for a repository: its folder name plus a short hash of
/// the full path, so two checkouts with the same name do not collide.
pub fn repo_id(root: &Path) -> String {
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let text = canonical
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
    let text = text.trim_start_matches("//?/").trim_end_matches('/');
    let name: String = text
        .rsplit('/')
        .next()
        .unwrap_or("repo")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("{name}-{}", &sha256_hex(text)[..8])
}

/// Path of the index database for a repository.
pub fn index_path(root: &Path) -> PathBuf {
    index_path_in(&data_dir(), root)
}

/// Path of the index database for a repository under a given data directory.
pub fn index_path_in(data_dir: &Path, root: &Path) -> PathBuf {
    data_dir.join("index").join(format!("{}.db", repo_id(root)))
}

/// `path` as people read and type it: without the `\\?\` prefix that
/// `canonicalize` adds on Windows. `\\?\C:\a` is `C:\a`, and
/// `\\?\UNC\host\share` is `\\host\share`.
pub fn strip_verbatim(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verbatim_path_is_shown_as_people_type_it() {
        assert_eq!(strip_verbatim(Path::new(r"\\?\C:\a")), Path::new(r"C:\a"));
        assert_eq!(
            strip_verbatim(Path::new(r"\\?\UNC\h\s")),
            Path::new(r"\\h\s")
        );
        assert_eq!(strip_verbatim(Path::new(r"C:\a")), Path::new(r"C:\a"));
        assert_eq!(strip_verbatim(Path::new("a/b")), Path::new("a/b"));
    }

    #[test]
    fn repo_id_is_stable_and_file_name_safe() {
        let a = repo_id(Path::new("C:/Code/My Repo"));
        let b = repo_id(Path::new("c:\\code\\my repo\\"));
        assert_eq!(a, b);
        assert!(a.starts_with("my-repo-"));
        assert!(
            a.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_ne!(a, repo_id(Path::new("D:/Other/My Repo")));
    }

    /// [`data_dir_in`] as a program that moved its legacy folders sees it.
    fn data_dir_from(env: impl Fn(&str) -> Option<OsString>) -> PathBuf {
        data_dir_in(env, true)
    }

    fn roaming_dir_from(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
        roaming_dir_in(env, true)
    }

    #[test]
    fn nothing_moves_until_the_program_asks() {
        let root = tempfile::tempdir().unwrap();
        folder_with_file(&root.path().join(LEGACY_APP_FOLDER));
        let env = || {
            os_env(vec![
                ("LOCALAPPDATA", root.path().into()),
                ("APPDATA", root.path().into()),
            ])
        };
        assert_eq!(data_dir_in(env(), false), root.path().join(APP_FOLDER));
        assert_eq!(
            roaming_dir_in(env(), false),
            Some(root.path().join(APP_FOLDER))
        );
        assert!(root.path().join(LEGACY_APP_FOLDER).is_dir());
        assert!(!root.path().join(APP_FOLDER).exists());
    }

    fn env_of<'a>(vars: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    #[test]
    fn data_dir_takes_the_variable_first_then_the_app_folder() {
        let named = [
            (DATA_DIR_ENV, r"D:\data"),
            ("LOCALAPPDATA", r"C:\Users\me\AppData\Local"),
        ];
        assert_eq!(data_dir_from(env_of(&named)), PathBuf::from(r"D:\data"));

        // An empty variable counts as unset.
        let local = [
            (DATA_DIR_ENV, ""),
            ("LOCALAPPDATA", r"C:\Users\me\AppData\Local"),
        ];
        assert_eq!(
            data_dir_from(env_of(&local)),
            PathBuf::from(r"C:\Users\me\AppData\Local").join(APP_FOLDER)
        );

        // The legacy variable works alone, and the new one wins over it.
        let legacy = [
            ("CODEWIKI_DATA_DIR", r"D:\old"),
            ("LOCALAPPDATA", r"C:\Users\me\AppData\Local"),
        ];
        assert_eq!(data_dir_from(env_of(&legacy)), PathBuf::from(r"D:\old"));
        let both = [(DATA_DIR_ENV, r"D:\new"), ("CODEWIKI_DATA_DIR", r"D:\old")];
        assert_eq!(data_dir_from(env_of(&both)), PathBuf::from(r"D:\new"));

        let xdg = [("XDG_DATA_HOME", "/home/me/.data")];
        assert_eq!(
            data_dir_from(env_of(&xdg)),
            PathBuf::from("/home/me/.data").join(UNIX_FOLDER)
        );
    }

    fn os_env(vars: Vec<(&'static str, PathBuf)>) -> impl Fn(&str) -> Option<OsString> {
        move |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.clone().into_os_string())
        }
    }

    /// A folder with one file in it, so that a move can be seen.
    fn folder_with_file(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("settings.json"), "{}").unwrap();
    }

    #[test]
    fn a_new_folder_alone_is_used() {
        let root = tempfile::tempdir().unwrap();
        folder_with_file(&root.path().join(APP_FOLDER));
        let dir = data_dir_from(os_env(vec![("LOCALAPPDATA", root.path().into())]));
        assert_eq!(dir, root.path().join(APP_FOLDER));
        assert!(!root.path().join(LEGACY_APP_FOLDER).exists());
    }

    #[test]
    fn an_old_folder_alone_is_renamed_to_the_new_name() {
        let root = tempfile::tempdir().unwrap();
        folder_with_file(&root.path().join(LEGACY_APP_FOLDER));
        // A sibling that only starts like the old name is never touched.
        folder_with_file(&root.path().join("CodeWiki-release"));
        let dir = data_dir_from(os_env(vec![("LOCALAPPDATA", root.path().into())]));
        assert_eq!(dir, root.path().join(APP_FOLDER));
        assert!(dir.join("settings.json").is_file());
        assert!(!root.path().join(LEGACY_APP_FOLDER).exists());
        assert!(root.path().join("CodeWiki-release/settings.json").is_file());
        // Asked again, the answer is the same and nothing moves.
        let again = data_dir_from(os_env(vec![("LOCALAPPDATA", root.path().into())]));
        assert_eq!(again, dir);
    }

    #[test]
    fn with_both_folders_the_new_one_is_used_and_the_old_one_left_alone() {
        let root = tempfile::tempdir().unwrap();
        folder_with_file(&root.path().join(APP_FOLDER));
        folder_with_file(&root.path().join(LEGACY_APP_FOLDER));
        let dir = data_dir_from(os_env(vec![("LOCALAPPDATA", root.path().into())]));
        assert_eq!(dir, root.path().join(APP_FOLDER));
        assert!(
            root.path()
                .join(LEGACY_APP_FOLDER)
                .join("settings.json")
                .is_file()
        );
    }

    #[test]
    fn a_rename_that_fails_leaves_the_old_folder_in_use_for_this_run() {
        let root = tempfile::tempdir().unwrap();
        let (new, old) = (
            root.path().join(APP_FOLDER),
            root.path().join(LEGACY_APP_FOLDER),
        );
        folder_with_file(&old);
        let used = migrate_with(&new, &old, |_, _| {
            Err(std::io::Error::other("a running backend holds a file"))
        });
        assert_eq!(used, old);
        assert!(old.join("settings.json").is_file());
        assert!(!new.exists());
    }

    #[test]
    fn a_rename_that_fails_because_another_program_moved_it_uses_the_new_folder() {
        let root = tempfile::tempdir().unwrap();
        let (new, old) = (
            root.path().join(APP_FOLDER),
            root.path().join(LEGACY_APP_FOLDER),
        );
        folder_with_file(&old);
        let used = migrate_with(&new, &old, |from, to| {
            std::fs::rename(from, to)?;
            Err(std::io::Error::other("lost the race"))
        });
        assert_eq!(used, new);
    }

    #[test]
    fn a_named_data_folder_skips_the_move() {
        let root = tempfile::tempdir().unwrap();
        folder_with_file(&root.path().join(LEGACY_APP_FOLDER));
        let named = root.path().join("named");
        for variable in [DATA_DIR_ENV, "CODEWIKI_DATA_DIR"] {
            let dir = data_dir_from(os_env(vec![
                (variable, named.clone()),
                ("LOCALAPPDATA", root.path().into()),
            ]));
            assert_eq!(dir, named);
            assert!(root.path().join(LEGACY_APP_FOLDER).is_dir());
            assert!(!root.path().join(APP_FOLDER).exists());
        }
    }

    #[test]
    fn an_old_bridge_naming_the_old_default_folder_gets_the_moved_one() {
        let root = tempfile::tempdir().unwrap();
        let (new, old) = (
            root.path().join(APP_FOLDER),
            root.path().join(LEGACY_APP_FOLDER),
        );
        folder_with_file(&old);
        // A CodeWiki 0.10 bridge passes its default folder on to the
        // backend it starts, spelled in any case and with a separator at
        // the end: the default, moved.
        let spellings = [
            old.clone(),
            PathBuf::from(format!("{}\\", old.display())),
            PathBuf::from(old.to_string_lossy().to_uppercase()),
        ];
        for (at, named) in spellings.into_iter().enumerate() {
            if at == 2 && !cfg!(windows) {
                continue;
            }
            let dir = data_dir_from(os_env(vec![
                ("CODEWIKI_DATA_DIR", named.clone()),
                ("LOCALAPPDATA", root.path().into()),
            ]));
            assert_eq!(dir, new, "{}", named.display());
        }
        assert!(new.join("settings.json").is_file());
        assert!(!old.exists());
    }

    #[test]
    fn the_new_variable_naming_the_old_folder_keeps_it() {
        // CodeLore's app passes the old folder to its backend when its own
        // move fell back to it: that stays the folder.
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join(LEGACY_APP_FOLDER);
        folder_with_file(&old);
        for vars in [
            vec![(DATA_DIR_ENV, old.clone())],
            vec![
                (DATA_DIR_ENV, old.clone()),
                ("CODEWIKI_DATA_DIR", old.clone()),
            ],
        ] {
            let mut vars = vars;
            vars.push(("LOCALAPPDATA", root.path().into()));
            assert_eq!(data_dir_from(os_env(vars)), old);
        }
        assert!(old.is_dir());
        assert!(!root.path().join(APP_FOLDER).exists());
        // Another folder under the legacy variable is the user's choice.
        let chosen = root.path().join("CodeWiki-chosen");
        let dir = data_dir_from(os_env(vec![
            ("CODEWIKI_DATA_DIR", chosen.clone()),
            ("LOCALAPPDATA", root.path().into()),
        ]));
        assert_eq!(dir, chosen);
    }

    #[test]
    fn a_refused_rename_is_tried_again_only_as_often_as_asked() {
        let root = tempfile::tempdir().unwrap();
        let (new, old) = (root.path().join("new"), root.path().join("old"));
        folder_with_file(&old);
        let refused = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        // Once: the command line and the MCP server.
        let mut tries = 0;
        let once = rename_retrying(&old, &new, 1, Duration::ZERO, |_, _| {
            tries += 1;
            Err(refused())
        });
        assert!(once.is_err());
        assert_eq!(tries, 1);
        // Patiently: the app, while the exiting CodeWiki lets go.
        let mut tries = 0;
        let patient = rename_retrying(&old, &new, 20, Duration::ZERO, |from, to| {
            tries += 1;
            if tries < 5 {
                Err(refused())
            } else {
                std::fs::rename(from, to)
            }
        });
        assert!(patient.is_ok());
        assert_eq!(tries, 5);
        assert!(new.join("settings.json").is_file());
        // A folder another program moved meanwhile ends the tries.
        folder_with_file(&old);
        let mut tries = 0;
        let moved = rename_retrying(&old, &new, 20, Duration::ZERO, |_, _| {
            tries += 1;
            Err(refused())
        });
        assert!(moved.is_err());
        assert_eq!(tries, 1);
        assert_eq!(PATIENT_ATTEMPTS, 20);
        assert_eq!(PATIENT_PAUSE * PATIENT_ATTEMPTS, Duration::from_secs(5));
    }

    #[test]
    fn the_unix_folder_moves_too() {
        let root = tempfile::tempdir().unwrap();
        folder_with_file(&root.path().join(LEGACY_UNIX_FOLDER));
        let dir = data_dir_from(os_env(vec![("XDG_DATA_HOME", root.path().into())]));
        assert_eq!(dir, root.path().join(UNIX_FOLDER));
        assert!(dir.join("settings.json").is_file());
    }

    #[test]
    fn the_folder_without_a_home_is_the_relative_fallback() {
        assert_eq!(
            default_folders(&|_: &str| None),
            (
                PathBuf::from(".codelore-data"),
                PathBuf::from(LEGACY_FALLBACK)
            )
        );
        assert_eq!(LEGACY_FALLBACK, ".codewiki-data");
    }

    #[test]
    fn the_roaming_folder_moves_once_and_needs_appdata() {
        let root = tempfile::tempdir().unwrap();
        folder_with_file(&root.path().join(LEGACY_APP_FOLDER));
        let dir = roaming_dir_from(os_env(vec![("APPDATA", root.path().into())]));
        assert_eq!(dir, Some(root.path().join(APP_FOLDER)));
        assert!(root.path().join(APP_FOLDER).join("settings.json").is_file());
        assert_eq!(
            roaming_dir_from(os_env(vec![("APPDATA", PathBuf::new())])),
            None
        );
        assert_eq!(roaming_dir_from(os_env(vec![])), None);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_development_build_moves_the_old_development_folders() {
        assert_eq!(LEGACY_APP_FOLDER, "CodeWiki-Dev");
        assert_eq!(LEGACY_UNIX_FOLDER, "codewiki-dev");
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn a_release_build_moves_the_old_installed_folders() {
        assert_eq!(LEGACY_APP_FOLDER, "CodeWiki");
        assert_eq!(LEGACY_UNIX_FOLDER, "codewiki");
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_development_build_keeps_folders_and_a_name_of_its_own() {
        assert_eq!(APP_FOLDER, "CodeLore-Dev");
        assert_eq!(UNIX_FOLDER, "codelore-dev");
        assert_eq!(crate::APP_NAME, "CodeLore Dev");
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn a_release_build_uses_the_installed_folders_and_name() {
        assert_eq!(APP_FOLDER, "CodeLore");
        assert_eq!(UNIX_FOLDER, "codelore");
        assert_eq!(crate::APP_NAME, "CodeLore");
    }
}
