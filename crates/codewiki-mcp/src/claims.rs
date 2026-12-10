//! The ids this bridge lists notes under, and the notes each id holds.

use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::format::{field, rows};

/// The agent ids this bridge lists notes under. Every listing that claims
/// gets an id of its own: the main agent, its background note writer and a
/// note writer launched after `/clear` all run through one bridge, and with
/// one id for all of them a second batch was handed the notes the first
/// still held. A submission sends the id its note was listed under.
#[derive(Default)]
pub(crate) struct ClaimIds {
    /// How many ids were made.
    made: AtomicU64,
    /// (repository id, note path in the vault) to the id the note was
    /// listed under.
    held: Mutex<HashMap<(String, String), String>>,
}

impl ClaimIds {
    /// A new id for one listing: `<pid>-<start nanos>-<count>`, some 50
    /// characters at the most, within the backend's 64.
    pub(crate) fn next(&self) -> String {
        let count = self.made.fetch_add(1, Ordering::Relaxed) + 1;
        format!("{}-{count}", agent_id())
    }

    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(String, String), String>> {
        self.held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Note that the notes `queue` lists in `repo` were listed under `agent`.
    pub(crate) fn hold(&self, repo: &str, agent: &str, queue: &Value) {
        let mut held = self.lock();
        for note in rows(queue, "notes") {
            let path = field(note, "path");
            if !path.is_empty() {
                held.insert((repo.to_string(), path.to_string()), agent.to_string());
            }
        }
    }

    /// The id to submit `note` under: the id of the listing that claimed it,
    /// or the bridge's own when it was not claimed through this bridge.
    pub(crate) fn agent_for(&self, repo: &str, note: &str) -> String {
        let held = self.lock();
        held_key(&held, repo, note)
            .and_then(|key| held.get(&key).cloned())
            .unwrap_or_else(|| agent_id().to_string())
    }

    /// Forget the note an answer saved or proposed: the backend freed it.
    pub(crate) fn settle(&self, repo: &str, note: &str, outcome: &Value) {
        if !matches!(field(outcome, "outcome"), "saved" | "proposed") {
            return;
        }
        let mut held = self.lock();
        held.remove(&(repo.to_string(), field(outcome, "path").to_string()));
        if let Some(key) = held_key(&held, repo, note) {
            held.remove(&key);
        }
    }
}

/// The key of the note that `note` names in `repo`, read as the backend
/// reads it: a vault path, or a note's name, which is its file name without
/// `.md` in any case.
pub(crate) fn held_key(
    held: &HashMap<(String, String), String>,
    repo: &str,
    note: &str,
) -> Option<(String, String)> {
    let exact = (repo.to_string(), note.to_string());
    if held.contains_key(&exact) {
        return Some(exact);
    }
    let wanted = note.trim_end_matches(".md").to_lowercase();
    held.keys()
        .find(|(r, path)| {
            let name = path.rsplit('/').next().unwrap_or(path);
            r == repo && name.trim_end_matches(".md").to_lowercase() == wanted
        })
        .cloned()
}

/// Names this bridge process to the backend, so it can keep notes for it. Made
/// once. A listing that claims adds a count to it ([`ClaimIds::next`]); a
/// note not claimed through this bridge is submitted under it alone.
pub(crate) fn agent_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        format!("{}-{nanos}", std::process::id())
    })
}
