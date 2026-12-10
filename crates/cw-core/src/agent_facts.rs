//! The owner's switch for what a coding agent's tool-use hook says about its
//! own project.
//!
//! One small text file in the data directory holds it. The desktop app
//! changes it, and `codewiki hook tool-use` reads it at every call, so a
//! change takes effect without restarting an agent. When it is on, the hook
//! gives an agent what the repository's wiki says about a file at the agent's
//! first edit of it, and once reminds the agent of the search tools. Off, it
//! says neither.
//!
//! A missing file means on. A file that is there but cannot be read, or says
//! anything but `on` or `off`, is damaged, and means off: an agent is never
//! given more than the owner chose because a file went wrong. The API has the
//! shape of [`crate::agent_projects`].

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Name of the file that holds the switch.
pub const FILE: &str = "agents-facts.txt";

/// What the switch is when nobody chose.
pub const DEFAULT: bool = true;

/// Path of the file that holds the switch.
pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

/// Whether the hook may tell an agent what the wiki says about its own
/// project: the facts of a file at its first edit, and the reminder of the
/// search tools.
pub fn allowed(data_dir: &Path) -> bool {
    match std::fs::read_to_string(file(data_dir)) {
        Ok(text) => text.trim().eq_ignore_ascii_case("on"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DEFAULT,
        Err(_) => false,
    }
}

/// Let the hook speak, or stop it. Creates the data directory when it is
/// missing and writes through a draft, so a reader never sees half a file.
pub fn save(data_dir: &Path, on: bool) -> Result<()> {
    let path = file(data_dir);
    std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
    let draft = data_dir.join(format!("{FILE}.tmp"));
    std::fs::write(&draft, if on { "on\n" } else { "off\n" }).map_err(|e| Error::io(&draft, e))?;
    std::fs::rename(&draft, &path).map_err(|e| Error::io(&path, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_on() {
        let dir = tempfile::tempdir().unwrap();
        assert!(allowed(dir.path()));
        assert!(allowed(&dir.path().join("not-made-yet")));
    }

    #[test]
    fn on_and_off_are_read_in_any_case() {
        let dir = tempfile::tempdir().unwrap();
        for (text, expected) in [
            ("on\n", true),
            ("OFF", false),
            (" off ", false),
            ("On", true),
        ] {
            std::fs::write(file(dir.path()), text).unwrap();
            assert_eq!(allowed(dir.path()), expected, "{text:?}");
        }
    }

    #[test]
    fn a_damaged_file_is_off() {
        let dir = tempfile::tempdir().unwrap();
        for text in ["", "yes", "1", "\u{0}"] {
            std::fs::write(file(dir.path()), text).unwrap();
            assert!(!allowed(dir.path()), "{text:?}");
        }
        std::fs::write(file(dir.path()), [0xff, 0xfe, 0xfd]).unwrap();
        assert!(!allowed(dir.path()), "bytes that are no text");
        // A folder where the file should be cannot be read either.
        let blocked = tempfile::tempdir().unwrap();
        std::fs::create_dir(file(blocked.path())).unwrap();
        assert!(!allowed(blocked.path()));
    }

    #[test]
    fn a_saved_switch_is_read_back_and_leaves_no_draft() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("not-made-yet");
        save(&data, false).unwrap();
        assert!(!allowed(&data));
        save(&data, true).unwrap();
        assert!(allowed(&data));
        assert_eq!(std::fs::read_dir(&data).unwrap().count(), 1);
    }
}
