//! The list of repositories this backend manages, stored as `repos.json`.

use std::path::{Path, PathBuf};

use cl_core::paths::repo_id;
use cl_core::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoEntry {
    pub id: String,
    pub name: String,
    /// Absolute path of the repository root on the backend's machine.
    pub path: String,
    /// For a linked git worktree: the id its main checkout has or would
    /// have. A worktree is one more copy of a repository, usually made by
    /// a coding agent for one task, and not a project of its own: lists of
    /// projects leave it out, and it is forgotten once its folder is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_of: Option<String>,
}

/// The id of the main checkout `root` is a linked worktree of, if it is one.
fn main_of(root: &Path) -> Option<String> {
    cl_wiki::git::main_checkout(root).map(|main| repo_id(&main))
}

fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("repos.json")
}

pub fn load(data_dir: &Path) -> Result<Vec<RepoEntry>> {
    let path = file(data_dir);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            serde_json::from_str(&text).map_err(|e| Error::external("parsing repos.json", e))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(Error::io(path, e)),
    }
}

fn save(data_dir: &Path, repos: &[RepoEntry]) -> Result<()> {
    std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
    let text = serde_json::to_string_pretty(repos)
        .map_err(|e| Error::external("encoding repos.json", e))?;
    let path = file(data_dir);
    std::fs::write(&path, text + "\n").map_err(|e| Error::io(path, e))
}

/// The folder `path` names on this machine, in its canonical form; an error
/// when there is none. A bridge of another machine names a folder of its own.
pub fn folder(path: &str) -> Result<PathBuf> {
    let root = Path::new(path)
        .canonicalize()
        .map_err(|_| Error::invalid(format!("'{path}' is not an existing folder")))?;
    if !root.is_dir() {
        return Err(Error::invalid(format!("'{path}' is not a folder")));
    }
    Ok(root)
}

/// The registered repository at `root`, a path [`folder`] gave, if it is
/// registered.
pub fn find(data_dir: &Path, root: &Path) -> Result<Option<RepoEntry>> {
    let id = repo_id(root);
    Ok(load(data_dir)?.into_iter().find(|r| r.id == id))
}

/// Add a repository by path. Adding the same path twice returns the existing
/// entry.
pub fn add(data_dir: &Path, path: &str) -> Result<RepoEntry> {
    let root = folder(path)?;
    let mut repos = load(data_dir)?;
    let id = repo_id(&root);
    if let Some(existing) = repos.iter().find(|r| r.id == id) {
        return Ok(existing.clone());
    }
    let display = root.to_string_lossy();
    let entry = RepoEntry {
        id,
        name: root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| display.to_string()),
        // Windows canonical paths carry a `\\?\` prefix that tools reject.
        path: cl_core::paths::strip_verbatim(&root)
            .to_string_lossy()
            .into_owned(),
        worktree_of: main_of(&root),
    };
    repos.push(entry.clone());
    repos.sort_by_key(|a| a.name.to_lowercase());
    save(data_dir, &repos)?;
    Ok(entry)
}

/// Mark the entries that are linked worktrees and were registered before
/// worktrees were told apart. Asks git once for each unmarked entry whose
/// folder exists, so it runs at the backend's start, not on each listing.
pub fn mark_worktrees(data_dir: &Path) -> Result<()> {
    let mut repos = load(data_dir)?;
    let mut changed = false;
    for entry in repos.iter_mut().filter(|e| e.worktree_of.is_none()) {
        let root = Path::new(&entry.path);
        if root.is_dir()
            && let Some(main) = main_of(root)
        {
            entry.worktree_of = Some(main);
            changed = true;
        }
    }
    if changed {
        save(data_dir, &repos)?;
    }
    Ok(())
}

/// Forget every linked worktree whose folder is gone, with its index: the
/// folder of a worktree does not come back, unlike a repository on a drive
/// that is unplugged for a while. Returns the entries forgotten.
pub fn prune_worktrees(data_dir: &Path) -> Result<Vec<RepoEntry>> {
    let repos = load(data_dir)?;
    let index = data_dir.join("index");
    // The index goes first. Windows does not delete a file that is open,
    // and a job may still hold the database: such an entry stays listed,
    // so that the next call tries again and no index is left without one.
    let forgotten = |entry: &RepoEntry| {
        if entry.worktree_of.is_none() || Path::new(&entry.path).is_dir() {
            return false;
        }
        // The database and the files SQLite keeps beside it.
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(index.join(format!("{}.db{suffix}", entry.id)));
        }
        !index.join(format!("{}.db", entry.id)).exists()
    };
    let (gone, kept): (Vec<RepoEntry>, Vec<RepoEntry>) = repos.into_iter().partition(forgotten);
    if !gone.is_empty() {
        save(data_dir, &kept)?;
    }
    Ok(gone)
}

/// Forget a repository. Its vault and source are not touched.
pub fn remove(data_dir: &Path, id: &str) -> Result<()> {
    let mut repos = load(data_dir)?;
    let before = repos.len();
    repos.retain(|r| r.id != id);
    if repos.len() == before {
        return Err(Error::not_found(format!("repository '{id}'")));
    }
    save(data_dir, &repos)
}

pub fn get(data_dir: &Path, id: &str) -> Result<RepoEntry> {
    load(data_dir)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| Error::not_found(format!("repository '{id}'")))
}
