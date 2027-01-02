//! Taking the list of features a coding agent wrote: every check, and then
//! the file, or a proposal for it where a person's hand is on the list.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use cl_core::{Result, VAULT_DIR};
use cl_vault::features::{FEATURES_PROPOSAL, FEATURES_SCHEMA, Feature, Features, Part, Project};
use cl_vault::proposal::{self, Offer};
use cl_vault::{Explained, VaultMeta, sanitize_name};
use serde::{Deserialize, Serialize};

use super::brief::base;
use super::{Placement, Spot, folder, id_of, names, packages, placeable, stem};
use crate::explanations::agent_name;
use crate::git::head_commit;
use crate::zones::ZONE_CORE;

/// The icons a feature may have, by plain names. The app draws each
/// (`feature_icon` there), and one it does not know as a plain one.
pub const ICONS: [&str; 46] = [
    "agent",
    "book",
    "box",
    "branch",
    "bug",
    "calendar",
    "cart",
    "chart",
    "chat",
    "check",
    "cloud",
    "code",
    "database",
    "document",
    "edit",
    "extension",
    "folder",
    "globe",
    "graph",
    "health",
    "history",
    "image",
    "key",
    "link",
    "list",
    "mail",
    "map",
    "money",
    "motion",
    "music",
    "palette",
    "people",
    "person",
    "play",
    "rocket",
    "search",
    "send",
    "server",
    "settings",
    "shield",
    "swap",
    "terminal",
    "test",
    "touch",
    "update",
    "window",
];

const MIN_FEATURES: usize = 5;
const MAX_FEATURES: usize = 20;
/// A wiki with fewer notes about its code may have fewer features.
const SMALL_WIKI: usize = 15;
const MAX_PARTS: usize = 12;
const MAX_STEPS: usize = 8;
const MAX_CLOSE: usize = 4;
const MAX_NAME: usize = 40;
const MAX_SENTENCE: usize = 180;
/// The share of the notes, one in this many, that may be in no feature.
const MAX_NOT_PLACED: usize = 10;
/// Lines about one kind of fault.
const SHOWN: usize = 12;

/// Names written like code that everybody reads as words.
const WELL_KNOWN: [&str; 30] = [
    "GitHub",
    "GitLab",
    "BitBucket",
    "JavaScript",
    "TypeScript",
    "PostgreSQL",
    "MySQL",
    "SQLite",
    "MongoDB",
    "NoSQL",
    "GraphQL",
    "WebSocket",
    "WebSockets",
    "JetBrains",
    "IntelliJ",
    "PowerShell",
    "OpenAI",
    "ChatGPT",
    "DeepSeek",
    "OpenAPI",
    "YouTube",
    "LinkedIn",
    "WhatsApp",
    "PayPal",
    "LaTeX",
    "MacBook",
    "WebView",
    "WebAssembly",
    "DevOps",
    "OAuth",
];

/// What an agent sends.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Submission {
    /// [`super::Brief::base`] of the brief it was written from.
    pub base: String,
    /// The agent, as it names itself.
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub project: Option<Project>,
    pub features: Vec<Feature>,
    #[serde(default)]
    pub behind: Vec<Part>,
}

/// What came of a submission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// The list is in the vault.
    Saved {
        /// Each feature with how many notes it holds.
        features: Vec<(String, usize)>,
        /// The notes about the code that no feature holds.
        not_placed: Vec<String>,
        /// How many notes are behind the scenes, named or by the rule.
        #[serde(default)]
        behind: usize,
        /// The base of the list as it is now, to send it again with what is
        /// not placed.
        #[serde(default)]
        base: String,
    },
    /// Nothing was written. Change what each line names and send again.
    Issues { issues: Vec<String> },
    /// The list changed since the brief. Read the brief again.
    Changed { message: String },
    /// A person wrote the list or changed it: the new one waits for them.
    Proposed {
        proposal: String,
        message: String,
        /// Whether it was approved at once, because the user turned on
        /// approve everything. The backend sets it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        approved: bool,
    },
}

/// The words of the code of this repository that a reader new to it cannot
/// know.
struct Words {
    /// Names of packages, as they are written.
    packages: HashSet<String>,
    /// Names of types and modules that are written like code.
    names: HashSet<String>,
}

/// Whether `word` has a capital after a small letter, as `OrderBook`.
fn humped(word: &str) -> bool {
    word.chars()
        .zip(word.chars().skip(1))
        .any(|(a, b)| a.is_lowercase() && b.is_uppercase())
}

/// `git_ui`, `git-ui` and `Git UI` alike.
fn joined(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl Words {
    fn of(meta: &VaultMeta, packages: &[(String, usize)]) -> Self {
        Self {
            packages: packages
                .iter()
                .map(|(note, _)| stem(note).to_string())
                .collect(),
            names: meta
                .notes
                .values()
                .filter(|e| placeable(e))
                .map(|e| stem(&e.path))
                .filter(|name| humped(name) && !name.contains(' '))
                .map(str::to_string)
                .collect(),
        }
    }

    /// The first word of `text` that is one of the code.
    fn in_text<'t>(&self, text: &'t str) -> Option<&'t str> {
        text.split_whitespace()
            .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '`'))
            .find(|word| {
                let parted = |p: &&String| p.contains(['-', '_']) && p.as_str() == *word;
                word.contains(['_', '`'])
                    || word.contains("::")
                    || word.contains("()")
                    || self.packages.iter().any(|p| parted(&p))
                    || (self.names.contains(*word) && !WELL_KNOWN.contains(word))
            })
    }

    /// Whether `name` is that of a package, however it is set. One plain word
    /// may be both: `Terminal` is a fine name beside the package `terminal`.
    fn names_a_package(&self, name: &str) -> bool {
        self.packages.contains(name)
            || self
                .packages
                .iter()
                .any(|p| p.contains(['-', '_', '.', '/', '@']) && joined(p) == joined(name))
    }
}

/// A member as the list keeps it: a path of the vault, with `/` and without
/// one at its end.
fn tidy(member: &str) -> String {
    let member = member.trim().replace('\\', "/");
    let member = member.strip_prefix("obsidian/").unwrap_or(&member);
    member
        .trim_matches('/')
        .trim_end_matches("/_index.md")
        .to_string()
}

fn tidy_part(part: &mut Part) {
    part.name = part.name.trim().to_string();
    part.says = part.says.trim().to_string();
    part.members.iter_mut().for_each(|m| *m = tidy(m));
}

/// The checks of one list.
struct Review<'a> {
    words: Words,
    meta: &'a VaultMeta,
    /// The notes a feature can hold.
    notes: Vec<&'a str>,
    issues: Vec<String>,
    /// Each member with where it stands.
    members: HashMap<String, String>,
}

impl Review<'_> {
    fn name(&mut self, name: &str, what: &str) {
        let chars = name.chars().count();
        if name.is_empty() {
            self.issues.push(format!("{what} has no name"));
        } else if chars > MAX_NAME {
            self.issues.push(format!(
                "`{name}`: {chars} characters; a name has at most {MAX_NAME}"
            ));
        } else if self.words.names_a_package(name) {
            self.issues.push(format!(
                "`{name}` is the name of a package; say in plain words what a person does with it"
            ));
        } else if let Some(word) = self.words.in_text(name) {
            self.issues.push(format!(
                "`{name}`: `{word}` is a word of the code; use plain words in a name"
            ));
        } else if sanitize_name(name) != name || name.contains(['`', '<', '>']) {
            self.issues.push(format!(
                "`{name}`: a name holds letters, digits and spaces, because it names a file too"
            ));
        }
    }

    fn sentence(&mut self, says: &str, whose: &str) {
        let chars = says.chars().count();
        if says.is_empty() {
            self.issues.push(format!("{whose} has no sentence"));
        } else if chars > MAX_SENTENCE || says.contains('\n') {
            self.issues.push(format!(
                "{whose}: the sentence has {chars} characters; one line of at most {MAX_SENTENCE}"
            ));
        } else if says.contains(['[', ']', '#', '|', '<', '>']) {
            self.issues.push(format!(
                "{whose}: a sentence is plain text, without links or Markdown"
            ));
        } else if let Some(word) = self.words.in_text(says) {
            self.issues.push(format!(
                "{whose}: `{word}` is a word of the code; say it for somebody who has never seen the code"
            ));
        }
    }

    fn members(&mut self, members: &[String], whose: &str) {
        for member in members {
            if let Some(before) = self.members.get(member) {
                self.issues.push(format!(
                    "`{member}` stands twice, in {before} and in {whose}; a note is in one feature"
                ));
                continue;
            }
            self.members.insert(member.clone(), whose.to_string());
            if !self.notes.iter().any(|path| names(member, path)) {
                self.issues.push(format!(
                    "{whose}: `{member}` names no note; a member is a folder of the wiki (`01-Core/name`), a note (`01-Core/name/Note.md`) or the start of a path (`01-Core/name/Git*`)"
                ));
            }
        }
    }

    fn part(&mut self, part: &Part, whose: &str) {
        self.name(&part.name, &format!("a part of {whose}"));
        let named = format!("the part `{}` of {whose}", part.name);
        self.sentence(&part.says, &named);
        if part.members.is_empty() {
            self.issues.push(format!("{named} names no note"));
        }
        self.members(&part.members, &named);
    }

    fn feature(&mut self, feature: &Feature, all: &[Feature]) {
        self.name(&feature.name, "a feature");
        let whose = format!("`{}`", feature.name);
        self.sentence(&feature.says, &whose);
        if !feature.icon.is_empty() && !ICONS.contains(&feature.icon.as_str()) {
            self.issues.push(format!(
                "{whose}: no icon is called `{}`; the brief lists them",
                feature.icon
            ));
        }
        self.members(&feature.members, &whose);
        if feature.parts.len() > MAX_PARTS {
            self.issues.push(format!(
                "{whose}: {} parts; at most {MAX_PARTS}",
                feature.parts.len()
            ));
        }
        for (at, part) in feature.parts.iter().enumerate() {
            if feature.parts[..at].iter().any(|p| p.name == part.name) {
                self.issues
                    .push(format!("{whose} has two parts called `{}`", part.name));
            }
            self.part(part, &whose);
        }
        if let Some(steps) = &feature.steps {
            if steps.list.len() > MAX_STEPS || steps.list.len() < 2 {
                self.issues.push(format!(
                    "{whose}: {} steps; a way has 2 to {MAX_STEPS}",
                    steps.list.len()
                ));
            }
            self.sentence(&steps.title, &format!("the title of the steps of {whose}"));
            for (at, step) in steps.list.iter().enumerate() {
                let named = format!("step {} of {whose}", at + 1);
                self.sentence(&step.does, &named);
                if !step.says.is_empty() {
                    self.sentence(&step.says, &named);
                }
                if self.meta.by_path(&step.note).is_none() {
                    self.issues.push(format!(
                        "{named}: there is no note `{}`; give its path in the wiki, as the brief of its folder does",
                        step.note
                    ));
                }
            }
        }
        if feature.close.len() > MAX_CLOSE {
            self.issues.push(format!(
                "{whose}: {} features close to it; at most {MAX_CLOSE}",
                feature.close.len()
            ));
        }
        for close in &feature.close {
            if *close == feature.name || !all.iter().any(|f| f.name == *close) {
                self.issues.push(format!(
                    "{whose}: `{close}` is no other feature of the list"
                ));
            }
        }
    }
}

/// How many notes each folder right below the code holds, for a line that
/// says what is missing.
fn by_package(paths: &[String]) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in paths {
        let parts: Vec<&str> = path.splitn(3, '/').collect();
        let dir = if parts.len() == 3 {
            format!("{}/{}", parts[0], parts[1])
        } else {
            folder(path).to_string()
        };
        *counts.entry(dir).or_default() += 1;
    }
    let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let more = counts.len().saturating_sub(SHOWN);
    let mut text = counts
        .iter()
        .take(SHOWN)
        .map(|(dir, notes)| format!("`{dir}` ({notes})"))
        .collect::<Vec<_>>()
        .join(", ");
    if more > 0 {
        text.push_str(&format!(" and {more} more folders"));
    }
    text
}

/// Everything that is wrong with `list`; empty when it can be saved.
fn faults(list: &Features, meta: &VaultMeta, vault: &Path) -> Vec<String> {
    let mut review = Review {
        words: Words::of(meta, &packages(meta, vault)),
        meta,
        notes: meta
            .notes
            .values()
            .filter(|e| placeable(e))
            .map(|e| e.path.as_str())
            .collect(),
        issues: Vec::new(),
        members: HashMap::new(),
    };
    let code = meta
        .notes
        .values()
        .filter(|e| placeable(e) && e.path.starts_with(ZONE_CORE))
        .count();
    let least = if code < SMALL_WIKI { 1 } else { MIN_FEATURES };
    let many = list.features.len();
    if many < least || many > MAX_FEATURES {
        review.issues.push(format!(
            "{many} features; a list has {least} to {MAX_FEATURES}, so that a reader sees it at one look"
        ));
    }
    match &list.project {
        None => review.issues.push(
            "`project` is missing: what the software is called, and one sentence on what it is"
                .to_string(),
        ),
        Some(project) => {
            let name = project.name.trim();
            if name.is_empty() {
                review.issues.push("the project has no name".to_string());
            } else if name.chars().count() > MAX_NAME || name.contains('\n') {
                review.issues.push(format!(
                    "the project: its name has {} characters; one line of at most {MAX_NAME}",
                    name.chars().count()
                ));
            }
            review.sentence(&project.says, "the project");
        }
    }
    let mut files: HashSet<String> = HashSet::new();
    for feature in &list.features {
        if !files.insert(sanitize_name(&feature.name).to_lowercase()) {
            review
                .issues
                .push(format!("two features are called `{}`", feature.name));
        }
        review.feature(feature, &list.features);
    }
    for part in &list.behind {
        review.part(part, "what is behind the scenes");
    }
    // What is where is worth saying only of a list whose members are right.
    if review.issues.is_empty() {
        let placement = Placement::of(list, meta, vault);
        for (at, feature) in list.features.iter().enumerate() {
            if placement.count(at) == 0 {
                review.issues.push(format!(
                    "`{}` holds no note: its members are tests and tools, or other features name them more exactly",
                    feature.name
                ));
            }
        }
        let missing = &placement.not_placed;
        let all = placement.of.len() + missing.len();
        if missing.len() * MAX_NOT_PLACED > all {
            review.issues.push(format!(
                "{} of {all} notes are in no feature: {}. Add their folders to a feature, or to `behind` when they are shared parts or tools",
                missing.len(),
                by_package(missing)
            ));
        }
    }
    review.issues
}

/// Take the list an agent wrote: check it, and save it. Where a person wrote
/// the list of the vault or changed it, the new one becomes a proposal. The
/// notes about the features are the next sync's to write.
pub fn submit(root: &Path, submission: &Submission) -> Result<Outcome> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load_for_change(&vault)?;
    let present = Features::load(&vault)?;
    if submission.base != base(present.as_ref()) {
        return Ok(Outcome::Changed {
            message: "the list of features changed since you read the brief; read the brief again and write from it".to_string(),
        });
    }
    let mut list = Features {
        schema: FEATURES_SCHEMA,
        model: Some(agent_name(submission.model.as_deref())),
        commit: head_commit(root),
        written: None,
        project: submission.project.clone(),
        features: submission.features.clone(),
        behind: submission.behind.clone(),
    };
    for feature in &mut list.features {
        feature.name = feature.name.trim().to_string();
        feature.says = feature.says.trim().to_string();
        feature.icon = feature.icon.trim().to_lowercase();
        feature.members.iter_mut().for_each(|m| *m = tidy(m));
        feature.parts.iter_mut().for_each(tidy_part);
        for step in feature.steps.iter_mut().flat_map(|s| s.list.iter_mut()) {
            step.note = step.note.trim().replace('\\', "/");
            // A name alone is enough where it is clear, as with the tools
            // that read a note.
            if meta.by_path(&step.note).is_none()
                && let Ok(entry) = crate::query::find_entry(&meta, &step.note)
            {
                step.note = entry.path.clone();
            }
        }
    }
    list.behind.iter_mut().for_each(tidy_part);

    let mut issues = faults(&list, &meta, &vault);
    if !issues.is_empty() {
        let more = issues.len().saturating_sub(40);
        issues.truncate(40);
        if more > 0 {
            issues.push(format!("and {more} more"));
        }
        return Ok(Outcome::Issues { issues });
    }
    if let Some(present) = &present {
        name_the_renamed(present, &mut list, &meta, &vault);
    }
    list.mark_written();

    if let Some(present) = present.filter(|present| present.edited() && !same(present, &list)) {
        // As with a note: once approved the text is there, and the hand on it
        // stays its owner's.
        list.written = present.written.clone();
        let path = cl_vault::features::features_file(&vault);
        let name = path
            .strip_prefix(&vault)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let current = std::fs::read_to_string(&path).map_err(|e| cl_core::Error::io(&path, e))?;
        let made = proposal::create_agent(
            &vault,
            FEATURES_PROPOSAL,
            &name,
            &current,
            &list.to_text()?,
            &format!(
                "a new list of features; the one before has {}",
                count(present.features.len())
            ),
            Offer {
                explained: Explained {
                    sections: vec!["Features".to_string()],
                    sources: Vec::new(),
                    commit: list.commit.clone(),
                },
                model: list.model.clone(),
                pictures: String::new(),
            },
        )?;
        let placed = Placement::of(&present, &meta, &vault);
        let missing = placed.not_placed.len();
        proposal::record_not_placed(
            &vault,
            &made.id,
            percent(missing, placed.of.len() + missing),
        )?;
        return Ok(Outcome::Proposed {
            proposal: made.id,
            message: "a person wrote the list of features or changed it, so the new one waits for their yes on the Review page of the CodeLore app".to_string(),
            approved: false,
        });
    }
    list.save(&vault)?;
    let placement = Placement::of(&list, &meta, &vault);
    Ok(Outcome::Saved {
        features: list
            .features
            .iter()
            .enumerate()
            .map(|(at, feature)| (feature.name.clone(), placement.count(at)))
            .collect(),
        behind: placement.behind(),
        base: super::brief::base(Some(&list)),
        not_placed: placement.not_placed,
    })
}

/// `part` of `all` in percent.
pub(crate) fn percent(part: usize, all: usize) -> usize {
    (100 * part).checked_div(all).unwrap_or(0)
}

/// Say of each feature of `list` whose name is new what it was called in
/// `before`, where that is clear: the two hold mostly the same notes, and the
/// old name is gone.
fn name_the_renamed(before: &Features, list: &mut Features, meta: &VaultMeta, vault: &Path) {
    let (old, new) = (
        Placement::of(before, meta, vault),
        Placement::of(list, meta, vault),
    );
    let feature = |placement: &Placement, note: &str| match placement.of.get(note) {
        Some(Spot::Feature(at, _)) => Some(*at),
        _ => None,
    };
    let mut shared: HashMap<(usize, usize), usize> = HashMap::new();
    for note in old.of.keys() {
        if let (Some(from), Some(to)) = (feature(&old, note), feature(&new, note)) {
            *shared.entry((from, to)).or_default() += 1;
        }
    }
    let new_ids: HashSet<String> = list.features.iter().map(|f| id_of(&f.name)).collect();
    for (at, feature) in list.features.iter_mut().enumerate() {
        feature.was = None;
        let id = id_of(&feature.name);
        if let Some(same) = before.features.iter().find(|f| id_of(&f.name) == id) {
            // No sync ran since the last time it was renamed.
            feature.was = same.was.clone().filter(|_| !meta.notes.contains_key(&id));
            continue;
        }
        let from = before.features.iter().enumerate().find(|(from, f)| {
            let same = shared.get(&(*from, at)).copied().unwrap_or(0);
            !new_ids.contains(&id_of(&f.name))
                && 2 * same > old.count(*from)
                && 2 * same > new.count(at)
        });
        feature.was = from.map(|(_, f)| match &f.was {
            Some(was) if !meta.notes.contains_key(&id_of(&f.name)) => was.clone(),
            _ => f.name.clone(),
        });
    }
}

/// Whether the two say the same, whatever a feature was called before.
fn same(a: &Features, b: &Features) -> bool {
    let plain = |list: &Features| {
        let mut list = list.clone();
        list.features.iter_mut().for_each(|f| f.was = None);
        list.hash()
    };
    plain(a) == plain(b)
}

fn count(features: usize) -> String {
    match features {
        1 => "1 feature".to_string(),
        n => format!("{n} features"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        Words {
            packages: set(&["terminal", "git_ui", "cl-wiki", "Shop.Api"]),
            names: set(&["OrderBook", "GitHub"]),
        }
    }

    #[test]
    fn a_plain_word_may_be_a_package_and_a_joined_one_may_not() {
        let words = words();
        for plain in ["Terminal", "Git", "Search And Navigation", "AI Agents"] {
            assert!(!words.names_a_package(plain), "{plain}");
            assert_eq!(words.in_text(plain), None, "{plain}");
        }
        for package in ["terminal", "git_ui", "Git UI", "Cl Wiki", "Shop Api"] {
            assert!(words.names_a_package(package), "{package}");
        }
    }

    #[test]
    fn a_sentence_is_told_apart_from_the_words_of_the_code() {
        let words = words();
        for (text, word) in [
            ("Shows what git_ui draws.", Some("git_ui")),
            ("Keeps the OrderBook sorted.", Some("OrderBook")),
            ("Calls `run` for you.", Some("`run`")),
            ("Starts a::b now.", Some("a::b")),
            ("What cl-wiki writes.", Some("cl-wiki")),
            ("Connects to GitHub, MySQL and e-mail.", None),
            ("A command line inside the window.", None),
        ] {
            assert_eq!(words.in_text(text), word, "{text}");
        }
    }

    #[test]
    fn a_member_is_kept_as_a_path_of_the_vault() {
        assert_eq!(tidy(" obsidian\\01-Core\\git\\ "), "01-Core/git");
        assert_eq!(tidy("01-Core/git/_index.md"), "01-Core/git");
        assert_eq!(tidy("01-Core/git/Repo*"), "01-Core/git/Repo*");
    }
}
