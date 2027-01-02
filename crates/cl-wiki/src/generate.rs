//! The generation pipeline: scan, plan, freeze names, render, lint, write.
//!
//! One function serves first-time generation, incremental updates and
//! adoption of an existing vault. Whether a note is written, proposed or left
//! alone is decided per note by [`cl_vault::lifecycle`].

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use cl_core::{Error, Result, VAULT_DIR};
use cl_index::NodeMetrics;
use cl_parse::RepoFacts;
use cl_vault::{Gone, VaultMeta};
use serde::{Deserialize, Serialize};

use crate::explanations;
use crate::features;
use crate::gone;
use crate::manifests::{NoPackageInfo, PackageInfo};
use crate::plan::{Plan, Repo, plan};
use crate::render::RenderCtx;

mod adopt;
mod moves;
mod notes;
mod sources;
mod sync;
#[cfg(test)]
mod tests;

pub(crate) use sources::{CHANGED, GONE, changed_sources, file_hash, hash_holds};

use adopt::adopt_existing;
use notes::{Links, Pass};
use sync::{Run, TypesIn, covered_files, pinned_ids};

/// Bump when rendering changes in a way that should refresh every note.
/// 4: the notes name the product CodeLore, no longer CodeWiki.
pub const TEMPLATE_VERSION: u32 = 4;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub written: Vec<String>,
    pub proposed: Vec<String>,
    /// Notes whose proposal was approved at once because the user turned on
    /// approve everything ([`Report::mark_approved`]). They are no longer in
    /// `proposed`: nothing waits for them.
    #[serde(default)]
    pub approved: Vec<String>,
    pub removed: Vec<String>,
    pub adopted: Vec<String>,
    /// Notes left unmanaged because another note already has the same name.
    #[serde(default)]
    pub skipped: Vec<String>,
    /// Notes an agent explained whose facts changed: rules wrote their own
    /// sections anew and the agent's sections stayed.
    #[serde(default)]
    pub merged: Vec<String>,
    /// Notes whose explanation may be behind the code: a file it was
    /// written from changed since. These are the notes the agents' queue
    /// lists as behind ([`explanations::waiting_counts`]), no other.
    #[serde(default)]
    pub behind: Vec<String>,
    /// Notes whose explanation may be behind the code and that their owner
    /// changed. No agent's queue lists them: what an agent wrote for one
    /// would only be a proposal. They are their owner's to bring up to date.
    #[serde(default)]
    pub behind_edited: Vec<String>,
    /// Notes that stay although what they describe is gone, in the order
    /// of their paths.
    #[serde(default)]
    pub kept_gone: Vec<KeptGone>,
    /// Notes that followed what they describe to a new place, with all
    /// that was written in them.
    #[serde(default)]
    pub moved: Vec<Moved>,
    /// Notes with written work whose subject may have moved, when the run
    /// could not tell where to: nothing was carried over, and each is
    /// treated as a note of something gone.
    #[serde(default)]
    pub possible_moves: Vec<String>,
    /// Notes their owner wrote that name only paths that are gone. They
    /// wait in one retire proposal for a decision; none is deleted.
    #[serde(default)]
    pub retire: Vec<String>,
    /// Notes their owner wrote that name paths that are gone beside paths
    /// that exist. They stay as they are.
    #[serde(default)]
    pub partly_gone: Vec<String>,
    /// Notes their owner wrote that name no file CodeLore can check and
    /// link to no missing note: nothing says whether they are still true.
    /// They stay as they are.
    #[serde(default)]
    pub unjudged: Vec<String>,
    /// Notes their owner wrote in which the path of a moved file was
    /// replaced by where the file is now.
    #[serde(default)]
    pub repathed: Vec<String>,
    /// Notes that stay in which a link to a removed note became plain
    /// words.
    #[serde(default)]
    pub unlinked: Vec<String>,
    /// Features of the list that hold no note any more. They stay in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub empty_features: Vec<String>,
    /// Notes about the code that no feature of the list holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_placed: Vec<String>,
    /// Why the list of features cannot be read, when it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features_fault: Option<String>,
    /// Attachments deleted because only removed notes showed them.
    #[serde(default)]
    pub attachments_removed: Vec<String>,
    /// Notes with a proposal that waited and can no longer be approved,
    /// because what the note describes went.
    #[serde(default)]
    pub superseded: Vec<String>,
    /// Notes rules wrote that no agent has explained yet.
    #[serde(default)]
    pub unexplained: usize,
    /// Explained notes that are up to date but lack a section their agent
    /// writes, which was added since: the one about their tests.
    #[serde(default, skip_serializing_if = "explanations::is_zero")]
    pub incomplete: usize,
    pub kept: usize,
    pub notes_total: usize,
    pub lint_warnings: usize,
    /// The warnings by rule, in the order of the rules' names. A report
    /// from before the breakdown has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lint_rules: Vec<LintRuleCount>,
    /// Share of wikilinks in CodeLore-written notes that resolve.
    pub link_rate: f64,
    pub commit: Option<String>,
    /// What the run did about notes whose subject is gone or moved, one
    /// sentence each, for a person or an agent to read. The command line,
    /// the MCP tool and the app all show these lines, so that the three say
    /// the same. Empty for a run that met no such note.
    #[serde(default)]
    pub summary: Vec<String>,
}

/// How many notes of a rule's warnings a report names.
const LINT_NOTES_SHOWN: usize = 5;

/// What one lint rule warned about in a run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LintRuleCount {
    /// The rule's name.
    pub rule: String,
    /// How many warnings the rule gave.
    pub count: usize,
    /// The vault paths of the first notes it warned about.
    pub notes: Vec<String>,
    /// How many more notes it warned about.
    #[serde(default)]
    pub more: usize,
}

/// The warnings of `rules`, which hold each rule's count and the notes it
/// warned about, one entry for a note however often it warned.
fn lint_breakdown(rules: BTreeMap<&'static str, (usize, Vec<String>)>) -> Vec<LintRuleCount> {
    rules
        .into_iter()
        .map(|(rule, (count, mut notes))| {
            let more = notes.len().saturating_sub(LINT_NOTES_SHOWN);
            notes.truncate(LINT_NOTES_SHOWN);
            LintRuleCount {
                rule: rule.to_string(),
                count,
                notes,
                more,
            }
        })
        .collect()
}

/// The first few of `paths`, and how many more there are.
fn some_of(paths: &[String]) -> String {
    const SHOWN: usize = 5;
    let mut text = paths
        .iter()
        .take(SHOWN)
        .map(|path| format!("`{path}`"))
        .collect::<Vec<_>>()
        .join(", ");
    if paths.len() > SHOWN {
        text.push_str(&format!(" and {} more", paths.len() - SHOWN));
    }
    text
}

/// `1 note` or `3 notes`.
fn notes(count: usize) -> String {
    match count {
        1 => "1 note".to_string(),
        n => format!("{n} notes"),
    }
}

impl Report {
    /// Record that the proposals for the notes at `paths` were approved at
    /// once: they leave `proposed`, which lists what waits, and join
    /// `approved`. A path that no proposal of this run was made for (a
    /// proposal queued earlier, or a retire proposal) is only added to
    /// `approved`.
    pub fn mark_approved(&mut self, paths: impl IntoIterator<Item = String>) {
        for path in paths {
            self.proposed.retain(|waiting| *waiting != path);
            if !self.approved.contains(&path) {
                self.approved.push(path);
            }
        }
    }

    /// The lines of [`Report::summary`], from what the run recorded.
    fn summarize(&self) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        if !self.removed.is_empty() {
            lines.push(format!(
                "Removed {} whose subject is gone: {}.",
                notes(self.removed.len()),
                some_of(&self.removed)
            ));
        }
        if !self.moved.is_empty() {
            let pairs: Vec<String> = self
                .moved
                .iter()
                .map(|m| format!("{} -> {}", m.from, m.to))
                .collect();
            lines.push(format!(
                "Moved {} with its subject, with all that was written in it: {}.",
                notes(self.moved.len()),
                some_of(&pairs)
            ));
        }
        if !self.possible_moves.is_empty() {
            lines.push(format!(
                "{} with written work may describe something that moved, but where to is not clear, so nothing was carried over: {}.",
                notes(self.possible_moves.len()),
                some_of(&self.possible_moves)
            ));
        }
        if !self.retire.is_empty() {
            lines.push(format!(
                "{} written by hand name only files that are gone: {}. None was deleted. They wait in one retire proposal; approve or reject it on the Review page of the CodeLore app.",
                notes(self.retire.len()),
                some_of(&self.retire)
            ));
        }
        for (why, text) in [
            (
                Gone::Pending,
                "were explained by an agent or changed by hand, and describe something the wiki has no note for any more. None was deleted. They wait in one retire proposal; approve or reject it on the Review page of the CodeLore app",
            ),
            (
                Gone::Uncommitted,
                "describe something whose deletion is not committed; they stay until it is",
            ),
            (
                Gone::Unsaved,
                "describe something gone and stay, because git does not hold them as they are; commit the wiki and sync again",
            ),
        ] {
            let kept: Vec<String> = self
                .kept_gone
                .iter()
                .filter(|kept| kept.why == why)
                .map(|kept| kept.path.clone())
                .collect();
            if !kept.is_empty() {
                lines.push(format!("{} {text}: {}.", notes(kept.len()), some_of(&kept)));
            }
        }
        if !self.partly_gone.is_empty() {
            lines.push(format!(
                "{} written by hand name files that are gone beside files that exist, and stay as they are: {}.",
                notes(self.partly_gone.len()),
                some_of(&self.partly_gone)
            ));
        }
        if !self.unjudged.is_empty() {
            lines.push(format!(
                "{} written by hand name no file CodeLore can check: {}. They stay as they are.",
                notes(self.unjudged.len()),
                some_of(&self.unjudged)
            ));
        }
        if !self.repathed.is_empty() {
            lines.push(format!(
                "In {} written by hand the path of a moved file was replaced by where the file is now: {}.",
                notes(self.repathed.len()),
                some_of(&self.repathed)
            ));
        }
        if !self.unlinked.is_empty() {
            lines.push(format!(
                "In {} a link to a removed note became plain words: {}.",
                notes(self.unlinked.len()),
                some_of(&self.unlinked)
            ));
        }
        if !self.attachments_removed.is_empty() {
            lines.push(format!(
                "Deleted {} that only removed notes showed: {}.",
                match self.attachments_removed.len() {
                    1 => "1 attachment".to_string(),
                    n => format!("{n} attachments"),
                },
                some_of(&self.attachments_removed)
            ));
        }
        if let Some(fault) = &self.features_fault {
            lines.push(format!(
                "The features stay as they were, because their list cannot be read: {fault}."
            ));
        }
        if !self.empty_features.is_empty() {
            lines.push(format!(
                "{} no note any more, because the code went: {}. Nothing was deleted from the list.",
                match self.empty_features.len() {
                    1 => "1 feature holds".to_string(),
                    n => format!("{n} features hold"),
                },
                some_of(&self.empty_features)
            ));
        }
        if !self.not_placed.is_empty() {
            lines.push(format!(
                "{} about the code in no feature yet: {}.",
                match self.not_placed.len() {
                    1 => "1 note is".to_string(),
                    n => format!("{n} notes are"),
                },
                some_of(&self.not_placed)
            ));
        }
        if !self.superseded.is_empty() {
            lines.push(format!(
                "A proposal can no longer be approved for {}, because what the note describes went: {}.",
                notes(self.superseded.len()),
                some_of(&self.superseded)
            ));
        }
        lines
    }
}

/// A note a sync left in the vault although its subject is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptGone {
    /// Vault-relative path of the note.
    pub path: String,
    pub why: Gone,
}

/// A note that a sync moved because its subject moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// Vault-relative path before the run.
    pub from: String,
    /// Vault-relative path now.
    pub to: String,
}

/// Generate or update the vault of the repository at `root`, reading
/// nothing but the repository: a package from outside it is described only
/// by what an earlier run kept in the vault.
pub fn generate(
    root: &Path,
    facts: &RepoFacts,
    metrics: &[(String, NodeMetrics)],
    commit: Option<String>,
) -> Result<Report> {
    generate_with(root, facts, metrics, commit, &NoPackageInfo)
}

/// [`generate`], with `packages` to say what a package from outside the
/// repository is.
pub fn generate_with(
    root: &Path,
    facts: &RepoFacts,
    metrics: &[(String, NodeMetrics)],
    commit: Option<String>,
    packages: &dyn PackageInfo,
) -> Result<Report> {
    // How long each stage took, for the line that ends the function.
    let mut last = std::time::Instant::now();
    let mut lap = || {
        let now = std::time::Instant::now();
        let ms = (now - last).as_millis();
        last = now;
        ms
    };
    let vault = root.join(VAULT_DIR);
    std::fs::create_dir_all(&vault).map_err(|e| Error::io(&vault, e))?;
    let mut meta = VaultMeta::load_for_change(&vault)?;
    let mut report = Report {
        commit: commit.clone(),
        ..Report::default()
    };
    adopt_existing(&vault, &mut meta, facts, &mut report)?;
    let covered = covered_files(&meta);
    let types = TypesIn::of(facts);
    let pinned = pinned_ids(&meta, &types);

    let mut repo = Repo::at(root, facts, metrics);
    let Plan {
        mut notes,
        owner,
        files,
        suites,
    } = plan(&repo, &covered, &pinned);
    let planning = lap();
    let mut run = Run {
        root,
        vault,
        report,
        git: gone::Git::new(root),
        commit,
        retire: Vec::new(),
        keep_features: false,
    };
    let mut renames = run.carry(&mut meta, &notes, &types)?;
    let (features, features_moved, fault) = features::for_run(&run.vault, &renames, &meta);
    if let Some(list) = &features {
        notes.extend(features::planned(list));
        renames.extend(features::carry(&run.vault, list, &notes, &mut meta));
    }
    let mut kept_features = None;
    if let Some(fault) = fault {
        log::warn!("the features stay as they were: {fault}");
        run.keep_features = true;
        kept_features = features::home_section(&run.vault);
        run.report.features_fault = Some(fault.to_string());
    }
    run.describe_packages(&mut repo, &notes, packages)?;
    sync::freeze_names(&mut meta, &notes);
    run.judge_hand_notes(&mut meta, &notes)?;
    let hand_zones = sync::hand_zones(&meta, &notes);
    let (registry, paths) = sync::reserve_paths(&meta, &mut notes)?;

    let repo_name = crate::git::repo_name(root).unwrap_or_else(|| "Repository".into());
    let plan = Plan {
        notes,
        owner,
        files,
        suites,
    };
    let mut ctx = RenderCtx::new(&repo, &plan, &registry, &repo_name);
    ctx.hand_zones = hand_zones;
    ctx.kept_features = kept_features;
    ctx.behind = sync::behind(&ctx, &paths, &run.vault);
    let settling = lap();
    let drafts = run.render_drafts(&ctx, &paths, &registry)?;
    let rendering = lap();

    let planned_ids = sync::planned_ids(&plan);
    run.apply_renames(&renames)?;
    let leaving = run.choose_leaving(&mut meta, &planned_ids)?;
    run.propose_retire()?;
    {
        let file_hashes: HashMap<&str, &str> = facts
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.hash.as_str()))
            .collect();
        let renamed = renamed_links(&renames);
        let links = Links {
            registry: &registry,
            leaving: &leaving,
            dead: Default::default(),
            renamed: &renamed,
            relinked: Default::default(),
        };
        let pass = Pass {
            ctx: &ctx,
            plan: &plan,
            paths: &paths,
            drafts: &drafts,
            file_hashes: &file_hashes,
            links: &links,
        };
        run.write_notes(&mut meta, &pass)?;
    }
    sync::drop_unexplained_pictures(&run.vault, &mut meta)?;
    let left = run.remove_leaving(&mut meta, leaving)?;
    run.supersede_proposals(&meta, &planned_ids, &left)?;
    if let Some(list) = &features {
        if features_moved {
            list.save(&run.vault)?;
        }
        features::report(list, &meta, &run.vault, &mut run.report);
    }
    let report = run.finish(&mut meta, &left, &repo_name)?;
    log::info!(
        "the notes of {} took {planning} ms to plan, {settling} ms to name, {rendering} ms to render and {} ms to write",
        root.display(),
        lap()
    );
    Ok(report)
}

/// The new link target of each note a rename of this run moved, for the
/// links an agent wrote to it: by its old name and by its old path, both
/// without `.md` and lowercased, as links name a note.
fn renamed_links(renames: &[(String, String)]) -> HashMap<String, String> {
    let mut renamed = HashMap::new();
    for (from, to) in renames {
        let (Some(from), Some(to)) = (from.strip_suffix(".md"), to.strip_suffix(".md")) else {
            continue;
        };
        let stem = |path: &'_ str| path.rsplit('/').next().unwrap_or(path).to_string();
        if stem(from) != stem(to) {
            renamed.insert(stem(from).to_lowercase(), stem(to));
        }
        renamed.insert(from.to_lowercase(), to.to_string());
    }
    renamed
}

/// How a line of [`NoteEntry::behind`] starts that says a section of the
/// agent's lost its place.
const MOVED: &str = "the section ";

/// How a line of [`NoteEntry::behind`] starts that says the note followed
/// its subject to another place in the code.
const CARRIED: &str = "its subject moved from ";

fn write_note(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    std::fs::write(path, text).map_err(|e| Error::io(path, e))
}

/// The vault's own README explains how to open it; written once, never updated.
fn write_readme(vault: &Path, repo_name: &str) -> Result<()> {
    let path = vault.join("README.md");
    if path.exists() {
        return Ok(());
    }
    let text = format!(
        "# {repo_name} — Obsidian vault\n\nThis folder is an Obsidian vault maintained by CodeLore.\n\n1. In Obsidian choose **Open folder as vault** and select this folder.\n2. Start at `_HOME.md`.\n\nNotes you edit are never overwritten: CodeLore queues a proposal for your review instead. Machine metadata lives in `.codelore/` and should be committed with the notes.\n"
    );
    std::fs::write(&path, text).map_err(|e| Error::io(path, e))
}
