//! What the backend is doing right now, for `GET /v1/status`.
//!
//! Two things a client cannot see otherwise: which wiki updates are running,
//! whoever started them (the app, an agent's bridge, a git webhook), and when
//! an agent's MCP bridge last called. Nothing here is written to disk: it
//! describes this process, and a new backend starts with none of it.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// Seconds since the Unix epoch, on this machine's clock.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

struct RunningUpdate {
    /// Tells apart two updates of one repository, one of which waits.
    key: u64,
    repo: String,
    started: u64,
}

#[derive(Default)]
pub(crate) struct Activity {
    /// When a bridge last called, in seconds since the epoch; 0 for never.
    last_bridge_call: AtomicU64,
    updates: Mutex<Vec<RunningUpdate>>,
    next_key: AtomicU64,
    /// Counts every change to a wiki's notes, which exist and which wait,
    /// whoever made it: a client that sees it move asks again.
    notes: AtomicU64,
    /// The last stamp seen of each repository's manifest file.
    vaults: Mutex<HashMap<String, Stamp>>,
}

/// What a vault's manifest file looked like when last looked at: its
/// modification time and length, or `None` when it is absent or cannot be
/// read. A vault can be written without the backend (`codewiki update` on the
/// command line, a `git pull` that brings `obsidian/`), and every change to a
/// wiki's set of notes rewrites that file, so a change of stamp tells it.
pub(crate) type Stamp = Option<(SystemTime, u64)>;

/// Marks an update as running until it is dropped, a panic included.
pub(crate) struct UpdateGuard<'a> {
    activity: &'a Activity,
    key: u64,
}

impl Drop for UpdateGuard<'_> {
    fn drop(&mut self) {
        self.activity
            .updates
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|update| update.key != self.key);
    }
}

impl Activity {
    /// Record that an agent's MCP bridge called just now.
    pub fn bridge_called(&self) {
        // Never 0, which means "never", even on a clock set to the epoch.
        self.last_bridge_call.store(now().max(1), Ordering::Relaxed);
    }

    /// Record that a wiki's notes changed: a note was added, removed,
    /// written, claimed, freed or reviewed, or an update ran.
    pub fn notes_changed(&self) {
        self.notes.fetch_add(1, Ordering::Relaxed);
    }

    /// Take the stamp of `repo`'s manifest file. The first stamp seen of a
    /// repository only starts the record. It is taken when a client reads
    /// the note list and at every status, so no list a client holds is
    /// older than the record. A later stamp that differs counts as a change to the
    /// notes, once, because the vault was written without the backend. The
    /// backend's own writes change the file too, so one of its changes can
    /// move the counter twice (here and by `notes_changed`); a client then
    /// only reads its list once more.
    pub fn vault_seen(&self, repo: &str, stamp: Stamp) {
        let previous = self
            .vaults
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(repo.to_string(), stamp);
        if previous.is_some_and(|before| before != stamp) {
            self.notes_changed();
        }
    }

    /// Look at the manifest file of the vault of `repo`, whose folder is
    /// `root`, and take its stamp (`vault_seen`). This reads the file
    /// system: call it off the async runtime.
    pub fn look_at_vault(&self, repo: &str, root: &Path) {
        let manifest = root
            .join(cw_core::VAULT_DIR)
            .join(cw_core::MANIFEST_DIR)
            .join("notes.jsonl");
        let stamp = std::fs::metadata(manifest)
            .and_then(|meta| meta.modified().map(|time| (time, meta.len())))
            .ok();
        self.vault_seen(repo, stamp);
    }

    /// Record an update of `repo` as running, from now until the guard is
    /// dropped. An update that waits for another one counts as running.
    pub fn begin_update(&self, repo: &str) -> UpdateGuard<'_> {
        let key = self.next_key.fetch_add(1, Ordering::Relaxed);
        self.updates
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(RunningUpdate {
                key,
                repo: repo.to_string(),
                started: now(),
            });
        UpdateGuard {
            activity: self,
            key,
        }
    }

    /// The body of `GET /v1/status`. `now` is this machine's clock, so that a
    /// client works with ages and its own clock does not matter.
    pub fn report(&self) -> Value {
        let updates: Vec<Value> = self
            .updates
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .map(|update| json!({ "repo": update.repo, "started": update.started }))
            .collect();
        let last_call = match self.last_bridge_call.load(Ordering::Relaxed) {
            0 => Value::Null,
            at => json!(at),
        };
        json!({
            "version": cw_core::VERSION,
            "now": now(),
            "updates": updates,
            "bridge": { "last_call": last_call },
            "notes_rev": self.notes.load(Ordering::Relaxed),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_is_running_until_its_guard_is_dropped() {
        let activity = Activity::default();
        assert_eq!(activity.report()["updates"], json!([]));

        let first = activity.begin_update("alpha");
        let second = activity.begin_update("alpha");
        let third = activity.begin_update("beta");
        let repos = |activity: &Activity| -> Vec<String> {
            activity.report()["updates"]
                .as_array()
                .unwrap()
                .iter()
                .map(|update| update["repo"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(repos(&activity), ["alpha", "alpha", "beta"]);

        // Only the one that ended goes, not the other update of the same
        // repository.
        drop(first);
        assert_eq!(repos(&activity), ["alpha", "beta"]);
        drop(third);
        drop(second);
        assert!(repos(&activity).is_empty());
    }

    fn stamp(secs: u64, length: u64) -> Stamp {
        Some((UNIX_EPOCH + std::time::Duration::from_secs(secs), length))
    }

    fn rev(activity: &Activity) -> u64 {
        activity.report()["notes_rev"].as_u64().unwrap()
    }

    #[test]
    fn the_first_stamp_of_a_vault_moves_nothing() {
        let activity = Activity::default();
        activity.vault_seen("alpha", stamp(10, 5));
        assert_eq!(rev(&activity), 0);
        let none = Activity::default();
        none.vault_seen("alpha", None);
        assert_eq!(rev(&none), 0);
    }

    #[test]
    fn a_different_stamp_moves_notes_rev_once_and_the_same_one_does_not() {
        let activity = Activity::default();
        activity.vault_seen("alpha", stamp(10, 5));
        activity.vault_seen("alpha", stamp(10, 6));
        assert_eq!(rev(&activity), 1);
        activity.vault_seen("alpha", stamp(10, 6));
        assert_eq!(rev(&activity), 1);
        activity.vault_seen("alpha", stamp(11, 6));
        assert_eq!(rev(&activity), 2);
    }

    #[test]
    fn a_manifest_that_appears_or_vanishes_moves_notes_rev() {
        let activity = Activity::default();
        activity.vault_seen("alpha", None);
        activity.vault_seen("alpha", stamp(10, 5));
        assert_eq!(rev(&activity), 1);
        activity.vault_seen("alpha", None);
        assert_eq!(rev(&activity), 2);
    }

    #[test]
    fn two_repositories_are_told_apart() {
        let activity = Activity::default();
        activity.vault_seen("alpha", stamp(10, 5));
        // The first stamp of another repository is not a change of the first.
        activity.vault_seen("beta", stamp(20, 7));
        assert_eq!(rev(&activity), 0);
        activity.vault_seen("beta", stamp(20, 8));
        assert_eq!(rev(&activity), 1);
        activity.vault_seen("alpha", stamp(10, 5));
        assert_eq!(rev(&activity), 1);
    }

    #[test]
    fn a_bridge_call_is_remembered_with_its_time() {
        let activity = Activity::default();
        assert_eq!(activity.report()["bridge"]["last_call"], Value::Null);

        activity.bridge_called();
        let report = activity.report();
        let last_call = report["bridge"]["last_call"].as_u64().unwrap();
        assert!(last_call > 0);
        assert!(last_call <= report["now"].as_u64().unwrap());
        assert_eq!(report["version"], cw_core::VERSION);
    }
}
