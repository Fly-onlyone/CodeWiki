//! One backend for each data directory.
//!
//! `codelore serve` holds an exclusive lock on [`FILE`] in its data directory
//! from before it binds until it ends. A second `serve` for the same directory
//! finds it held and exits at once with [`HELD_EXIT`]; its client then uses the
//! backend that holds it. Two backends on one directory would both write the
//! vaults, `repos.json` and the claims on waiting notes, each with locks of its
//! own process.
//!
//! The lock is the operating system's (`LockFileEx` on Windows, `flock`
//! elsewhere, through [`File::try_lock`]), not the file being there: it ends
//! with the process that holds it, one that crashed included, so a backend
//! that died never keeps the next one out. The file itself stays, empty.
//!
//! The holder writes its process id to [`PID_FILE`] beside it: Windows lets
//! no other process read a file locked this way (it refuses with "another
//! process has locked a portion of the file", checked 2026-12-19). A client
//! asks [`holder`] for the process it may end when that backend hung.

use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, Instant};

/// The lock file in the data directory.
pub const FILE: &str = "backend.lock";

/// The file beside [`FILE`] where the holder of the lock writes its process
/// id.
pub const PID_FILE: &str = "backend.pid";

/// The exit status of a `codelore serve` that found another backend holding
/// the lock of its data directory. A client that started it uses that one.
pub const HELD_EXIT: u8 = 3;

/// How long [`acquire`] tries again while the lock is held. A client that asks
/// [`held`] holds the lock for an instant, and Windows frees the lock of a
/// process that ended a moment after it ends. A backend that holds it longer
/// than this runs.
const GRACE: Duration = Duration::from_millis(750);

/// The lock of a data directory, held until it is dropped or the process
/// ends.
#[derive(Debug)]
pub struct Lock {
    _file: File,
}

/// Why [`acquire`] did not take the lock.
#[derive(Debug)]
pub enum Refused {
    /// Another backend holds it.
    Held,
    /// The lock file could not be made or locked.
    Failed(std::io::Error),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Held => write!(f, "another backend holds {FILE}"),
            Self::Failed(e) => write!(f, "{FILE} could not be locked: {e}"),
        }
    }
}

/// Take the lock of `data_dir`, making the folder and the file when they are
/// missing.
pub fn acquire(data_dir: &Path) -> Result<Lock, Refused> {
    acquire_within(data_dir, GRACE)
}

/// [`acquire`], trying again for `grace` while the lock is held.
pub fn acquire_within(data_dir: &Path, grace: Duration) -> Result<Lock, Refused> {
    std::fs::create_dir_all(data_dir).map_err(Refused::Failed)?;
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(data_dir.join(FILE))
        .map_err(Refused::Failed)?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => {
                // A file from a holder that ended is overwritten: the lock is
                // this process's now.
                let _ = std::fs::write(data_dir.join(PID_FILE), std::process::id().to_string());
                return Ok(Lock { _file: file });
            }
            Err(TryLockError::WouldBlock) if started.elapsed() < grace => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(TryLockError::WouldBlock) => return Err(Refused::Held),
            Err(TryLockError::Error(e)) => return Err(Refused::Failed(e)),
        }
    }
}

/// Whether a backend holds the lock of `data_dir`: `Some(true)` while one
/// runs, `Some(false)` when none does or none ever took it, `None` when it
/// cannot be told. Asking takes the lock for an instant when it is free,
/// which [`acquire`] waits out.
pub fn held(data_dir: &Path) -> Option<bool> {
    let file = match File::options()
        .read(true)
        .write(true)
        .open(data_dir.join(FILE))
    {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            Some(false)
        }
        Err(TryLockError::WouldBlock) => Some(true),
        Err(TryLockError::Error(_)) => None,
    }
}

/// The process that holds the lock of `data_dir`, as it wrote in
/// [`PID_FILE`]; `None` when no process holds it ([`held`]) or the file does
/// not name one.
pub fn holder(data_dir: &Path) -> Option<u32> {
    if held(data_dir) != Some(true) {
        return None;
    }
    std::fs::read_to_string(data_dir.join(PID_FILE))
        .ok()?
        .trim()
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_backend_holds_the_lock_until_it_lets_go() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        // Nobody ever took it: no backend runs, and asking makes no file.
        assert_eq!(held(&data), Some(false));
        assert!(!data.exists());

        let first = acquire_within(&data, Duration::ZERO).unwrap();
        assert_eq!(held(&data), Some(true));
        // A second backend is refused while the first holds it, also after
        // the grace.
        let asked = Instant::now();
        assert!(matches!(
            acquire_within(&data, Duration::from_millis(200)),
            Err(Refused::Held)
        ));
        assert!(asked.elapsed() >= Duration::from_millis(200));
        // Asking did not take it from the holder.
        assert_eq!(held(&data), Some(true));

        // The holder names itself.
        assert_eq!(holder(&data), Some(std::process::id()));

        drop(first);
        assert_eq!(held(&data), Some(false));
        // A file of a holder that is gone names nobody.
        assert_eq!(holder(&data), None);
        // Asking let it go again: the next backend takes it.
        let next = acquire_within(&data, Duration::ZERO).unwrap();
        assert_eq!(held(&data), Some(true));
        drop(next);
    }

    #[test]
    fn a_lock_freed_within_the_grace_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let first = acquire_within(dir.path(), Duration::ZERO).unwrap();
        let freer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(first);
        });
        assert!(acquire_within(dir.path(), Duration::from_secs(5)).is_ok());
        freer.join().unwrap();
    }
}
