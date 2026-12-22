//! What the vault records of the files a note is written from.

use std::collections::HashMap;
use std::path::Path;

use cw_core::{sha256_hex, source_hash};
use cw_vault::SourceRef;

/// The bytes of the repository file `path`; nothing for a file that is gone
/// or leaves the repository.
fn file_bytes(root: &Path, path: &str) -> Option<Vec<u8>> {
    let inside = !path.is_empty()
        && !path.contains(':')
        && !path.starts_with(['/', '\\'])
        && path.split(['/', '\\']).all(|part| part != "..");
    if !inside {
        return None;
    }
    std::fs::read(root.join(path)).ok()
}

/// The files an explanation was written from that read otherwise now, as
/// one line of [`NoteEntry::behind`] each. `known` holds the hashes a scan
/// just made; a file it lacks is hashed from disk. A sync and a submission
/// both decide by this, so that the queue, the counts and the next sync
/// agree.
pub(crate) fn changed_sources(
    root: &Path,
    sources: &mut [SourceRef],
    known: &HashMap<&str, &str>,
) -> Vec<String> {
    let mut behind: Vec<String> = Vec::new();
    for source in sources {
        let now = known
            .get(source.path.as_str())
            .map(|hash| hash.to_string())
            .or_else(|| file_hash(root, &source.path));
        match now {
            Some(hash) if hash == source.hash => {}
            // A scan records no hash for a file too large to read; such a
            // file holds as long as it exists.
            Some(_) if source.hash.is_empty() => {}
            // Recorded from the file's raw bytes, which it still has. Those
            // bytes differ in a checkout with other line endings, where the
            // record would hold no longer: it takes the hash every checkout
            // makes.
            // A scan that read no hash for a file too large gives none.
            Some(hash) if hash_holds(root, &source.path, &source.hash) => {
                if !hash.is_empty() {
                    source.hash = hash;
                }
            }
            Some(_) => behind.push(format!("{}{CHANGED}", source.path)),
            None => behind.push(format!("{}{GONE}", source.path)),
        }
    }
    behind
}

/// How a line of [`NoteEntry::behind`] ends that names a file that reads
/// otherwise.
pub(crate) const CHANGED: &str = " changed";
/// How a line of [`NoteEntry::behind`] ends that names a file that is gone.
pub(crate) const GONE: &str = " is gone";

/// The hash of the repository file `path` as it is now, made as a scan
/// makes it; nothing for a file that is gone or leaves the repository.
pub(crate) fn file_hash(root: &Path, path: &str) -> Option<String> {
    file_bytes(root, path).map(|bytes| source_hash(&bytes))
}

/// Whether the repository file `path` is as it was when the vault recorded
/// `hash` for it. A hash recorded before a scan read CRLF as LF is of the
/// file's raw bytes: it holds while those bytes stay the same, or every
/// file with CRLF line endings would read as changed.
pub(crate) fn hash_holds(root: &Path, path: &str, hash: &str) -> bool {
    file_bytes(root, path)
        .is_some_and(|bytes| source_hash(&bytes) == hash || sha256_hex(&bytes) == hash)
}
