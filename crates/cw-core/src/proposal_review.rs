//! How the wiki's proposal queue is reviewed.
//!
//! A proposal is a change to a note its owner edited by hand, and it waits
//! for a decision. One small text file in the data directory says who makes
//! that decision. `codewiki hook session-start`, the backend and the desktop
//! app read it; the app changes it. A file that is missing, cannot be read or
//! cannot be understood means [`Mode::Ask`], so a damaged file never turns
//! approval on.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Name of the file inside the data directory that holds the [`Mode`].
pub const FILE: &str = "proposal-review.txt";

/// What `decided_by` says of a proposal that [`Mode::ApproveAll`] approved.
pub const APPROVE_ALL_BY: &str = "approve everything";

/// Who decides the proposals that wait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// A person decides every proposal.
    #[default]
    Ask,
    /// A reviewing coding agent approves what it can check and holds the
    /// rest, with a reason, for the person. It never rejects, and a proposal
    /// that retires notes is always held.
    Auto,
    /// The backend approves every proposal as soon as it is made, one that
    /// retires notes too. Dangerous: nobody looks at what changes.
    ApproveAll,
}

impl Mode {
    /// The mode `text` names: `ask`, `auto` or `all`, in any case, with or
    /// without blanks around it.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        [Self::Ask, Self::Auto, Self::ApproveAll]
            .into_iter()
            .find(|mode| text.eq_ignore_ascii_case(mode.as_str()))
    }

    /// The word the file holds for this mode: `ask`, `auto` or `all`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Auto => "auto",
            Self::ApproveAll => "all",
        }
    }
}

/// Path of the mode file.
pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

/// The mode saved in the default data directory ([`crate::paths::data_dir`]).
pub fn load() -> Mode {
    load_in(&crate::paths::data_dir())
}

/// Save `mode` in the default data directory.
pub fn save(mode: Mode) -> Result<()> {
    save_in(&crate::paths::data_dir(), mode)
}

/// The mode saved in `data_dir`. A missing file, one that cannot be read and
/// one that names no mode all mean [`Mode::Ask`].
pub fn load_in(data_dir: &Path) -> Mode {
    std::fs::read_to_string(file(data_dir))
        .ok()
        .and_then(|text| Mode::parse(&text))
        .unwrap_or_default()
}

/// Save `mode` in `data_dir`, through a draft so a reader never sees half a
/// file. Creates the data directory when it is missing.
pub fn save_in(data_dir: &Path, mode: Mode) -> Result<()> {
    let path = file(data_dir);
    std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
    let draft = data_dir.join(format!("{FILE}.tmp"));
    std::fs::write(&draft, format!("{}\n", mode.as_str())).map_err(|e| Error::io(&draft, e))?;
    std::fs::rename(&draft, &path).map_err(|e| Error::io(&path, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [Mode; 3] = [Mode::Ask, Mode::Auto, Mode::ApproveAll];

    #[test]
    fn missing_file_is_ask() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_in(dir.path()), Mode::Ask);
        assert_eq!(Mode::default(), Mode::Ask);
    }

    #[test]
    fn each_word_is_its_mode_in_any_case() {
        for (text, mode) in [
            ("ask", Mode::Ask),
            ("auto\n", Mode::Auto),
            ("  all  ", Mode::ApproveAll),
            ("ALL", Mode::ApproveAll),
            ("Auto", Mode::Auto),
        ] {
            assert_eq!(Mode::parse(text), Some(mode), "{text:?}");
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(file(dir.path()), text).unwrap();
            assert_eq!(load_in(dir.path()), mode, "{text:?}");
        }
    }

    #[test]
    fn anything_else_is_ask() {
        for text in [
            "", "on", "yes", "true", "1", "approve", "autoo", "all auto", "{}",
        ] {
            assert_eq!(Mode::parse(text), None, "{text:?}");
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(file(dir.path()), text).unwrap();
            assert_eq!(load_in(dir.path()), Mode::Ask, "{text:?}");
        }
    }

    #[test]
    fn an_unreadable_file_is_ask() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the file should be cannot be read as text.
        std::fs::create_dir(file(dir.path())).unwrap();
        assert_eq!(load_in(dir.path()), Mode::Ask);
    }

    #[test]
    fn a_file_that_is_not_text_is_ask() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(file(dir.path()), [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(load_in(dir.path()), Mode::Ask);
    }

    #[test]
    fn the_words_round_trip() {
        for mode in MODES {
            assert_eq!(Mode::parse(mode.as_str()), Some(mode));
        }
        assert_eq!(Mode::Ask.as_str(), "ask");
        assert_eq!(Mode::Auto.as_str(), "auto");
        assert_eq!(Mode::ApproveAll.as_str(), "all");
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        for mode in MODES {
            save_in(dir.path(), mode).unwrap();
            assert_eq!(load_in(dir.path()), mode);
            assert_eq!(
                std::fs::read_to_string(file(dir.path())).unwrap(),
                format!("{}\n", mode.as_str())
            );
        }
        assert!(!dir.path().join(format!("{FILE}.tmp")).exists());
    }

    #[test]
    fn save_creates_a_missing_folder() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a").join("b");
        save_in(&nested, Mode::Auto).unwrap();
        assert_eq!(load_in(&nested), Mode::Auto);
    }
}
