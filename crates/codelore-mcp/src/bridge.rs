//! The bridge: its backend connection, the check that runs before every tool call, and the answers it gives to a refused one.

use cl_client::Backend;
use rmcp::ErrorData as McpError;
use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock, ErrorCode};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::claims::ClaimIds;
use crate::format::field;
use crate::guard;

#[derive(Clone, Default)]
pub(crate) struct Bridge {
    /// Connected lazily so listing tools never starts a backend.
    pub(crate) backend: Arc<Mutex<Option<Backend>>>,
    /// The agent id each note claimed through this bridge was listed under.
    pub(crate) claims: Arc<ClaimIds>,
}

/// The backend in `slot`, connecting on first use. Only a success is kept:
/// after a failed start the next tool call tries again, where a kept error
/// disabled the bridge until the agent restarted it. A kept backend that is
/// busy (its process runs and its port is open, as on a starved machine) is
/// kept, and the call waits for it: `connect` would only find it again, and
/// never starts one beside it. One that is gone is dropped, asked to stop in
/// case its process still runs, and a new one found: the app stops the
/// backend when it installs an update, and the bridge outlives that. The lock
/// is held while connecting, so two calls at once never start two backends.
pub(crate) fn connected(slot: &Mutex<Option<Backend>>) -> Result<Backend, String> {
    // Named, so that the backend can tell the app when an agent last called.
    connected_with(slot, || {
        Backend::connect().map(|backend| backend.with_client(cl_client::MCP_CLIENT))
    })
}

/// [`connected`], connecting with `connect`.
pub(crate) fn connected_with(
    slot: &Mutex<Option<Backend>>,
    connect: impl FnOnce() -> Result<Backend, String>,
) -> Result<Backend, String> {
    let mut slot = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(backend) = slot.as_ref() {
        match backend.presence() {
            cl_client::Presence::Answers => return Ok(backend.clone()),
            cl_client::Presence::Busy => {
                log::info!("the backend at {} is busy; waiting for it", backend.url());
                return Ok(backend.clone());
            }
            cl_client::Presence::Gone => {}
        }
        log::info!(
            "the backend at {} stopped answering; connecting again",
            backend.url()
        );
        if let Some(old) = slot.take().filter(|old| !old.is_remote()) {
            // Off the call: a process that still runs is waited for.
            std::thread::spawn(move || old.retire());
        }
    }
    let backend = connect()?;
    *slot = Some(backend.clone());
    Ok(backend)
}

pub(crate) fn text(body: impl Into<String>) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::success(vec![ContentBlock::text(body)]))
}

pub(crate) fn pretty(value: &Value) -> Result<CallToolResult, McpError> {
    text(serde_json::to_string_pretty(value).unwrap_or_default())
}

impl Bridge {
    /// Run blocking backend work for one tool call. Failures are returned to
    /// the agent as tool errors it can read and act on.
    ///
    /// With folders on the list, the repository the call reaches is checked
    /// once its id is known, and the call is refused when its folder is kept
    /// from coding agents or holds a kept folder. `screen` decided on a lookup
    /// of its own, or on none when the backend was not up yet, and `repo_id`
    /// falls back to a repository's name when it cannot add a path; so only
    /// the id the work is given is trusted. One listing serves the lookup of
    /// an id or name and that check.
    pub(crate) async fn call<F>(&self, repo: Option<String>, work: F) -> Result<Value, McpError>
    where
        F: FnOnce(&Backend, &str) -> Result<Value, String> + Send + 'static,
    {
        let slot = self.backend.clone();
        tokio::task::spawn_blocking(move || {
            let entries = listed_folders()?;
            let backend = connected(&slot).map_err(failed)?;
            let cwd = std::env::current_dir()
                .map_err(|e| failed(format!("cannot read the working directory: {e}")))?;
            // The backend gets what `screen` read: a registered repository's
            // id, or an absolute path against this session's folder, never a
            // word or relative path it would read against its own folder.
            let arg = repo.map(|r| guard::repo_arg(&r, &cwd));
            // The owner's switch is read at every call, so a change in the
            // app reaches a bridge that keeps running.
            let may_open = cl_core::agent_projects::open_allowed(&cl_core::paths::data_dir());
            let listing = if !entries.is_empty() {
                Some(
                    backend
                        .get("/v1/repos")
                        .map_err(|e| failed(unchecked(&e)))?,
                )
            } else if !may_open {
                Some(backend.get("/v1/repos").map_err(|e| {
                    failed(format!("CodeLore cannot read its list of projects: {e}"))
                })?)
            } else if matches!(arg, Some(guard::RepoArg::IdOrName(_))) {
                backend.get("/v1/repos").ok()
            } else {
                None
            };
            let target = match &arg {
                Some(arg) => guard::target(arg, listing.as_ref(), &cwd),
                None => guard::Target::Path(cwd),
            };
            // Before anything is added: `screen` refuses a kept folder too, but
            // it may have taken a word for a project that is gone from the
            // list by now, and the word would be a folder here.
            if let guard::Target::Path(path) = &target
                && cl_core::agents_off::blocking(&entries, path).is_some()
            {
                return Err(refused(cl_core::agents_off::repo_refusal()));
            }
            let id = match target {
                guard::Target::Id(id) => id,
                // A folder that is not a project yet stays one nobody asked
                // for: nothing is added to the list for it.
                guard::Target::Path(path) if !may_open => {
                    let listing = listing.as_ref();
                    match listing
                        .and_then(|l| guard::listed_project(l, &path))
                        .and_then(|entry| entry["id"].as_str())
                    {
                        Some(id) => id.to_string(),
                        None => {
                            // A linked worktree is a project of its own in the
                            // list, which says why it is still refused.
                            let parent = listing
                                .and_then(|l| guard::worktree_parent(l, &path))
                                .map(|entry| field(entry, "name").to_string());
                            return Err(refused(open_off(parent.as_deref())));
                        }
                    }
                }
                guard::Target::Path(path) => {
                    backend.repo_id(&path.to_string_lossy()).map_err(failed)?
                }
            };
            if !entries.is_empty() {
                let path = match listing.as_ref().and_then(|l| guard::path_of(l, &id)) {
                    Some(path) => path,
                    // Registered by this call, or since the listing.
                    None => backend
                        .get(&format!("/v1/repos/{id}"))
                        .and_then(|repo| {
                            repo["path"]
                                .as_str()
                                .map(PathBuf::from)
                                .ok_or_else(|| format!("repository {id} has no path"))
                        })
                        .map_err(|e| failed(unchecked(&e)))?,
                };
                if cl_core::agents_off::blocking(&entries, &path).is_some() {
                    return Err(refused(cl_core::agents_off::repo_refusal()));
                }
            }
            work(&backend, &id).map_err(failed)
        })
        .await
        .map_err(|e| McpError::internal_error(format!("tool task failed: {e}"), None))?
    }

    /// [`Bridge::call`] for a request that concerns no single repository.
    /// `work` gets the folders on the list, to leave out what they keep.
    pub(crate) async fn call_global<F>(&self, work: F) -> Result<Value, McpError>
    where
        F: FnOnce(&Backend, &[PathBuf]) -> Result<Value, String> + Send + 'static,
    {
        let slot = self.backend.clone();
        tokio::task::spawn_blocking(move || {
            let entries = listed_folders()?;
            let backend = connected(&slot).map_err(failed)?;
            work(&backend, &entries).map_err(failed)
        })
        .await
        .map_err(|e| McpError::internal_error(format!("tool task failed: {e}"), None))?
    }
}

/// The answer to a call that would add a project to CodeLore's list while the
/// owner has not let agents do that.
pub(crate) const OPEN_OFF: &str = "CodeLore did not use this folder: it is not in CodeLore's project list, and the setting \"Agents may open new projects\" is off, so no tool adds it. The user can open the folder in the CodeLore app, or turn that setting on (Settings, Repositories).";

/// The answer to `close_project` while the owner has not let agents remove
/// projects.
pub(crate) const CLOSE_OFF: &str = "CodeLore did not remove the project: the setting \"Agents may close projects\" is off. The user can remove a project in the CodeLore app, or turn that setting on (Settings, Repositories).";

/// [`OPEN_OFF`], with one more clause when the folder is a linked git worktree
/// of the listed project `parent`: a worktree is a project of its own.
pub(crate) fn open_off(parent: Option<&str>) -> String {
    match parent {
        Some(name) => format!(
            "{OPEN_OFF} This folder is a linked git worktree of the listed project `{name}`, and a worktree is a project of its own in the list."
        ),
        None => OPEN_OFF.to_string(),
    }
}

/// Why a call that must check the repository it reaches cannot go ahead.
pub(crate) fn unchecked(error: &str) -> String {
    format!(
        "CodeLore cannot check this repository against the folders kept from coding agents: {error}"
    )
}

/// Marks an error that is a refusal, found once the backend has answered:
/// [`answered`] gives the agent its text as a normal result.
pub(crate) const REFUSED: &str = "codelore_refused";

/// A refusal that a tool's work returns as an error, to stop it there.
pub(crate) fn refused(text: impl Into<String>) -> McpError {
    McpError::new(
        ErrorCode::INVALID_REQUEST,
        text.into(),
        Some(json!({ REFUSED: true })),
    )
}

/// A tool call's response, with a refusal made the text an agent reads, as
/// the refusals of `screen` are.
pub(crate) fn answered(
    response: Result<CallToolResponse, McpError>,
) -> Result<CallToolResponse, McpError> {
    match response {
        Err(error) if error.data.as_ref().is_some_and(|d| d[REFUSED] == true) => {
            Ok(CallToolResult::success(vec![ContentBlock::text(error.message)]).into())
        }
        other => other,
    }
}

/// The one tool that answers in a session folder kept from coding agents, and
/// only for another folder: it puts that one on CodeLore's project list and
/// reads nothing of the kept one.
const OPEN_PROJECT: &str = "open_project";

/// The working directory, and whether the folders of this session are kept
/// from coding agents by `list`, which was read from `data`. `None` when the
/// working directory cannot be read.
fn session(list: &cl_core::Result<Vec<PathBuf>>, data: &Path) -> Option<(PathBuf, guard::Verdict)> {
    let cwd = std::env::current_dir().ok()?;
    let project = std::env::var_os("CLAUDE_PROJECT_DIR").filter(|d| !d.is_empty());
    let folders = guard::session_folders(&cwd, project.as_deref().map(Path::new));
    let verdict = guard::verdict(list, &cl_core::agents_off::file(data), &folders);
    Some((cwd, verdict))
}

/// Whether CodeLore's tools are off in this session's own folders.
pub(crate) fn session_is_kept() -> bool {
    let data = cl_core::paths::data_dir();
    let list = cl_core::agents_off::load(&data);
    session(&list, &data).is_none_or(|(_, verdict)| verdict != guard::Verdict::Open)
}

impl Bridge {
    /// The refusal text when this call of `tool` may not go ahead.
    ///
    /// The list is read on every call. The session folders and a path `repo`
    /// argument are checked without a backend; only an id or name `repo`
    /// argument connects, for one `GET /v1/repos`. When that fails the
    /// session folders alone decide here, and [`Bridge::call`] checks the
    /// repository the call reaches. A session folder that is kept, or holds
    /// a kept folder, refuses with the entry's path; a `repo` argument that
    /// is or reaches such a folder refuses with no path, for that repository
    /// alone. [`OPEN_PROJECT`] is not refused for the session's folder when
    /// its `repo` names another one; without a `repo` it means the session's
    /// own, and is refused as for any kept repository.
    pub(crate) fn screen(
        &self,
        tool: &str,
        arguments: Option<&serde_json::Map<String, Value>>,
    ) -> Option<String> {
        let data = cl_core::paths::data_dir();
        let list = cl_core::agents_off::load(&data);
        if matches!(&list, Ok(entries) if entries.is_empty()) {
            return None;
        }
        let Some((cwd, verdict)) = session(&list, &data) else {
            return Some("CodeLore cannot read the working directory, so it cannot tell whether this project is kept from coding agents. CodeLore's tools are off for now.".to_string());
        };
        let kept = match verdict {
            guard::Verdict::Open => false,
            // A list that cannot be read refuses every tool.
            guard::Verdict::Refused(_) if tool == OPEN_PROJECT && list.is_ok() => true,
            guard::Verdict::Refused(text) => return Some(text),
        };
        let entries = list.ok()?;
        let repo_refusal = || cl_core::agents_off::repo_refusal().to_string();
        let Some(value) = arguments
            .and_then(|all| all.get("repo"))
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty() && !(kept && v.trim().is_empty()))
        else {
            return kept.then(repo_refusal);
        };
        let arg = guard::repo_arg(value, &cwd);
        let listing = || connected(&self.backend).and_then(|backend| backend.get("/v1/repos"));
        // In a kept folder a word is no folder below it, as it is elsewhere, so
        // the listed project of that name comes first. When the list cannot be asked,
        // `call` says so; it refuses a kept folder itself.
        if kept && let guard::RepoArg::IdOrName(name) = &arg {
            let listing = listing().ok()?;
            if let Some(path) = guard::resolve_id(&listing, name) {
                return cl_core::agents_off::blocking(&entries, &path).map(|_| repo_refusal());
            }
        }
        // As a folder, without a backend: a path as written, a word under the
        // current folder (what it means when no repository answers to it).
        let direct = guard::direct_path(&arg, &cwd);
        if cl_core::agents_off::blocking(&entries, &direct).is_some() {
            return Some(repo_refusal());
        }
        // The backend falls back to a repository's name when it cannot add a
        // path, so a missing path is looked up by its last component too.
        let name = guard::lookup_name(&arg, |path| path.is_dir())?;
        let path = guard::resolve_id(&listing().ok()?, &name)?;
        cl_core::agents_off::blocking(&entries, &path).map(|_| repo_refusal())
    }
}

/// The folders on the list. A list that cannot be read refuses the call, as
/// `screen` does: it never passes for an empty one.
pub(crate) fn listed_folders() -> Result<Vec<PathBuf>, McpError> {
    let data = cl_core::paths::data_dir();
    cl_core::agents_off::load(&data).map_err(|_| {
        refused(cl_core::agents_off::unreadable(&cl_core::agents_off::file(
            &data,
        )))
    })
}

/// The `/v1/repos` listing without the repositories whose folders `entries`
/// keep or that hold one of them, and their names.
pub(crate) fn visible_repos(
    backend: &Backend,
    entries: &[PathBuf],
) -> Result<(Value, HashSet<String>), String> {
    let mut listing = backend.get("/v1/repos")?;
    let hidden = guard::hide_repos(&mut listing, entries);
    Ok((listing, hidden))
}

/// A tool call that failed: logged, and returned to the agent as an error.
pub(crate) fn failed(message: String) -> McpError {
    log::warn!("tool call failed: {message}");
    McpError::internal_error(message, None)
}
