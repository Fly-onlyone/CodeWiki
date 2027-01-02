//! Notes and the explanations that wait for a writer.

use super::*;

pub(super) async fn repo_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cl_wiki::query::Status> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cl_wiki::query::status(&repo.root, &repo.index()?)
    })
    .await
}

pub(super) async fn repo_overview(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cl_wiki::query::Overview> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cl_wiki::query::overview(&repo.root, &repo.index()?)
    })
    .await
}

pub(super) async fn list_notes(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cl_wiki::query::NoteInfo>> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        // Before the list is read, so that no list a client holds is older
        // than the watch on its vault: a vault written after this look moves
        // `notes_rev` at the next status, also when no status was asked yet.
        state.0.activity.look_at_vault(&id, &repo.root);
        cl_wiki::query::list_notes(&repo.root)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct NoteQuery {
    path: String,
}

/// What a read of a note asks for. A write names the note alone.
#[derive(Deserialize)]
pub(super) struct NoteReadQuery {
    path: String,
    /// `agent` for the view a coding agent gets; the whole note without it.
    /// The app saves what it read, so it must never be given less than the
    /// whole.
    #[serde(default)]
    view: Option<String>,
}

pub(super) async fn read_note(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<NoteReadQuery>,
) -> Api<cl_wiki::query::NoteContent> {
    blocking(move || {
        let view = match q.view.as_deref() {
            None => cl_wiki::query::View::Whole,
            Some("agent") => cl_wiki::query::View::Agent,
            Some(other) => {
                return Err(cl_core::Error::invalid(format!(
                    "unknown view '{other}'; the only one is 'agent'"
                )));
            }
        };
        cl_wiki::query::read_note_as(&Repo::open(&state, &id)?.root, &q.path, view)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct NoteBody {
    text: String,
}

pub(super) async fn write_note(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<NoteQuery>,
    Json(body): Json<NoteBody>,
) -> Api<Value> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        cl_wiki::query::write_note(&repo.root, &q.path, &body.text)?;
        service::index_note(&repo.root, &mut repo.index()?, &q.path)?;
        state.0.activity.notes_changed();
        Ok(json!({ "saved": q.path }))
    })
    .await
}

/// A folder of the wiki, and whether its code is behind the scenes.
#[derive(Deserialize)]
pub(super) struct PlaceBody {
    folder: String,
    behind: bool,
}

/// Keep a person's choice of which list a folder is shown in.
pub(super) async fn place_folder(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<PlaceBody>,
) -> Api<Value> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let vault = repo.root.join(cl_core::VAULT_DIR);
        cl_wiki::backstage::place(&vault, &body.folder, body.behind)?;
        state.0.activity.notes_changed();
        Ok(json!({ "folder": body.folder, "behind": body.behind }))
    })
    .await
}

/// Which waiting notes a coding agent asks for.
#[derive(Deserialize)]
pub(super) struct ExplanationsQuery {
    /// Only notes in this folder of the vault.
    #[serde(default)]
    folder: Option<String>,
    /// Only notes about one of these repository files, separated by commas.
    #[serde(default)]
    files: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
    /// Who asks. The notes listed are lent to this agent for a while, and
    /// notes other agents hold are left out.
    #[serde(default)]
    agent: Option<String>,
    /// List every waiting note, held ones marked, and lend none.
    #[serde(default)]
    all: bool,
}

/// The longest agent id accepted.
const MAX_AGENT_LEN: usize = 64;

/// The notes that wait for a coding agent to explain them.
pub(super) async fn list_explanations(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<ExplanationsQuery>,
) -> Api<explanations::Queue> {
    // The app's own list (`all`) is one call and takes no place, so it is
    // never answered as busy.
    let place = if q.all {
        None
    } else {
        Some(state.0.notes.read().await.map_err(ApiError)?)
    };
    blocking(move || {
        let _place = place;
        let agent = match q.agent.as_deref().map(str::trim) {
            None => None,
            Some(agent) if agent.is_empty() || agent.chars().count() > MAX_AGENT_LEN => {
                return Err(Error::invalid(format!(
                    "`agent` must be 1 to {MAX_AGENT_LEN} characters"
                )));
            }
            Some(agent) => Some(agent.to_string()),
        };
        if q.all && agent.is_some() {
            return Err(Error::invalid("`all` and `agent` cannot go together"));
        }
        let root = Repo::open(&state, &id)?.root;
        let mut scope = explanations::Scope {
            folder: q.folder,
            files: q
                .files
                .as_deref()
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|file| !file.is_empty())
                .map(str::to_string)
                .collect(),
            limit: q.limit,
            claimed: Vec::new(),
        };
        // List and lend under one lock, so that two agents never get the
        // same note.
        let mut claims = lock_claims(&state);
        let now = Instant::now();
        if claims.expire(now) {
            state.0.activity.notes_changed();
        }
        if q.all {
            // It lends nothing, so agents need not wait while it reads.
            let held = claims.others(&id, None);
            drop(claims);
            return explanations::every(&root, &held);
        }
        scope.claimed = claims.others(&id, agent.as_deref());
        let queue = explanations::queue(&root, &scope)?;
        if let Some(agent) = &agent {
            let listed: Vec<String> = queue.notes.iter().map(|n| n.path.clone()).collect();
            if claims.claim(&id, agent, &listed, now) {
                state.0.activity.notes_changed();
            }
        }
        Ok(queue)
    })
    .await
}

/// What a coding agent needs to explain one note.
pub(super) async fn read_explanation(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<NoteQuery>,
) -> Api<explanations::Brief> {
    let place = state.0.notes.read().await.map_err(ApiError)?;
    blocking(move || {
        let _place = place;
        explanations::brief(&Repo::open(&state, &id)?.root, &q.path)
    })
    .await
}

/// Which note an agent writes, and who it is.
#[derive(Deserialize)]
pub(super) struct WriteExplanationQuery {
    path: String,
    /// The agent that writes, so that its other claims are renewed.
    #[serde(default)]
    agent: Option<String>,
}

/// Take what a coding agent wrote for one note. Every outcome is an answer
/// with status 200, also the one that lists faults: a client keeps the body
/// of an answer and only one line of an error, and the agent must read each
/// fault to fix it.
pub(super) async fn write_explanation(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<WriteExplanationQuery>,
    Json(body): Json<explanations::Submission>,
) -> Api<explanations::Outcome> {
    let place = state.0.notes.write().await.map_err(ApiError)?;
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = place.lock(&state.0.write_lock)?;
        let mut outcome = explanations::submit(&repo.root, &q.path, &body)?;
        let indexed = if let explanations::Outcome::Saved { path, .. } = &outcome {
            repo.index()
                .and_then(|mut index| service::index_note(&repo.root, &mut index, path))
        } else {
            Ok(())
        };
        if let explanations::Outcome::Proposed {
            proposal, approved, ..
        } = &mut outcome
        {
            // Everything that waits is approved, this one included: say so,
            // so that the agent does not report a proposal that waits.
            let done = approve_everything(&state, &repo);
            *approved = done.iter().any(|done| done.id == *proposal);
        }
        // The note is written or queued whatever the index makes of it, so
        // its claim goes and `notes_rev` moves even when indexing failed.
        if let explanations::Outcome::Saved { path, .. }
        | explanations::Outcome::Proposed { path, .. } = &outcome
        {
            // The claims lock inside the write lock, as everywhere.
            let mut claims = lock_claims(&state);
            claims.release(&id, path);
            // A note an agent writes keeps its other claims alive.
            if let Some(agent) = q.agent.as_deref() {
                claims.renew(&id, agent.trim(), Instant::now());
            }
            drop(claims);
            state.0.activity.notes_changed();
        }
        indexed?;
        Ok(outcome)
    })
    .await
}
