//! The tools that tell what to know before changing code.

use cl_client::encode;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{ErrorData as McpError, tool, tool_router};
use serde_json::{Value, json};

use crate::bridge::{Bridge, pretty, text};
use crate::format::features_line;
use crate::params::{
    AnswerParams, ChangeParams, ContextParams, FileParams, PathParams, RepoParam, SearchParams,
    SymbolParams,
};

#[tool_router(router = code_tools, vis = "pub(crate)")]
impl Bridge {
    #[tool(
        description = "Start here. Returns the wiki home note for the repository (architecture flows, crates, reading paths) plus index status. Use before exploring an unfamiliar codebase."
    )]
    pub(crate) async fn get_overview(
        &self,
        Parameters(p): Parameters<RepoParam>,
    ) -> Result<CallToolResult, McpError> {
        let overview = self
            .call(p.repo, |b, id| b.get(&format!("/v1/repos/{id}/overview")))
            .await?;
        let status = &overview["status"];
        let home = overview["home"].as_str().unwrap_or("");
        let body = if home.is_empty() {
            "The wiki has not been generated yet. Call `sync_wiki` first.".to_string()
        } else {
            home.to_string()
        };
        let features = features_line(&overview);
        text(format!(
            "{body}\n\n---\n{features}Indexed: {} files, {} symbols, {} notes. Pending proposals: {}. Stale: {}.",
            status["files"],
            status["symbols"],
            status["notes"],
            status["pending_proposals"],
            status["stale"]
        ))
    }

    #[tool(
        description = "What to know before touching a file or symbol: its symbols or members, what it depends on, what uses it, and which wiki notes describe it. `target` is a repo-relative file path or a symbol name."
    )]
    pub(crate) async fn get_context(
        &self,
        Parameters(p): Parameters<ContextParams>,
    ) -> Result<CallToolResult, McpError> {
        let target = p.target;
        pretty(
            &self
                .call(p.repo, move |b, id| {
                    b.get(&format!(
                        "/v1/repos/{id}/context?target={}",
                        encode(&target)
                    ))
                })
                .await?,
        )
    }

    #[tool(
        description = "Definition, signature, documentation, members, dependencies and users of one symbol, by bare or qualified name."
    )]
    pub(crate) async fn get_symbol(
        &self,
        Parameters(p): Parameters<SymbolParams>,
    ) -> Result<CallToolResult, McpError> {
        let name = p.name;
        pretty(
            &self
                .call(p.repo, move |b, id| {
                    b.get(&format!("/v1/repos/{id}/symbol?name={}", encode(&name)))
                })
                .await?,
        )
    }

    #[tool(
        description = "Full-text search across wiki notes, symbols and file paths. Returns ranked hits with snippets. Use `kind` to restrict to `note`, `symbol` or `file`."
    )]
    pub(crate) async fn search_codebase(
        &self,
        Parameters(p): Parameters<SearchParams>,
    ) -> Result<CallToolResult, McpError> {
        let limit = p.limit.unwrap_or(10).clamp(1, 50);
        let mut uri = format!("search?q={}&limit={limit}", encode(&p.query));
        if let Some(kind) = p.kind.filter(|k| !k.is_empty()) {
            uri.push_str(&format!("&kind={}", encode(&kind)));
        }
        pretty(
            &self
                .call(p.repo, move |b, id| b.get(&format!("/v1/repos/{id}/{uri}")))
                .await?,
        )
    }

    #[tool(
        description = "Answer a question about the codebase from the wiki: returns the best-matching notes' summaries with their sources. Follow up with `read_note` or `get_context` for detail."
    )]
    pub(crate) async fn get_answer(
        &self,
        Parameters(p): Parameters<AnswerParams>,
    ) -> Result<CallToolResult, McpError> {
        let question = p.question;
        let answer = self
            .call(p.repo, move |b, id| {
                b.post(
                    &format!("/v1/repos/{id}/ask"),
                    &json!({ "question": question }),
                )
            })
            .await?;
        let mut body = answer["answer"].as_str().unwrap_or("").to_string();
        body.push_str("\n\nSources:\n");
        for hit in answer["sources"].as_array().into_iter().flatten() {
            body.push_str(&format!(
                "- [{}] {}\n",
                hit["kind"].as_str().unwrap_or(""),
                hit["key"].as_str().unwrap_or("")
            ));
        }
        text(body)
    }

    #[tool(
        description = "Shortest dependency chain from one symbol to another (calls, type references, trait implementations). Empty when `from` does not depend on `to`."
    )]
    pub(crate) async fn get_dependency_path(
        &self,
        Parameters(p): Parameters<PathParams>,
    ) -> Result<CallToolResult, McpError> {
        let (from, to) = (p.from, p.to);
        let chain = self
            .call(p.repo, move |b, id| {
                b.get(&format!(
                    "/v1/repos/{id}/path?from={}&to={}",
                    encode(&from),
                    encode(&to)
                ))
            })
            .await?;
        let steps: Vec<&str> = chain
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if steps.is_empty() {
            text("No dependency path found.")
        } else {
            text(steps.join("\n  -> "))
        }
    }

    #[tool(
        description = "The repository's architecture notes in full: crate dependency flow and startup call sequences, with Mermaid diagrams."
    )]
    pub(crate) async fn get_architecture(
        &self,
        Parameters(p): Parameters<RepoParam>,
    ) -> Result<CallToolResult, McpError> {
        let notes = self
            .call(p.repo, |b, id| {
                let list = b.get(&format!("/v1/repos/{id}/notes"))?;
                let mut out = Vec::new();
                for note in list
                    .as_array()
                    .into_iter()
                    .flatten()
                    // A note whose file is gone is still listed until the
                    // next sync; reading it fails, and the others are whole.
                    .filter(|n| n["kind"] == "flow" && n["state"] != "missing")
                    .take(6)
                {
                    let path = note["path"].as_str().unwrap_or("");
                    let content = b.get(&format!("/v1/repos/{id}/note?path={}", encode(path)))?;
                    out.push(content["text"].clone());
                }
                Ok(Value::Array(out))
            })
            .await?;
        let texts: Vec<&str> = notes
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if texts.is_empty() {
            text("No architecture notes yet. Call `sync_wiki` to generate the wiki.")
        } else {
            text(texts.join("\n\n---\n\n"))
        }
    }

    #[tool(
        description = "Risk of changing one file, 0 to 100, with the reasons: how many files depend on it, how often it changes, whether one author holds the knowledge, and which files usually change with it. Call before editing a file you do not know."
    )]
    pub(crate) async fn get_risk(
        &self,
        Parameters(p): Parameters<FileParams>,
    ) -> Result<CallToolResult, McpError> {
        let path = p.path;
        let risk = self
            .call(p.repo, move |b, id| {
                b.get(&format!("/v1/repos/{id}/risk?path={}", encode(&path)))
            })
            .await?;
        let mut body = format!(
            "{} — risk {} ({}/100)\n",
            risk["path"].as_str().unwrap_or(""),
            risk["level"].as_str().unwrap_or(""),
            risk["score"]
        );
        for reason in risk["reasons"].as_array().into_iter().flatten() {
            body.push_str(&format!("- {}\n", reason.as_str().unwrap_or("")));
        }
        text(body)
    }

    #[tool(
        description = "Risk of a set of changed files taken together. With no `files`, uses the uncommitted changes in the working tree. Reports the riskiest files, files that usually change with them but are missing from the change, and files outside the change that depend on it. Call before finishing a change."
    )]
    pub(crate) async fn get_change_risk(
        &self,
        Parameters(p): Parameters<ChangeParams>,
    ) -> Result<CallToolResult, McpError> {
        let files = p.files.unwrap_or_default();
        let risk = self
            .call(p.repo, move |b, id| {
                b.post(
                    &format!("/v1/repos/{id}/change-risk"),
                    &json!({ "files": files }),
                )
            })
            .await?;
        let mut body = format!(
            "Change risk {} ({}/100)\n",
            risk["level"].as_str().unwrap_or(""),
            risk["score"]
        );
        for file in risk["files"].as_array().into_iter().flatten().take(10) {
            body.push_str(&format!(
                "\n{} — {}/100\n",
                file["path"].as_str().unwrap_or(""),
                file["score"]
            ));
            for reason in file["reasons"].as_array().into_iter().flatten() {
                body.push_str(&format!("  - {}\n", reason.as_str().unwrap_or("")));
            }
        }
        let missing: Vec<String> = risk["missing_partners"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| {
                format!(
                    "- {} (changed together {} times)",
                    p["path"].as_str().unwrap_or(""),
                    p["together"]
                )
            })
            .collect();
        if !missing.is_empty() {
            body.push_str(&format!(
                "\nUsually changed together but not in this change:\n{}\n",
                missing.join("\n")
            ));
        }
        let affected: Vec<&str> = risk["affected"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !affected.is_empty() {
            body.push_str(&format!(
                "\n{} files outside the change depend on it:\n",
                affected.len()
            ));
            for path in affected.iter().take(25) {
                body.push_str(&format!("- {path}\n"));
            }
        }
        text(body)
    }

    #[tool(
        description = "Files affected if a file changes its behavior: direct dependents, then those reached through further hops."
    )]
    pub(crate) async fn get_blast_radius(
        &self,
        Parameters(p): Parameters<FileParams>,
    ) -> Result<CallToolResult, McpError> {
        let path = p.path;
        pretty(
            &self
                .call(p.repo, move |b, id| {
                    b.get(&format!(
                        "/v1/repos/{id}/blast-radius?path={}",
                        encode(&path)
                    ))
                })
                .await?,
        )
    }
}
