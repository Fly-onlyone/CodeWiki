//! What the software does: the features of a repository, for the app, and the
//! brief and the list of the agent that writes them.

use cl_wiki::features;

use super::*;

/// The features with their notes, or the packages where there is no list.
pub(super) async fn list_features(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<features::View> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        // As with the notes: no list a client holds is older than the watch.
        state.0.activity.look_at_vault(&id, &repo.root);
        features::view(&repo.root)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct FeaturesBriefQuery {
    /// Only the notes of this folder of the wiki.
    #[serde(default)]
    folder: Option<String>,
}

/// What an agent needs to write the list.
pub(super) async fn features_brief(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<FeaturesBriefQuery>,
) -> Api<features::Brief> {
    let place = state.0.notes.read().await.map_err(ApiError)?;
    blocking(move || {
        let _place = place;
        let repo = Repo::open(&state, &id)?;
        features::brief(&repo.root, &repo.index()?, q.folder.as_deref())
    })
    .await
}

/// Take the list an agent wrote. As with a note, every outcome is an answer
/// with status 200: the agent must read each fault to mend it.
pub(super) async fn write_features(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<features::Submission>,
) -> Api<features::Outcome> {
    let place = state.0.notes.write().await.map_err(ApiError)?;
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = place.lock(&state.0.write_lock)?;
        let mut outcome = features::submit(&repo.root, &body)?;
        if let features::Outcome::Proposed {
            proposal, approved, ..
        } = &mut outcome
        {
            let done = approve_everything(&state, &repo);
            *approved = done.iter().any(|done| done.id == *proposal);
        }
        let changed = matches!(
            outcome,
            features::Outcome::Saved { .. } | features::Outcome::Proposed { .. }
        );
        if changed {
            // The list is written whatever the index makes of it.
            state.0.activity.notes_changed();
            service::index_features(&repo.root, &mut repo.index()?)?;
        }
        Ok(outcome)
    })
    .await
}
