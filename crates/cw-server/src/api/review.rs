//! The proposals to change a note, and their review.

use super::*;

#[derive(Serialize)]
pub(super) struct ProposalDetail {
    proposal: proposal::Proposal,
    patch: String,
    proposed: String,
    /// The pictures the note would get, for an agent's proposal.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pictures: Vec<cw_illustrate::Picture>,
}

pub(super) async fn list_proposals(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<proposal::Proposal>> {
    blocking(move || proposal::list(&Repo::open(&state, &id)?.vault())).await
}

pub(super) async fn get_proposal(
    State(state): State<AppState>,
    Path((id, pid)): Path<(String, String)>,
) -> Api<ProposalDetail> {
    blocking(move || {
        let vault = Repo::open(&state, &id)?.vault();
        Ok(ProposalDetail {
            proposal: proposal::get(&vault, &pid)?,
            patch: proposal::patch_text(&vault, &pid)?,
            proposed: proposal::proposed_text(&vault, &pid)?,
            pictures: cw_illustrate::parse_pictures(&proposal::pictures_text(&vault, &pid)?),
        })
    })
    .await
}

/// What an approval may say beside the proposal's id.
#[derive(Deserialize, Default)]
pub(super) struct ApproveBody {
    /// For a retire proposal: vault paths of the notes to keep, as history.
    /// The others are deleted.
    #[serde(default)]
    keep: Vec<String>,
}

/// The longest `by` of a reviewer's decision.
const MAX_BY_LEN: usize = 128;

/// The longest reason a reviewer gives for holding a proposal.
const MAX_HOLD_REASON_LEN: usize = 500;

/// `text` on one line: every run of blanks, newlines included, becomes one
/// space, and none is left at either end.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) async fn approve_proposal(
    State(state): State<AppState>,
    Path((id, pid)): Path<(String, String)>,
    body: Option<Json<ApproveBody>>,
) -> Api<proposal::Proposal> {
    blocking(move || {
        let body = body.map(|body| body.0).unwrap_or_default();
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let done = explanations::approve_keeping(&repo.root, &pid, &body.keep)?;
        service::index_notes(&repo.root, &mut repo.index()?)?;
        state.0.activity.notes_changed();
        Ok(done)
    })
    .await
}

pub(super) async fn reject_proposal(
    State(state): State<AppState>,
    Path((id, pid)): Path<(String, String)>,
) -> Api<proposal::Proposal> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let done = explanations::reject_by(&repo.root, &pid, None)?;
        state.0.activity.notes_changed();
        Ok(done)
    })
    .await
}

/// What a reviewing agent decides about a pending proposal.
#[derive(Deserialize)]
pub(super) struct ReviewBody {
    /// `approve` or `hold`. A reviewer never rejects.
    decision: String,
    /// Who decides, as `decided_by` names a reviewer.
    by: String,
    /// Why a person has to decide. Required for `hold`.
    #[serde(default)]
    reason: Option<String>,
}

/// A reviewer's decision about a pending proposal, the only route it uses.
/// `approve` writes the proposed text into the note and records `by` as who
/// decided; it is refused for a proposal that deletes notes, whichever client
/// asks. `hold` leaves the proposal pending for a person and records `by`
/// and `reason`; nothing is written to the notes.
pub(super) async fn review_proposal(
    State(state): State<AppState>,
    Path((id, pid)): Path<(String, String)>,
    Json(body): Json<ReviewBody>,
) -> Api<proposal::Proposal> {
    blocking(move || {
        // One line each, before the length checks: a newline in either would
        // break the line of the Review page that shows it.
        let by = one_line(&body.by);
        if by.is_empty() || by.chars().count() > MAX_BY_LEN {
            return Err(Error::invalid(format!(
                "`by` must be 1 to {MAX_BY_LEN} characters"
            )));
        }
        let hold_reason = match body.decision.as_str() {
            "approve" => None,
            "hold" => {
                let reason = one_line(body.reason.as_deref().unwrap_or(""));
                if reason.is_empty() || reason.chars().count() > MAX_HOLD_REASON_LEN {
                    return Err(Error::invalid(format!(
                        "`reason` must be 1 to {MAX_HOLD_REASON_LEN} characters"
                    )));
                }
                Some(reason)
            }
            other => {
                return Err(Error::invalid(format!(
                    "unknown decision '{other}'; a reviewer uses 'approve' or 'hold'"
                )));
            }
        };
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let done = match hold_reason {
            Some(reason) => {
                explanations::hold(&repo.root, &pid, proposal::Held::now(&by, &reason))?
            }
            None => {
                let pending = proposal::get(&repo.vault(), &pid)?;
                if pending.kind == proposal::ProposalKind::Retire {
                    return Err(Error::invalid(
                        "a reviewer cannot approve a proposal that deletes notes; hold it for a person",
                    ));
                }
                let done = explanations::approve_keeping_by(&repo.root, &pid, &[], Some(&by))?;
                service::index_notes(&repo.root, &mut repo.index()?)?;
                done
            }
        };
        state.0.activity.notes_changed();
        Ok(done)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct DecideBody {
    decision: String,
    ids: Vec<String>,
}

/// Approve or reject several proposals at once. Each gets its own result, so
/// one that cannot be decided does not stop the others.
pub(super) async fn decide_proposals(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<DecideBody>,
) -> Api<Value> {
    blocking(move || {
        let decision = match body.decision.as_str() {
            "approve" => explanations::Decision::Approve,
            "reject" => explanations::Decision::Reject,
            other => {
                return Err(Error::invalid(format!(
                    "unknown decision '{other}'; use 'approve' or 'reject'"
                )));
            }
        };
        if body.ids.is_empty() {
            return Err(Error::invalid("no proposals named"));
        }
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let results = explanations::decide_all(&repo.root, decision, &body.ids);
        if decision == explanations::Decision::Approve && results.iter().any(|r| r.ok) {
            service::index_notes(&repo.root, &mut repo.index()?)?;
        }
        Ok(json!({ "results": results }))
    })
    .await
}
