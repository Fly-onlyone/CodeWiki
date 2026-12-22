//! Repositories: the list, the update, the git hook and the workspace views.

use super::*;

/// Resolved repository: its root folder and its index.
pub(super) struct Repo {
    pub(super) root: PathBuf,
    pub(super) data_dir: PathBuf,
}

impl Repo {
    pub(super) fn open(state: &AppState, id: &str) -> Result<Self> {
        let data_dir = state.0.config.data_dir.clone();
        let entry = crate::repos::get(&data_dir, id)?;
        Ok(Self {
            root: PathBuf::from(entry.path),
            data_dir,
        })
    }

    pub(super) fn index(&self) -> Result<Index> {
        service::open_index_in(&self.data_dir, &self.root)
    }

    pub(super) fn vault(&self) -> PathBuf {
        self.root.join(VAULT_DIR)
    }
}

/// A registered repository as `GET /v1/repos` lists it. `present` is worked
/// out on each request, on this machine, where the paths are; it is never
/// written to `repos.json`.
#[derive(Serialize)]
pub(super) struct ListedRepo {
    #[serde(flatten)]
    entry: crate::repos::RepoEntry,
    /// Whether the repository's folder still exists.
    present: bool,
}

pub(super) async fn list_repos(State(state): State<AppState>) -> Api<Vec<ListedRepo>> {
    blocking(move || {
        // A worktree whose folder went is no repository any more. Only
        // when there is one to forget does this write, under the lock, and
        // only when the lock is free: bridges read this list before a call,
        // and must not wait for a sync. The next listing tries again.
        let data_dir = &state.0.config.data_dir;
        let stale = crate::repos::load(data_dir)?
            .iter()
            .any(|e| e.worktree_of.is_some() && !std::path::Path::new(&e.path).is_dir());
        let free = || match state.0.write_lock.try_lock() {
            Ok(guard) => Some(guard),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        };
        if stale && let Some(_guard) = free() {
            for entry in crate::repos::prune_worktrees(data_dir)? {
                log::info!("forgot the worktree {}: its folder is gone", entry.name);
            }
        }
        // One that could not be forgotten yet, because its index is still
        // open or the lock was held, is no repository either: it is left out
        // until it goes.
        Ok(crate::repos::load(&state.0.config.data_dir)?
            .into_iter()
            .filter(|e| e.worktree_of.is_none() || std::path::Path::new(&e.path).is_dir())
            .collect::<Vec<_>>()
            .into_iter()
            .map(|entry| ListedRepo {
                present: std::path::Path::new(&entry.path).is_dir(),
                entry,
            })
            .collect())
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct AddRepo {
    path: String,
}

pub(super) async fn add_repo(
    State(state): State<AppState>,
    Json(body): Json<AddRepo>,
) -> Api<crate::repos::RepoEntry> {
    blocking(move || {
        // The MCP bridge asks this before every tool call, to learn the id
        // of the folder it works in. A listed project is answered without
        // the write lock: behind it, every reader of the wiki waited for
        // every submitted note and every sync (issue 36). So is a folder
        // this machine does not have, which is what a bridge of another
        // machine names each time. A list that cannot be read is being
        // written just now; under the lock it is whole.
        let root = crate::repos::folder(&body.path)?;
        if let Ok(Some(entry)) = crate::repos::find(&state.0.config.data_dir, &root) {
            return Ok(entry);
        }
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        crate::repos::add(&state.0.config.data_dir, &body.path)
    })
    .await
}

pub(super) async fn get_repo(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<crate::repos::RepoEntry> {
    blocking(move || crate::repos::get(&state.0.config.data_dir, &id)).await
}

pub(super) async fn remove_repo(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Value> {
    blocking(move || {
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        crate::repos::remove(&state.0.config.data_dir, &id)?;
        Ok(json!({ "removed": id }))
    })
    .await
}

/// When the review mode is [`Mode::ApproveAll`], approve every proposal of
/// the repository that waits, retire proposals included, and index the notes
/// they wrote. The caller holds the write lock. A proposal that cannot be
/// approved stays for a person, and so does any fault: this only logs, so it
/// never fails the request that made the proposals. Returns the proposals it
/// approved, so that the answer to the request can say they are applied and
/// do not wait.
pub(super) fn approve_everything(state: &AppState, repo: &Repo) -> Vec<explanations::Decided> {
    if proposal_review::load_in(&state.0.config.data_dir) != Mode::ApproveAll {
        return Vec::new();
    }
    let results = explanations::approve_waiting(&repo.root, proposal_review::APPROVE_ALL_BY);
    for failed in results.iter().filter(|r| !r.ok) {
        log::warn!(
            "approve everything left proposal {} to a person: {}",
            failed.id,
            failed.error.as_deref().unwrap_or("it failed")
        );
    }
    let approved: Vec<explanations::Decided> = results.into_iter().filter(|r| r.ok).collect();
    if !approved.is_empty() {
        log::info!("approve everything approved {} proposals", approved.len());
        let indexed = repo
            .index()
            .and_then(|mut index| service::index_notes(&repo.root, &mut index));
        if let Err(e) = indexed {
            log::warn!("could not index the notes the approvals wrote: {e}");
        }
    }
    approved
}

/// Re-index a repository and bring its wiki up to date, holding the write
/// lock. Shared by the update route and the git webhook.
///
/// Several note writers start with a sync each. One that waited for the lock
/// while another update of the repository began and ended is answered by that
/// one: it read every file after this call was made.
pub(super) fn run_update(state: &AppState, id: &str) -> Result<cl_wiki::Report> {
    let asked = Instant::now();
    let repo = Repo::open(state, id)?;
    // Before the lock: an update that waits for another one is running too,
    // as far as whoever asked for it can tell.
    let _running = state.0.activity.begin_update(id);
    let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
    let synced = || state.0.synced.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((began, report)) = synced().get(id)
        && *began >= asked
    {
        log::info!("an update of {id} that began meanwhile answers this one");
        return Ok(report.clone());
    }
    let began = Instant::now();
    let mut report = service::update_in(&repo.data_dir, &repo.root);
    // Only after an update that succeeded, as the command line does. When it
    // failed halfway, what it queued waits for a person.
    if let Ok(report) = &mut report {
        let approved = approve_everything(state, &repo);
        // What was approved at once does not wait: the report says so.
        report.mark_approved(approved.into_iter().filter_map(|done| done.note_path));
    }
    // Still under the lock: a background embedding that stores next sees
    // that the documents changed.
    embed_job::after_update(state, &repo.root);
    // Notes may have come or gone, also when the update failed halfway.
    state.0.activity.notes_changed();
    if let Ok(report) = &report {
        synced().insert(id.to_string(), (began, report.clone()));
    }
    report
}

pub(super) async fn update_repo(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cl_wiki::Report> {
    blocking(move || run_update(&state, &id)).await
}

/// Largest webhook body accepted; GitHub caps push payloads at 25 MB.
pub(super) const WEBHOOK_BODY_LIMIT: usize = 25 * 1024 * 1024;

/// True when the request proves knowledge of the webhook secret: GitHub's
/// `X-Hub-Signature-256` (HMAC-SHA256 of the raw body, hex) or GitLab's
/// `X-Gitlab-Token` (the secret itself).
fn webhook_signed(secret: &str, headers: &HeaderMap, body: &[u8]) -> bool {
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if let Some(signature) = header("x-hub-signature-256") {
        let expected: String = hmac_sha256(secret.as_bytes(), body)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        return signature.strip_prefix("sha256=").is_some_and(|hex| {
            constant_time_eq(hex.to_ascii_lowercase().as_bytes(), expected.as_bytes())
        });
    }
    header("x-gitlab-token")
        .is_some_and(|token| constant_time_eq(token.as_bytes(), secret.as_bytes()))
}

/// Folder names a push payload may refer to: GitHub's `repository.name` and
/// `repository.full_name`, GitLab's `project.name` and
/// `project.path_with_namespace`. Namespaced names contribute their last
/// segment.
fn pushed_names(payload: &Value) -> Vec<String> {
    [
        &payload["repository"]["name"],
        &payload["repository"]["full_name"],
        &payload["project"]["name"],
        &payload["project"]["path_with_namespace"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .filter_map(|name| name.rsplit('/').next())
    .filter(|name| !name.is_empty())
    .map(str::to_lowercase)
    .collect()
}

fn hook_error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

/// Push webhook from a git host: update the wiki of the registered repository
/// whose folder is named like the pushed one. The update runs after the
/// response is sent; a host waits only a few seconds for an answer.
pub(super) async fn git_hook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(secret) = state.0.config.webhook_secret.clone() else {
        return hook_error(StatusCode::NOT_FOUND, "webhooks are not enabled");
    };
    if !webhook_signed(&secret, &headers, &body) {
        return hook_error(StatusCode::UNAUTHORIZED, "missing or invalid signature");
    }
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return hook_error(StatusCode::BAD_REQUEST, "the body is not JSON");
    };
    let names = pushed_names(&payload);
    let data_dir = state.0.config.data_dir.clone();
    let matched = tokio::task::spawn_blocking(move || {
        Ok::<_, Error>(
            crate::repos::load(&data_dir)?
                .into_iter()
                .find(|r| names.contains(&r.name.to_lowercase())),
        )
    })
    .await;
    let entry = match matched {
        Ok(Ok(Some(entry))) => entry,
        Ok(Ok(None)) => {
            return hook_error(
                StatusCode::NOT_FOUND,
                "no registered repository matches the pushed one",
            );
        }
        Ok(Err(e)) => return ApiError(e).into_response(),
        Err(e) => return ApiError(Error::external("running a request", e)).into_response(),
    };
    let id = entry.id.clone();
    // Detached on purpose: the outcome is visible in the repository's status.
    log::info!("a push to {id} starts an update");
    tokio::task::spawn_blocking(move || {
        if let Err(e) = run_update(&state, &id) {
            log::warn!("webhook update of {id} failed: {e}");
        }
    });
    (
        StatusCode::ACCEPTED,
        Json(json!({ "repo": entry.id, "status": "update started" })),
    )
        .into_response()
}

pub(super) async fn workspace_view(State(state): State<AppState>) -> Api<workspace::Workspace> {
    blocking(move || workspace::workspace(&state.0.config.data_dir)).await
}

pub(super) async fn workspace_contracts(
    State(state): State<AppState>,
) -> Api<workspace::WorkspaceContractsView> {
    blocking(move || workspace::workspace_contracts(&state.0.config.data_dir)).await
}

pub(super) async fn repo_contracts(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cl_wiki::contracts::RepoContracts> {
    blocking(move || {
        let data_dir = &state.0.config.data_dir;
        workspace::repo_contracts(data_dir, &crate::repos::get(data_dir, &id)?)
    })
    .await
}

pub(super) async fn reindex_repo(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Value> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut index = repo.index()?;
        let facts = service::reindex(&repo.root, &mut index)?;
        Ok(json!({
            "files": facts.files.len(),
            "symbols": facts.symbols.len(),
            "edges": facts.edges.len(),
            "files_with_errors": facts.files_with_errors,
        }))
    })
    .await
}
