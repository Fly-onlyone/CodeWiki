//! The arguments of the tools. Their field names and doc comments are the JSON schema an agent reads.

use rmcp::schemars;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct RepoParam {
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct CloseParam {
    /// The project to remove from CodeLore's list: its id, its name or its folder path. Required: without it the tool refuses, because the folder the agent runs in would be added again by the agent's next call.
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
    /// Note name (`Scan Module`) or vault path (`01-Core/cl-parse/Scan Module.md`).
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
    /// Only notes in this folder of the wiki, for example `01-Core/cl-parse`.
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
    /// Note name (`Scan Module`) or vault path (`01-Core/cl-parse/Scan Module.md`).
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

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct FeatureBriefParams {
    /// A folder of the wiki, for example `01-Core/project`: the answer is then its notes, each with its path and what it is for. Without it the answer is the whole brief.
    #[serde(default)]
    pub(crate) folder: Option<String>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub(crate) struct ProjectText {
    /// What the software is called, as its users say it.
    pub(crate) name: String,
    /// What it is, in one sentence without words of the code.
    pub(crate) says: String,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub(crate) struct PartText {
    /// What the part is, in plain words and Title Case: `The Commit Window`.
    pub(crate) name: String,
    /// What it does, in one sentence without words of the code.
    pub(crate) says: String,
    /// The notes of the part: folders of the wiki (`01-Core/git_ui`), notes (`01-Core/git/Repository.md`) or starts of a path (`01-Core/project/Git*`). The longest member that fits a note wins, so a note is in one place.
    pub(crate) members: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub(crate) struct StepText {
    /// What happens, in one plain sentence: `Only the chosen lines go to Git.`
    pub(crate) does: String,
    /// Path of the note about the code that does it, from the brief of its folder.
    pub(crate) note: String,
    /// What that code adds, in one sentence. May be left out.
    #[serde(default)]
    pub(crate) says: String,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub(crate) struct StepsText {
    /// `How A Commit Happens`.
    pub(crate) title: String,
    /// 2 to 8 steps, from what a person does to what happens.
    pub(crate) list: Vec<StepText>,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub(crate) struct FeatureText {
    /// What a user would call it, in plain words and Title Case: `Git`, `Search And Navigation`. Not the name of a package.
    pub(crate) name: String,
    /// One of the icon names the brief lists.
    #[serde(default)]
    pub(crate) icon: String,
    /// What it does for a user, in one sentence without words of the code.
    pub(crate) says: String,
    /// The notes of the feature that are in no part of it, written as in a part.
    #[serde(default)]
    pub(crate) members: Vec<String>,
    /// What the feature is made of, when it has more than a handful of notes.
    #[serde(default)]
    pub(crate) parts: Vec<PartText>,
    /// The way through the code for the most common thing a user does with it.
    #[serde(default)]
    pub(crate) steps: Option<StepsText>,
    /// Names of up to 4 other features of the list to look at next.
    #[serde(default)]
    pub(crate) close: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct SubmitFeaturesParams {
    /// The `base` value of the brief you wrote from.
    pub(crate) base: String,
    /// What the software is called and is.
    pub(crate) project: ProjectText,
    /// Every feature, the one a user meets first at the top.
    pub(crate) features: Vec<FeatureText>,
    /// What is no feature: shared parts, the build, tools of the maintainers, each written as a part with `name`, `says` and `members`. Tests, benchmarks and examples are put there without being named.
    #[serde(default)]
    pub(crate) behind: Option<Vec<PartText>>,
    /// Your name as an agent, for example `claude-code`. Kept with the list.
    #[serde(default)]
    pub(crate) model: Option<String>,
    /// Repository root path. Defaults to the directory the agent runs in.
    #[serde(default)]
    pub(crate) repo: Option<String>,
}
