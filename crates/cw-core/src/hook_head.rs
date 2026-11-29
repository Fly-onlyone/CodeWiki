//! The commit an agent hook last judged, for each repository.
//!
//! With auto explaining on, `codewiki hook stop` orders a sync when the wiki
//! is behind the code, and `codewiki hook session-start` does at the start
//! of a session. The stop hook runs at the end of every turn, so it must ask
//! once for each commit and not again: an agent that declined, a sync that
//! failed or a backend that is down would otherwise be ordered at every
//! turn. One small text file for each repository, in `hook-head` under the
//! data directory, holds the commit that was judged last: ordered for, or
//! found not to be behind.
//!
//! It is the one thing a hook writes, and it is never in the repository.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::paths::repo_id;

/// Name of the folder inside the data directory.
pub const DIR: &str = "hook-head";

/// Path of the file for the repository at `root`.
pub fn file(data_dir: &Path, root: &Path) -> PathBuf {
    data_dir.join(DIR).join(format!("{}.txt", repo_id(root)))
}

/// The commit judged last for the repository at `root`; `None` when none
/// was, or the file cannot be read.
pub fn load(data_dir: &Path, root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file(data_dir, root)).ok()?;
    let commit = text.trim();
    (!commit.is_empty()).then(|| commit.to_string())
}

/// Keep `commit` as the one judged last for the repository at `root`.
/// Creates the folder when it is missing, and writes through a draft, so a
/// reader never sees half a file.
pub fn save(data_dir: &Path, root: &Path, commit: &str) -> Result<()> {
    let path = file(data_dir, root);
    let dir = data_dir.join(DIR);
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let draft = path.with_extension("tmp");
    std::fs::write(&draft, format!("{}\n", commit.trim())).map_err(|e| Error::io(&draft, e))?;
    std::fs::rename(&draft, &path).map_err(|e| Error::io(&path, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder under the system's temporary folder, removed when the
    /// test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("codewiki-hook-head-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_commit_judged_last_is_kept_for_each_repository() {
        let scratch = Scratch::new("kept");
        let data = scratch.0.join("data");
        let (one, two) = (scratch.0.join("one"), scratch.0.join("two"));
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&two).unwrap();

        // Nothing was judged yet, and the data folder need not exist.
        assert_eq!(load(&data, &one), None);
        save(&data, &one, "aaaa1111").unwrap();
        assert_eq!(load(&data, &one).as_deref(), Some("aaaa1111"));
        assert_eq!(load(&data, &two), None);
        save(&data, &two, "bbbb2222\n").unwrap();
        // A later commit takes the place of the earlier one.
        save(&data, &one, "cccc3333").unwrap();
        assert_eq!(load(&data, &one).as_deref(), Some("cccc3333"));
        assert_eq!(load(&data, &two).as_deref(), Some("bbbb2222"));

        // In the data folder, one file for each, and no draft left.
        let mut names: Vec<String> = std::fs::read_dir(data.join(DIR))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.iter().all(|name| name.ends_with(".txt")), "{names:?}");
        assert!(names[0].starts_with("one-") && names[1].starts_with("two-"));
        // Nothing was written in the repositories.
        assert_eq!(std::fs::read_dir(&one).unwrap().count(), 0);
    }

    #[test]
    fn a_file_that_says_nothing_is_no_commit() {
        let scratch = Scratch::new("empty");
        let data = scratch.0.join("data");
        let repo = scratch.0.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        save(&data, &repo, "abc").unwrap();
        std::fs::write(file(&data, &repo), " \n").unwrap();
        assert_eq!(load(&data, &repo), None);
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_error() {
        let scratch = Scratch::new("blocked");
        // A file where the data folder should be.
        let data = scratch.0.join("data");
        std::fs::write(&data, "not a folder").unwrap();
        assert!(save(&data, &scratch.0, "abc").is_err());
        assert_eq!(load(&data, &scratch.0), None);
    }
}
