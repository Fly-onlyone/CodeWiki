//! The tools that read the wiki and keep it, and the ones an agent explains notes with.

use cw_client::encode;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{ErrorData as McpError, tool, tool_router};
use serde_json::json;

use crate::bridge::{Bridge, text};
use crate::format::{brief_text, note_text, outcome_text, sync_text, waiting_text};
use crate::params::{BriefParams, NoteParams, RepoParam, SubmitParams, WaitingParams};

/// Whether a call failed because the wiki has no note of the name given.
pub(crate) fn is_no_such_note(error: &McpError) -> bool {
    error.message.contains("not found: note '")
}

/// What an agent is told of a note that is not in the wiki. It is no
/// failure of the agent's: a sync removes a note when what it describes is
/// gone from the repository, and a list of waiting notes may be older than
/// that sync.
pub(crate) fn no_such_note(note: &str) -> String {
    format!(
        "No such note: {note}. A sync removes a note when what it describes is gone from the repository. Skip it and go on."
    )
}

#[tool_router(router = notes_tools, vis = "pub(crate)")]
impl Bridge {
    #[tool(
        description = "Read one wiki note, by note name or vault path: what the thing is for, where its source is, what each of its items does, its gotchas and what it depends on. While `How it works` is only the walk-through of calls that CodeWiki makes by rule, it is left out, since the code shows it; pass `full: true` to get it too. Once an agent explained that section, it is always included."
    )]
    pub(crate) async fn read_note(
        &self,
        Parameters(p): Parameters<NoteParams>,
    ) -> Result<CallToolResult, McpError> {
        let note = p.note;
        // The backend cuts the note: one rule for every client that asks.
        let view = if p.full.unwrap_or(false) {
            ""
        } else {
            "&view=agent"
        };
        let content = self
            .call(p.repo, move |b, id| {
                b.get(&format!("/v1/repos/{id}/note?path={}{view}", encode(&note)))
            })
            .await?;
        text(note_text(&content))
    }

    #[tool(
        description = "Re-index the repository and bring the wiki up to date with the working tree. Notes a human edited are never overwritten; changes to them are queued as proposals for review in the CodeWiki app."
    )]
    pub(crate) async fn sync_wiki(
        &self,
        Parameters(p): Parameters<RepoParam>,
    ) -> Result<CallToolResult, McpError> {
        let report = self
            .call(p.repo, |b, id| {
                b.post(&format!("/v1/repos/{id}/update"), &json!({}))
            })
            .await?;
        text(sync_text(&report))
    }

    #[tool(
        description = "List the wiki notes that wait for you to explain them. CodeWiki writes each note's facts from the code; what the thing is for and how it works is yours to write. Notes whose explanation may be behind the code come first, then notes never explained. Narrow the list with `folder` or `files`. Pass `claim: true` when you will write the listed notes now: they are kept for you for 30 minutes and other agents get other notes. Then call get_note_brief for a note."
    )]
    pub(crate) async fn list_waiting_notes(
        &self,
        Parameters(p): Parameters<WaitingParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut query: Vec<String> = Vec::new();
        if let Some(folder) = p.folder.as_deref().filter(|f| !f.trim().is_empty()) {
            query.push(format!("folder={}", encode(folder)));
        }
        let files = p.files.unwrap_or_default().join(",");
        if !files.is_empty() {
            query.push(format!("files={}", encode(&files)));
        }
        if let Some(limit) = p.limit {
            query.push(format!("limit={limit}"));
        }
        let claim = p.claim == Some(true);
        let listing = claim.then(|| self.claims.next());
        if let Some(agent) = &listing {
            query.push(format!("agent={}", encode(agent)));
        }
        let claims = self.claims.clone();
        let queue = self
            .call(p.repo, move |b, id| {
                let queue = b.get(&format!("/v1/repos/{id}/explanations?{}", query.join("&")))?;
                if let Some(agent) = &listing {
                    claims.hold(id, agent, &queue);
                }
                Ok(queue)
            })
            .await?;
        text(waiting_text(&queue, claim))
    }

    #[tool(
        description = "Get what you need to explain one wiki note: the note as it is, which sections are yours to write, the source files to read first, and the limits. Read every listed file before you write, then call submit_note with the `base` value from this brief."
    )]
    pub(crate) async fn get_note_brief(
        &self,
        Parameters(p): Parameters<BriefParams>,
    ) -> Result<CallToolResult, McpError> {
        let (note, named) = (p.note.clone(), p.note);
        let brief = self
            .call(p.repo, move |b, id| {
                b.get(&format!(
                    "/v1/repos/{id}/explanation?path={}",
                    encode(&note)
                ))
            })
            .await;
        match brief {
            Err(error) if is_no_such_note(&error) => text(no_such_note(&named)),
            brief => text(brief_text(&brief?)),
        }
    }

    #[tool(
        description = "Send the sections you wrote for one wiki note, with pictures where one explains more than text. Send only your sections; CodeWiki puts them into the note and keeps its facts. The answer is `saved`, or a list of faults to fix and send again, or a request to read the brief again. A note its owner edited is not written: your text is queued for the owner to review."
    )]
    pub(crate) async fn submit_note(
        &self,
        Parameters(p): Parameters<SubmitParams>,
    ) -> Result<CallToolResult, McpError> {
        let (note, named) = (p.note.clone(), p.note);
        let body = json!({
            "base": p.base,
            "sections": p
                .sections
                .iter()
                .map(|s| json!({ "heading": s.heading, "text": s.text }))
                .collect::<Vec<_>>(),
            "pictures": p
                .pictures
                .unwrap_or_default()
                .iter()
                .map(|x| json!({ "section": x.section, "source": x.source }))
                .collect::<Vec<_>>(),
            "read": p.read.unwrap_or_default(),
            "model": p.model,
        });
        let claims = self.claims.clone();
        let outcome = self
            .call(p.repo, move |b, id| {
                // The id the note was listed under, so that the backend
                // renews that listing's other notes.
                let agent = claims.agent_for(id, &note);
                let outcome = b.put(
                    &format!(
                        "/v1/repos/{id}/explanation?path={}&agent={}",
                        encode(&note),
                        encode(&agent)
                    ),
                    &body,
                )?;
                claims.settle(id, &note, &outcome);
                Ok(outcome)
            })
            .await;
        match outcome {
            Err(error) if is_no_such_note(&error) => text(no_such_note(&named)),
            outcome => text(outcome_text(&outcome?)),
        }
    }
}
