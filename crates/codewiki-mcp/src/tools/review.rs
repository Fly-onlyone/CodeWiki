//! The tools of the agent that reviews wiki proposals.

use cw_client::encode;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{ErrorData as McpError, tool, tool_router};
use serde_json::{Value, json};

use crate::bridge::{Bridge, text};
use crate::format::{field, rows};
use crate::params::{DecideParams, ProposalsParams};

/// What `decide_proposal` answers while auto review is not on.
pub(crate) const REVIEW_OFF: &str =
    "The user decides proposals: auto review is off. Leave them for the user.";

/// What `decide_proposal` answers to an approval of a proposal that deletes
/// notes.
pub(crate) const RETIRE_HELD: &str =
    "Deleting notes always waits for the user: hold this proposal with your reason.";

/// The longest model name `decide_proposal` records.
pub(crate) const MAX_MODEL_LEN: usize = 80;

/// `text` on one line: every run of blanks, newlines included, becomes one
/// space, and none is left at either end.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The most lines of a diff that `get_proposals` shows.
pub(crate) const MAX_DIFF_LINES: usize = 400;

/// The pending proposals of a listing, in the order the backend gave.
pub(crate) fn pending_rows(listing: &Value) -> Vec<&Value> {
    listing
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["status"] == "pending")
        .collect()
}

/// What a reviewer needs to know of a hold: who held it and why.
pub(crate) fn held_text(proposal: &Value) -> Option<String> {
    let held = proposal.get("held").filter(|held| held.is_object())?;
    Some(format!(
        "held by {}: {}",
        field(held, "by"),
        field(held, "reason")
    ))
}

/// The note a proposal is about, or what a retire proposal deletes.
pub(crate) fn proposal_subject(proposal: &Value) -> String {
    match field(proposal, "note_path") {
        "" => format!("{} notes to delete", rows(proposal, "retire").len()),
        path => path.to_string(),
    }
}

/// One line for each pending proposal: those no reviewer held first, then the
/// held ones, each marked `(held: skip)` with who held it and why.
pub(crate) fn proposals_text(listing: &Value) -> String {
    let (held, open): (Vec<&Value>, Vec<&Value>) = pending_rows(listing)
        .into_iter()
        .partition(|p| held_text(p).is_some());
    let total = open.len() + held.len();
    if total == 0 {
        return "No proposal waits.\n".to_string();
    }
    let mut body = format!(
        "{total} {} wait{}:\n",
        if total == 1 { "proposal" } else { "proposals" },
        if held.is_empty() {
            String::new()
        } else {
            format!(", {} of them held for the user", held.len())
        }
    );
    for proposal in open.iter().chain(&held) {
        body.push_str(&format!(
            "{} [{}] {} - {}",
            field(proposal, "id"),
            match field(proposal, "kind") {
                "" => "sync",
                kind => kind,
            },
            proposal_subject(proposal),
            field(proposal, "reason"),
        ));
        if let Some(held) = held_text(proposal) {
            body.push_str(&format!(" (held: skip) - {held}"));
        }
        body.push('\n');
    }
    if held.is_empty() {
        body.push_str("Read one with get_proposals and its id, then call decide_proposal.\n");
    } else {
        body.push_str("Skip the held ones: a reviewer already left them for the user. Read each of the others with get_proposals and its id, then call decide_proposal.\n");
    }
    body
}

/// One proposal in full: what it is, what it would delete, and its diff.
pub(crate) fn proposal_text(id: &str, found: &Value) -> String {
    let proposal = &found["proposal"];
    let kind = match field(proposal, "kind") {
        "" => "sync",
        kind => kind,
    };
    let mut body = format!(
        "Proposal {id} ({}), kind {kind}\nNote: {}\nReason: {}\n",
        field(proposal, "status"),
        proposal_subject(proposal),
        field(proposal, "reason"),
    );
    if let Some(model) = proposal["model"].as_str() {
        body.push_str(&format!("Written by the agent {model}.\n"));
    }
    if let Some(held) = held_text(proposal) {
        body.push_str(&format!("This proposal is {held}\n"));
    }
    let retire = rows(proposal, "retire");
    if !retire.is_empty() {
        body.push_str("It would delete these notes:\n");
        for note in retire {
            let cited: Vec<&str> = rows(note, "cited")
                .into_iter()
                .filter_map(Value::as_str)
                .collect();
            body.push_str(&format!("- {}", field(note, "path")));
            if !cited.is_empty() {
                body.push_str(&format!(
                    " (names files that are gone: {})",
                    cited.join(", ")
                ));
            }
            body.push('\n');
        }
    }
    let patch = field(found, "patch");
    if !patch.trim().is_empty() {
        let lines: Vec<&str> = patch.lines().collect();
        body.push_str("Diff, the note as it is against the note as proposed:\n");
        for line in lines.iter().take(MAX_DIFF_LINES) {
            body.push_str(line);
            body.push('\n');
        }
        if lines.len() > MAX_DIFF_LINES {
            body.push_str(&format!(
                "... {} more lines\n",
                lines.len() - MAX_DIFF_LINES
            ));
        }
    }
    body
}

#[tool_router(router = review_tools, vis = "pub(crate)")]
impl Bridge {
    #[tool(
        description = "For auto review of wiki proposals: list the proposals that wait for a decision, or read one. A proposal is a change to a note its owner edited by hand. Without `id`, one line for each pending proposal: its id, its kind (`sync`, `agent` or `retire`), the note, why it was made, and `(held: skip)` with who held it and why when a reviewer already did; those held come last, and you skip them. With `id`, that proposal in full: the notes a `retire` proposal would delete, and the diff between the note as it is and the note as proposed. Read the cited source files and the current note before you decide, then call decide_proposal."
    )]
    pub(crate) async fn get_proposals(
        &self,
        Parameters(p): Parameters<ProposalsParams>,
    ) -> Result<CallToolResult, McpError> {
        let named =
            p.id.map(|id| id.trim().to_string())
                .filter(|id| !id.is_empty());
        let shown = named.clone();
        let found = self
            .call(p.repo, move |b, id| match &named {
                Some(proposal) => b.proposal(id, &encode(proposal)),
                None => b.proposals(id),
            })
            .await?;
        match shown {
            Some(id) => text(proposal_text(&id, &found)),
            None => text(proposals_text(&found)),
        }
    }

    #[tool(
        description = "For auto review of wiki proposals: decide one pending proposal. `decision` is `approve`, which writes the proposed text into the note, or `hold`, which leaves the proposal for the user and gives `reason`, one line the user reads. Never rejects. Approve only a proposal you checked against the code and the current note. Deleting notes (a `retire` proposal) always waits for the user: hold it. Works only while the user has auto review on; otherwise it answers that the user decides. `model` is your own model id (for example `claude-sonnet-5-5`, or the Codex model name); it is recorded with the decision as `auto review (<model id>)`."
    )]
    pub(crate) async fn decide_proposal(
        &self,
        Parameters(p): Parameters<DecideParams>,
    ) -> Result<CallToolResult, McpError> {
        // The switch is read at every call, so a change in the app reaches a
        // reviewer that is already running.
        if cw_core::proposal_review::load() != cw_core::proposal_review::Mode::Auto {
            return text(REVIEW_OFF);
        }
        // One line each, as the backend keeps them.
        let model: String = one_line(&p.model).chars().take(MAX_MODEL_LEN).collect();
        if model.is_empty() {
            return text("Not decided: pass your own model id in `model`.");
        }
        let by = format!("auto review ({model})");
        let reason = p
            .reason
            .map(|reason| one_line(&reason))
            .filter(|reason| !reason.is_empty());
        let proposal = p.id.trim().to_string();
        match p.decision.trim() {
            "approve" => {
                let named = proposal.clone();
                let done = self
                    .call(p.repo, move |b, id| {
                        let detail = b.proposal(id, &encode(&named))?;
                        if field(&detail["proposal"], "kind") == "retire" {
                            return Ok(json!({ "retire": true }));
                        }
                        b.review_proposal(id, &encode(&named), "approve", &by, None)
                    })
                    .await?;
                if done["retire"] == true {
                    return text(RETIRE_HELD);
                }
                text(format!(
                    "Approved proposal {proposal}: {} now has the proposed text.",
                    field(&done, "note_path")
                ))
            }
            "hold" => {
                let Some(reason) = reason else {
                    return text(
                        "Not held: say why in `reason`, one line the user will read when they decide.",
                    );
                };
                let shown = reason.clone();
                let named = proposal.clone();
                let done = self
                    .call(p.repo, move |b, id| {
                        b.review_proposal(id, &encode(&named), "hold", &by, Some(&reason))
                    })
                    .await?;
                text(format!(
                    "Held proposal {proposal} for the user ({}): {shown}",
                    field(&done, "note_path")
                ))
            }
            other => text(format!(
                "Unknown decision '{other}'. Use `approve` or `hold`; a reviewer never rejects."
            )),
        }
    }
}
