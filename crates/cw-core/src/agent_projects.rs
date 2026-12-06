//! What coding agents may do with CodeWiki's project list.
//!
//! Two switches, each one small text file in the data directory, hold it. The
//! desktop app changes them, and the MCP bridge reads them at every call, so
//! a change takes effect without restarting an agent. A missing file means the
//! default of that switch. A file that is there but cannot be read, or says
//! anything but `on` or `off`, is damaged, and means off for both: an agent
//! is never given more than the owner chose because a file went wrong.
//!
//! - **Open** (`agents-open.txt`, on by default): an agent's tool call may add
//!   a folder to the list, which the first call in a folder does, and
//!   `open_project` does on purpose. Off, the tools answer only in projects
//!   that are in the list already.
//! - **Close** (`agents-close.txt`, off by default): `close_project` may remove
//!   a project from the list.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Name of the file for the switch that lets agents open projects.
pub const OPEN_FILE: &str = "agents-open.txt";

/// Name of the file for the switch that lets agents close projects.
pub const CLOSE_FILE: &str = "agents-close.txt";

/// What a switch is when nobody chose.
pub const OPEN_DEFAULT: bool = true;

/// What a switch is when nobody chose.
pub const CLOSE_DEFAULT: bool = false;

/// Path of the file for the switch that lets agents open projects.
pub fn open_file(data_dir: &Path) -> PathBuf {
    data_dir.join(OPEN_FILE)
}

/// Path of the file for the switch that lets agents close projects.
pub fn close_file(data_dir: &Path) -> PathBuf {
    data_dir.join(CLOSE_FILE)
}

/// The switch in `file`: `default` when there is no file, `on` or `off` as
/// the file says, and off when it is there and cannot be read or understood.
fn read(file: &Path, default: bool) -> bool {
    match std::fs::read_to_string(file) {
        Ok(text) => text.trim().eq_ignore_ascii_case("on"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => default,
        Err(_) => false,
    }
}

/// Whether agents may add projects to the list.
pub fn open_allowed(data_dir: &Path) -> bool {
    read(&open_file(data_dir), OPEN_DEFAULT)
}

/// Whether agents may remove projects from the list.
pub fn close_allowed(data_dir: &Path) -> bool {
    read(&close_file(data_dir), CLOSE_DEFAULT)
}

/// Let agents add projects to the list, or stop them. Creates the data
/// directory when it is missing.
pub fn save_open(data_dir: &Path, on: bool) -> Result<()> {
    write(data_dir, OPEN_FILE, on)
}

/// Let agents remove projects from the list, or stop them. Creates the data
/// directory when it is missing.
pub fn save_close(data_dir: &Path, on: bool) -> Result<()> {
    write(data_dir, CLOSE_FILE, on)
}

/// Write the switch through a draft, so a reader never sees half a file.
fn write(data_dir: &Path, name: &str, on: bool) -> Result<()> {
    let path = data_dir.join(name);
    std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
    let draft = data_dir.join(format!("{name}.tmp"));
    std::fs::write(&draft, if on { "on\n" } else { "off\n" }).map_err(|e| Error::io(&draft, e))?;
    std::fs::rename(&draft, &path).map_err(|e| Error::io(&path, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_the_default_of_each_switch() {
        let dir = tempfile::tempdir().unwrap();
        assert!(open_allowed(dir.path()));
        assert!(!close_allowed(dir.path()));
    }

    #[test]
    fn on_and_off_are_read_whatever_the_default() {
        let dir = tempfile::tempdir().unwrap();
        for (text, expected) in [
            ("on\n", true),
            ("OFF", false),
            (" off ", false),
            ("on", true),
        ] {
            std::fs::write(open_file(dir.path()), text).unwrap();
            std::fs::write(close_file(dir.path()), text).unwrap();
            assert_eq!(open_allowed(dir.path()), expected, "{text:?}");
            assert_eq!(close_allowed(dir.path()), expected, "{text:?}");
        }
    }

    #[test]
    fn a_damaged_file_means_off_for_both_switches() {
        let dir = tempfile::tempdir().unwrap();
        for text in ["", "yes", "1", "\u{0}"] {
            std::fs::write(open_file(dir.path()), text).unwrap();
            std::fs::write(close_file(dir.path()), text).unwrap();
            assert!(!open_allowed(dir.path()), "{text:?}");
            assert!(!close_allowed(dir.path()), "{text:?}");
        }
        // Bytes that are no text cannot be read as text.
        std::fs::write(open_file(dir.path()), [0xff, 0xfe, 0xfd]).unwrap();
        assert!(!open_allowed(dir.path()));
        // A folder where the file should be cannot be read either.
        let blocked = tempfile::tempdir().unwrap();
        std::fs::create_dir(open_file(blocked.path())).unwrap();
        std::fs::create_dir(close_file(blocked.path())).unwrap();
        assert!(!open_allowed(blocked.path()));
        assert!(!close_allowed(blocked.path()));
    }

    #[test]
    fn a_saved_switch_is_read_back_and_the_other_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("not-made-yet");
        save_open(&data, false).unwrap();
        assert!(!open_allowed(&data));
        assert!(!close_file(&data).exists());
        save_close(&data, true).unwrap();
        assert!(close_allowed(&data) && !open_allowed(&data));
        save_open(&data, true).unwrap();
        save_close(&data, false).unwrap();
        assert!(open_allowed(&data) && !close_allowed(&data));
        let names = std::fs::read_dir(&data).unwrap().count();
        assert_eq!(names, 2, "no draft is left");
    }
}
