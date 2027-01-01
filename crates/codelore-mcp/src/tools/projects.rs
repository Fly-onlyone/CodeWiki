//! The tools about the project list and the repositories at large.

use cl_client::Backend;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{ErrorData as McpError, tool, tool_router};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::bridge::{Bridge, CLOSE_OFF, pretty, session_is_kept, text, visible_repos};
use crate::format::{
    close_text, field, open_text, repo_contracts_text, rows, workspace_contracts_text,
};
use crate::guard;
use crate::params::{CloseParam, ContractsParams, RepoParam};

/// Remove the project `repo` names from the list, or find that it is not
/// there. A path is looked up in the list and never registered, which is what
/// every other tool does with one. Folders `entries` keep from coding agents
/// are refused, by the folder written and by the one the list holds.
pub(crate) fn close_listed(
    backend: &Backend,
    entries: &[PathBuf],
    repo: &str,
    cwd: &Path,
) -> Result<Value, String> {
    let refusal = || json!({ "refused": cl_core::agents_off::repo_refusal() });
    let arg = guard::repo_arg(repo, cwd);
    if let guard::RepoArg::Path(path) = &arg
        && cl_core::agents_off::blocking(entries, path).is_some()
    {
        return Ok(refusal());
    }
    let listing = backend.get("/v1/repos")?;
    // A name that more than one project has is not enough to remove one.
    if let guard::RepoArg::IdOrName(word) = &arg {
        let by_id = listing
            .as_array()
            .is_some_and(|all| all.iter().any(|r| r["id"] == word.as_str()));
        let same = guard::named(&listing, word);
        if !by_id && same.len() > 1 {
            let mut text = format!(
                "Nothing was removed: {} projects are called `{word}`. Pass the id or the folder path of the one to remove:\n",
                same.len()
            );
            for entry in same {
                text.push_str(&format!(
                    "- id {}: {}\n",
                    field(entry, "id"),
                    field(entry, "path")
                ));
            }
            return Ok(json!({ "refused": text }));
        }
    }
    let found = match &arg {
        guard::RepoArg::IdOrName(word) => guard::find_repo(&listing, word),
        guard::RepoArg::Path(path) => guard::find_by_path(&listing, path),
    };
    let Some(entry) = found else {
        let shown = match &arg {
            guard::RepoArg::Path(path) => path.display().to_string(),
            guard::RepoArg::IdOrName(word) => word.clone(),
        };
        return Ok(json!({ "not_listed": shown }));
    };
    if cl_core::agents_off::blocking(entries, Path::new(field(entry, "path"))).is_some() {
        return Ok(refusal());
    }
    let id = field(entry, "id");
    backend.delete(&format!("/v1/repos/{id}"))?;
    Ok(json!({ "removed": entry }))
}

/// Fetch `uri` and drop the repositories `entries` keep from it with `hide`.
/// With an empty list the answer is returned as it is.
pub(crate) fn get_visible(
    backend: &Backend,
    entries: &[PathBuf],
    uri: &str,
    hide: fn(&mut Value, &HashSet<String>),
) -> Result<Value, String> {
    let mut view = backend.get(uri)?;
    if !entries.is_empty() {
        hide(&mut view, &visible_repos(backend, entries)?.1);
    }
    Ok(view)
}

#[tool_router(router = projects_tools, vis = "pub(crate)")]
impl Bridge {
    #[tool(
        description = "List the repositories the CodeLore backend manages, with their ids and paths."
    )]
    pub(crate) async fn list_repos(&self) -> Result<CallToolResult, McpError> {
        pretty(
            &self
                .call_global(|b, entries| visible_repos(b, entries).map(|(listing, _)| listing))
                .await?,
        )
    }

    #[tool(
        description = "Add a folder to CodeLore's project list, or find it there, and say what CodeLore knows of it: name, id, path and whether it has a wiki. Only CodeLore's own list is written, nothing in the folder. `repo` is a folder path, or the id or name of a listed project; it defaults to the directory the agent runs in. Then call `get_overview`, or `sync_wiki` to write or refresh the wiki. The user can switch it off in CodeLore's settings (\"Agents may open new projects\"): then no tool adds a folder, and this one answers only for projects already in the list. In a folder kept from coding agents every tool refuses. One exception: `open_project` with another folder in `repo` adds that folder to CodeLore's project list, when the user asks for it. Then `repo` is required, and no other tool follows."
    )]
    pub(crate) async fn open_project(
        &self,
        Parameters(p): Parameters<RepoParam>,
    ) -> Result<CallToolResult, McpError> {
        // A path that is no folder cannot be added, and the backend's fallback
        // by name would answer with another listed project of that name.
        if let Some(repo) = p.repo.as_deref().filter(|r| !r.trim().is_empty())
            && cl_core::agent_projects::open_allowed(&cl_core::paths::data_dir())
            && let Ok(cwd) = std::env::current_dir()
            && let guard::RepoArg::Path(path) = guard::repo_arg(repo, &cwd)
            && !path.is_dir()
        {
            // As the agent wrote it: made absolute, it could name a kept folder.
            return text(format!(
                "Not added: `{repo}` is not an existing folder, so there is nothing to add to CodeLore's project list."
            ));
        }
        let opened = self
            .call(p.repo, |b, id| {
                let entry = b.get(&format!("/v1/repos/{id}"))?;
                // The notes the vault lists, read from its manifest alone; a
                // backend that cannot say leaves the line out.
                let notes = b
                    .get(&format!("/v1/repos/{id}/notes"))
                    .ok()
                    .and_then(|notes| notes.as_array().map(Vec::len));
                Ok(json!({ "entry": entry, "notes": notes }))
            })
            .await?;
        text(open_text(
            &opened["entry"],
            opened["notes"].as_u64(),
            session_is_kept(),
        ))
    }

    #[tool(
        description = "Remove a project from CodeLore's project list. Nothing on disk is deleted: the folder, its wiki in `obsidian/` and the index stay, and `open_project` brings the project back. `repo` is required: the project's id, name or folder path. A path that is not in the list is reported, not added. Off unless the user turned on \"Agents may close projects\" in CodeLore's settings."
    )]
    pub(crate) async fn close_project(
        &self,
        Parameters(p): Parameters<CloseParam>,
    ) -> Result<CallToolResult, McpError> {
        if !cl_core::agent_projects::close_allowed(&cl_core::paths::data_dir()) {
            return text(CLOSE_OFF);
        }
        let Some(repo) = p.repo.filter(|r| !r.trim().is_empty()) else {
            return text(
                "Not removed: name the project in `repo` (its id, name or folder path). Without it the tool would not know which project to remove, and the folder you work in would be added again by your next CodeLore call.",
            );
        };
        let closed = self
            .call_global(move |b, entries| {
                let cwd = std::env::current_dir()
                    .map_err(|e| format!("cannot read the working directory: {e}"))?;
                close_listed(b, entries, &repo, &cwd)
            })
            .await?;
        if let Some(refusal) = closed["refused"].as_str() {
            return text(refusal);
        }
        text(close_text(&closed))
    }

    #[tool(
        description = "Every repository the backend manages at a glance: files, symbols, notes, pending proposals, whether the wiki is stale, and the top hotspots of each, plus the external packages two or more repositories use. Use to orient across several repositories."
    )]
    pub(crate) async fn get_workspace(&self) -> Result<CallToolResult, McpError> {
        let view = self
            .call_global(|b, entries| {
                get_visible(b, entries, "/v1/workspace", guard::hide_in_workspace)
            })
            .await?;
        let repos = rows(&view, "repos");
        if repos.is_empty() {
            return text("No repository is registered with the backend.");
        }
        let mut body = String::new();
        for repo in repos {
            body.push_str(&format!(
                "{} ({})\n  {}\n",
                field(repo, "name"),
                field(repo, "id"),
                field(repo, "path")
            ));
            if let Some(error) = repo["error"].as_str() {
                body.push_str(&format!("  could not be read: {error}\n"));
                continue;
            }
            body.push_str(&format!(
                "  {} files, {} symbols, {} notes, {} pending proposals, stale: {}\n",
                repo["files"],
                repo["symbols"],
                repo["notes"],
                repo["pending_proposals"],
                repo["stale"]
            ));
            for hotspot in rows(repo, "hotspots") {
                body.push_str(&format!(
                    "  hotspot {} ({} commits, {} lines)\n",
                    field(hotspot, "path"),
                    hotspot["commits"],
                    hotspot["lines"]
                ));
            }
        }
        let shared = rows(&view, "shared_dependencies");
        if !shared.is_empty() {
            body.push_str("\nExternal packages used by two or more repositories:\n");
        }
        for dep in shared {
            let users: Vec<&str> = rows(dep, "repos")
                .into_iter()
                .filter_map(Value::as_str)
                .collect();
            body.push_str(&format!(
                "  {} — {}\n",
                field(dep, "name"),
                users.join(", ")
            ));
        }
        text(body)
    }

    #[tool(
        description = "HTTP contracts found in Rust source: the endpoints a repository provides (axum `.route` calls with nesting prefixes, `#[get(\"/path\")]`-style attributes) and the URL paths its code calls, each with file and line. With `workspace: true`, matches every registered repository's calls against every repository's routes and lists calls no repository answers and routes nothing calls. Lexical: a path built at run time is not seen. Call before changing or removing an endpoint."
    )]
    pub(crate) async fn get_contracts(
        &self,
        Parameters(p): Parameters<ContractsParams>,
    ) -> Result<CallToolResult, McpError> {
        if p.workspace.unwrap_or(false) {
            let all = self
                .call_global(|b, entries| {
                    get_visible(
                        b,
                        entries,
                        "/v1/workspace/contracts",
                        guard::hide_in_contracts,
                    )
                })
                .await?;
            return text(workspace_contracts_text(&all));
        }
        let found = self
            .call(p.repo, |b, id| b.get(&format!("/v1/repos/{id}/contracts")))
            .await?;
        text(repo_contracts_text(&found))
    }
}
