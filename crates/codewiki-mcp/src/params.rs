//! The arguments of the tools. Their field names and doc comments are the JSON schema an agent reads.

use rmcp::schemars;
use serde::Deserialize;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct RepoParam {
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct CloseParam {
    /// The project to remove from CodeWiki's list: its id, its name or its folder path. Required: without it the tool refuses, because the folder the agent runs in would be added again by the agent's next call.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct ContextParams {
    /// A repo-relative file path (`src/lib.rs`) or a symbol name (`Parser` or `my_crate::Parser`).
    pub(crate) target: String,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct SymbolParams {
    /// Bare or qualified symbol name.
    pub(crate) name: String,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct SearchParams {
    /// Words to search for.
    pub(crate) query: String,
    /// Restrict results to `note`, `symbol` or `file`.
    #[serde(default)]
    pub(crate) kind: Option<String>,
    /// Maximum results, 1 to 50. Defaults to 10.
    #[serde(default)]
    pub(crate) limit: Option<u32>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct AnswerParams {
    /// A question about the codebase in plain language.
    pub(crate) question: String,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct PathParams {
    /// Symbol the chain starts at.
    pub(crate) from: String,
    /// Symbol the chain should reach.
    pub(crate) to: String,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct NoteParams {
    /// Note name (`Scan Module`) or vault path (`01-Core/cw-parse/Scan Module.md`).
    pub(crate) note: String,
    /// Also return a `How it works` that is only the rule-made walk-through
    /// of which function calls which. Left out by default: the code shows it.
    #[serde(default)]
    pub(crate) full: Option<bool>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct FileParams {
    /// Repo-relative file path, for example `src/lib.rs`.
    pub(crate) path: String,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct ChangeParams {
    /// Repo-relative paths of the changed files. Omit to use the working tree's uncommitted changes.
    #[serde(default)]
    pub(crate) files: Option<Vec<String>>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct CoverageParams {
    /// Path of an LCOV or Cobertura report inside the repository, for example `lcov.info`. Omit to use the last imported report.
    #[serde(default)]
    pub(crate) report: Option<String>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct SecurityParams {
    /// Lowest level to return: `note`, `warning` or `error`. Defaults to `note`.
    #[serde(default)]
    pub(crate) level: Option<String>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct PlanParams {
    /// Maximum suggestions, 1 to 50. Defaults to 10.
    #[serde(default)]
    pub(crate) limit: Option<u32>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct ContractsParams {
    /// Set to true to match the contracts of every registered repository against each other. Defaults to false: the contracts of one repository.
    #[serde(default)]
    pub(crate) workspace: Option<bool>,
    /// Repository root path. Defaults to the directory the agent runs in. Ignored when `workspace` is true.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct WaitingParams {
    /// Only notes in this folder of the wiki, for example `01-Core/cw-parse`.
    #[serde(default)]
    pub(crate) folder: Option<String>,
    /// Only notes about one of these repo-relative files, for example the files you just changed.
    #[serde(default)]
    pub(crate) files: Option<Vec<String>>,
    /// How many notes to list, 1 to 20. Defaults to 5.
    #[serde(default)]
    pub(crate) limit: Option<u32>,
    /// True when you will write the listed notes now: they are kept for you for 30 minutes and other agents get other notes; submitting one frees it.
    #[serde(default)]
    pub(crate) claim: Option<bool>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct BriefParams {
    /// Note name (`Scan Module`) or vault path (`01-Core/cw-parse/Scan Module.md`).
    pub(crate) note: String,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct WrittenSection {
    /// One of the headings the brief lists under "Your sections", exactly as written there.
    pub(crate) heading: String,
    /// The section's text in Markdown, without its heading. Prose, lists and `###` headings; no `#` or `##` heading.
    pub(crate) text: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct WrittenPicture {
    /// Heading of the section the picture stands in. One of your sections that the note has.
    pub(crate) section: String,
    /// The picture as a short program: `root = Picture([...])` with a `Flow` of `Step`s and `Callout`s. The brief lists the components and the limits.
    pub(crate) source: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct SubmitParams {
    /// Note name or vault path, as in the brief.
    pub(crate) note: String,
    /// The `base` value of the brief you wrote from.
    pub(crate) base: String,
    /// The sections you wrote. A section you leave out stays as it is.
    pub(crate) sections: Vec<WrittenSection>,
    /// At most one picture for a section, and only where a picture explains more than the text. A section sent without a picture loses the one it had.
    #[serde(default)]
    pub(crate) pictures: Option<Vec<WrittenPicture>>,
    /// Repo-relative files you read beside the note's sources. A later change to one of them marks the explanation as behind.
    #[serde(default)]
    pub(crate) read: Option<Vec<String>>,
    /// Your name as an agent, for example `claude-code`. Shown with the note.
    #[serde(default)]
    pub(crate) model: Option<String>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct ProposalsParams {
    /// A proposal's id from the list. Without it, the pending proposals are listed.
    #[serde(default)]
    pub(crate) id: Option<String>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct DecideParams {
    /// The proposal's id, from get_proposals.
    pub(crate) id: String,
    /// `approve` or `hold`.
    pub(crate) decision: String,
    /// Why, in one line the user will read. Required for `hold`; optional for `approve`.
    #[serde(default)]
    pub(crate) reason: Option<String>,
    /// Your own model id, for example `claude-sonnet-5-5`, or the model name Codex runs. Recorded with the decision as `auto review (<model id>)`.
    pub(crate) model: String,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}
