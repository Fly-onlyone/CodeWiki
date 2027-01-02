//! What the software does, by feature: which notes belong to each feature of
//! the list a coding agent wrote ([`cl_vault::features`]), and what the app
//! and an agent get of it.
//!
//! No note moves for it. The list names notes by rules, and everything here
//! reads them anew, so that a note that is new, moved or gone is right at the
//! next look. What no rule holds is not placed yet, and is said.

use std::collections::BTreeMap;
use std::path::Path;

use cl_core::{Result, VAULT_DIR};
use cl_vault::features::{FEATURES_FOLDER, Features, Part};
use cl_vault::{Note, NoteEntry, NoteKind, VaultMeta, sanitize_name};
use serde::{Deserialize, Serialize};

use crate::backstage::Backstage;
use crate::zones::ZONE_CORE;

mod brief;
mod note;
mod offers;
mod submit;

pub use brief::{Brief, BriefNote, BriefPackage, brief};
pub(crate) use note::{
    HOME_HEADING, carry, clean, for_run, home_section, is_feature, planned, render, report,
};
pub use offers::Offer;
pub(crate) use submit::percent;
pub use submit::{ICONS, Outcome, Submission, submit};

/// The name of what is no feature, as the app shows it.
pub const BEHIND: &str = "Behind The Scenes";

/// Where a note belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot {
    /// In the feature with this place in the list, and in this part of it.
    Feature(usize, Option<usize>),
    /// Behind the scenes, in this part of it. `None` is for tests and tools,
    /// which a rule finds (`backstage`).
    Behind(Option<usize>),
}

/// Whether the member `rule` of a feature names the note at `path`.
pub(crate) fn names(rule: &str, path: &str) -> bool {
    if let Some(start) = rule.strip_suffix('*') {
        path.starts_with(start)
    } else if rule.ends_with(".md") {
        path == rule
    } else {
        path.strip_prefix(rule)
            .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// How much a rule says: the longer one wins, and of `a/b` and `a/b*` the
/// one that names the folder alone.
fn weight(rule: &str) -> usize {
    match rule.strip_suffix('*') {
        Some(start) => 2 * start.len(),
        None => 2 * rule.len() + 1,
    }
}

/// The notes of a vault by feature.
#[derive(Debug, Default)]
pub(crate) struct Placement {
    pub(crate) of: BTreeMap<String, Spot>,
    /// The notes about the code that no feature holds.
    pub(crate) not_placed: Vec<String>,
}

/// Whether a feature can hold the note: a live note that is no map. The map
/// of a folder lists its notes and is about nothing else.
fn placeable(entry: &NoteEntry) -> bool {
    entry.gone.is_none()
        && !matches!(entry.kind, NoteKind::Home | NoteKind::Index)
        && entry.path.contains('/')
}

impl Placement {
    pub(crate) fn of(list: &Features, meta: &VaultMeta, vault: &Path) -> Self {
        let mut rules: Vec<(&str, Spot)> = Vec::new();
        for (at, feature) in list.features.iter().enumerate() {
            let own = feature.members.iter().map(|rule| (rule, None));
            let parts = feature
                .parts
                .iter()
                .enumerate()
                .flat_map(|(part, p)| p.members.iter().map(move |rule| (rule, Some(part))));
            rules.extend(
                own.chain(parts)
                    .map(|(rule, part)| (rule.as_str(), Spot::Feature(at, part))),
            );
        }
        for (part, p) in list.behind.iter().enumerate() {
            rules.extend(
                p.members
                    .iter()
                    .map(|rule| (rule.as_str(), Spot::Behind(Some(part)))),
            );
        }
        // The one that says the most comes first; of two alike, the first.
        rules.sort_by_key(|(rule, _)| std::cmp::Reverse(weight(rule)));

        let backstage = Backstage::of(meta, vault);
        let mut placement = Self::default();
        for entry in meta.notes.values().filter(|entry| placeable(entry)) {
            let named = rules
                .iter()
                .find(|(rule, _)| names(rule, &entry.path))
                .map(|(_, spot)| *spot);
            let spot = match named {
                Some(Spot::Behind(part)) => Some(Spot::Behind(part)),
                // The tests and fixtures in the folder of a feature.
                _ if backstage.holds(entry) => Some(Spot::Behind(None)),
                named => named,
            };
            match spot {
                Some(spot) => {
                    placement.of.insert(entry.path.clone(), spot);
                }
                None if entry.path.starts_with(ZONE_CORE) => {
                    placement.not_placed.push(entry.path.clone());
                }
                None => {}
            }
        }
        placement.not_placed.sort();
        placement
    }

    /// The notes at `spot`, in the order of their paths.
    fn at(&self, spot: Spot) -> Vec<String> {
        self.of
            .iter()
            .filter(|(_, of)| **of == spot)
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// How many notes the feature `at` holds, those of its parts too.
    pub(crate) fn count(&self, at: usize) -> usize {
        self.of
            .values()
            .filter(|spot| matches!(spot, Spot::Feature(of, _) if *of == at))
            .count()
    }

    /// How many notes are behind the scenes.
    pub(crate) fn behind(&self) -> usize {
        self.of
            .values()
            .filter(|spot| matches!(spot, Spot::Behind(_)))
            .count()
    }

    /// How many of those the rule put there, and no part of the list.
    pub(crate) fn by_rule(&self) -> usize {
        self.of
            .values()
            .filter(|spot| **spot == Spot::Behind(None))
            .count()
    }
}

/// What the file of a note about a feature ends with. Obsidian opens the
/// shortest path for a link that is a bare name, so a feature whose file had
/// the name of a note about the code would take that note's links.
const SUFFIX: &str = " (feature)";
/// The longest name of a feature in a file name, in characters: Windows
/// refuses a long path, and a list edited by hand may hold anything.
const MAX_FILE_NAME: usize = 60;

/// The name of the feature `name` as its note and its file have it.
pub(crate) fn title(name: &str) -> String {
    let title = sanitize_name(&note::clean(name));
    let cut: String = title.chars().take(MAX_FILE_NAME).collect();
    cut.trim().to_string()
}

/// The file of the note with the title `title`, without `.md`.
pub(crate) fn file_name(title: &str) -> String {
    format!("{title}{SUFFIX}")
}

/// The vault path of the note about the feature `name`.
pub fn note_path(name: &str) -> String {
    format!("{FEATURES_FOLDER}/{}.md", file_name(&title(name)))
}

/// The id of that note.
pub(crate) fn id_of(name: &str) -> String {
    format!("{}{}", note::ID, title(name).to_lowercase())
}

/// A part of a feature, with its notes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartView {
    pub name: String,
    pub says: String,
    pub notes: Vec<String>,
}

/// One step of the way through the code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepView {
    pub does: String,
    /// The note to read; `None` once it is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub says: String,
}

/// A place of the code: a name a reader will meet, and the note about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureView {
    pub name: String,
    #[serde(default)]
    pub icon: String,
    pub says: String,
    /// Vault path of the note about it, once a sync wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The notes of no part.
    pub notes: Vec<String>,
    pub parts: Vec<PartView>,
    #[serde(default)]
    pub steps_title: String,
    #[serde(default)]
    pub steps: Vec<StepView>,
    pub places: Vec<Place>,
    pub close: Vec<String>,
}

/// A package of the repository: what stands where the features would, until
/// somebody writes them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageView {
    pub name: String,
    /// Vault path of its note.
    pub note: String,
    pub says: String,
    /// How many notes its folder holds.
    pub notes: usize,
}

/// What the app shows of the features of a repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    /// Whether the repository has a list.
    pub listed: bool,
    /// Why the list cannot be read, when it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fault: Option<String>,
    /// The agent that wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Whether a person wrote it or changed it since.
    #[serde(default)]
    pub edited: bool,
    /// What the software is called and is.
    pub name: String,
    pub says: String,
    pub features: Vec<FeatureView>,
    pub behind: Vec<PartView>,
    /// The tests and tools that the rule puts behind the scenes.
    pub tests: Vec<String>,
    pub not_placed: Vec<String>,
    /// The packages, when there is no list.
    pub packages: Vec<PackageView>,
}

/// The sentence under the title of the note at the vault path `path`.
fn sentence(vault: &Path, path: &str) -> String {
    std::fs::read_to_string(vault.join(path))
        .ok()
        .and_then(|text| Note::parse(&text).summary)
        .unwrap_or_default()
}

/// The name a list shows for a note: its file without `.md`.
fn stem(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".md").unwrap_or(file)
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The note about each package of the code that is not behind the scenes,
/// with how many notes its folder holds, the largest first.
fn packages(meta: &VaultMeta, vault: &Path) -> Vec<(String, usize)> {
    let backstage = Backstage::of(meta, vault);
    let mut below: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in meta.notes.values().filter(|e| e.kind != NoteKind::Index) {
        let mut outer = folder(&entry.path);
        while !outer.is_empty() {
            *below.entry(outer).or_default() += 1;
            outer = folder(outer);
        }
    }
    let mut found: Vec<(String, usize)> = meta
        .notes
        .values()
        .filter(|e| e.id.starts_with("crate:") || e.id.starts_with("unit:"))
        .filter(|e| placeable(e) && !backstage.holds(e))
        .map(|e| {
            let notes = below.get(folder(&e.path)).copied().unwrap_or(0);
            (e.path.clone(), notes)
        })
        .collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    found
}

/// The places of the code that `members` name, each once.
fn places<'a>(members: impl Iterator<Item = &'a String>, meta: &VaultMeta) -> Vec<Place> {
    let mut found: Vec<Place> = Vec::new();
    for rule in members {
        // A note and the start of a name stand for the folder they are in.
        let dir = if rule.ends_with(".md") || rule.ends_with('*') {
            folder(rule)
        } else {
            rule.as_str()
        };
        let Some(name) = dir.strip_prefix(ZONE_CORE).map(|d| d.trim_matches('/')) else {
            continue;
        };
        if name.is_empty() || found.iter().any(|place| place.name == name) {
            continue;
        }
        // The note about the package itself, else the map of the folder.
        let own = format!("{dir}/{}.md", name.rsplit('/').next().unwrap_or(name));
        let map = format!("{dir}/_index.md");
        let note = [own, map].into_iter().find(|p| meta.by_path(p).is_some());
        // A folder that is gone is no place any more.
        if note.is_some() {
            found.push(Place {
                name: name.to_string(),
                note,
            });
        }
    }
    found
}

/// The features of the repository at `root`, or its packages when it has no
/// list of them. A list that cannot be read counts as none, and why is said.
pub fn view(root: &Path) -> Result<View> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let (list, fault) = match Features::load(&vault) {
        Ok(list) => (list, None),
        Err(e) => (None, Some(e.to_string())),
    };
    let name = crate::git::repo_name(root).unwrap_or_default();
    let Some(list) = list else {
        return Ok(View {
            fault,
            name,
            says: home_sentence(&vault),
            packages: packages(&meta, &vault)
                .into_iter()
                .map(|(note, notes)| PackageView {
                    name: stem(&note).to_string(),
                    says: sentence(&vault, &note),
                    note,
                    notes,
                })
                .collect(),
            ..View::default()
        });
    };
    let placement = Placement::of(&list, &meta, &vault);
    let known = |path: &str| meta.by_path(path).is_some();
    let parts = |parts: &[Part], spot: &dyn Fn(usize) -> Spot| -> Vec<PartView> {
        parts
            .iter()
            .enumerate()
            .map(|(at, part)| PartView {
                name: part.name.clone(),
                says: part.says.clone(),
                notes: placement.at(spot(at)),
            })
            .collect()
    };
    let features = list
        .features
        .iter()
        .enumerate()
        .map(|(at, feature)| {
            let members = feature
                .members
                .iter()
                .chain(feature.parts.iter().flat_map(|p| &p.members));
            let steps = feature.steps.as_ref();
            FeatureView {
                name: feature.name.clone(),
                icon: feature.icon.clone(),
                says: feature.says.clone(),
                note: meta
                    .notes
                    .get(&id_of(&feature.name))
                    .map(|e| e.path.clone()),
                notes: placement.at(Spot::Feature(at, None)),
                parts: parts(&feature.parts, &|part| Spot::Feature(at, Some(part))),
                steps_title: steps.map(|s| s.title.clone()).unwrap_or_default(),
                steps: steps
                    .map(|s| s.list.as_slice())
                    .unwrap_or_default()
                    .iter()
                    .map(|step| StepView {
                        does: step.does.clone(),
                        note: Some(step.note.clone()).filter(|path| known(path)),
                        says: step.says.clone(),
                    })
                    .collect(),
                places: places(members, &meta),
                close: feature
                    .close
                    .iter()
                    .filter(|name| list.features.iter().any(|f| f.name == **name))
                    .cloned()
                    .collect(),
            }
        })
        .collect();
    let project = list.project.as_ref();
    Ok(View {
        listed: true,
        fault: None,
        model: list.model.clone(),
        edited: list.edited(),
        name: project.map_or(name, |p| p.name.clone()),
        says: project.map_or_else(|| home_sentence(&vault), |p| p.says.clone()),
        features,
        behind: parts(&list.behind, &|part| Spot::Behind(Some(part))),
        tests: placement.at(Spot::Behind(None)),
        not_placed: placement.not_placed,
        packages: Vec::new(),
    })
}

/// How many notes about the code of the repository at `root` no feature
/// holds, and how many there are in all; `None` when it has no list.
pub fn unplaced(root: &Path) -> Result<Option<(usize, usize)>> {
    let vault = root.join(VAULT_DIR);
    let Some(list) = Features::load(&vault)? else {
        return Ok(None);
    };
    let meta = VaultMeta::load(&vault)?;
    let placement = Placement::of(&list, &meta, &vault);
    let missing = placement.not_placed.len();
    Ok(Some((missing, placement.of.len() + missing)))
}

/// What the home note says of the repository.
fn home_sentence(vault: &Path) -> String {
    let home = std::fs::read_to_string(vault.join("_HOME.md")).unwrap_or_default();
    home.lines()
        .find_map(|line| line.strip_prefix("> "))
        .unwrap_or_default()
        .to_string()
}

/// The features of the vault for the index: each with its sentence, and each
/// note with the feature and the part it is in. A list that cannot be read
/// gives none.
pub(crate) fn for_index(vault: &Path, meta: &VaultMeta) -> cl_index::FeatureFacts {
    let list = match Features::load(vault) {
        Ok(Some(list)) => list,
        Ok(None) => return cl_index::FeatureFacts::default(),
        Err(e) => {
            log::warn!("the features are left out of the index: {e}");
            return cl_index::FeatureFacts::default();
        }
    };
    let placement = Placement::of(&list, meta, vault);
    let notes = placement
        .of
        .iter()
        .map(|(note, spot)| {
            let (feature, part) = match *spot {
                Spot::Feature(at, part) => {
                    let feature = &list.features[at];
                    (&feature.name[..], part.map(|p| &feature.parts[p].name))
                }
                Spot::Behind(part) => (BEHIND, part.map(|p| &list.behind[p].name)),
            };
            cl_index::FeatureNote {
                note: note.clone(),
                feature: feature.to_string(),
                part: part.cloned(),
            }
        })
        .collect();
    cl_index::FeatureFacts {
        features: list
            .features
            .iter()
            .map(|f| (f.name.clone(), f.says.clone()))
            .collect(),
        notes,
        not_placed: placement.not_placed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_names_a_folder_a_note_or_the_start_of_a_path() {
        assert!(names("01-Core/git", "01-Core/git/Repository.md"));
        assert!(names("01-Core/git", "01-Core/git/deep/A.md"));
        assert!(!names("01-Core/git", "01-Core/git_ui/Panel.md"));
        assert!(!names("01-Core/git", "01-Core/git.md"));
        assert!(names("01-Core/git/A.md", "01-Core/git/A.md"));
        assert!(!names("01-Core/git/A.md", "01-Core/git/AB.md"));
        assert!(names(
            "01-Core/project/Git*",
            "01-Core/project/Git Store.md"
        ));
        assert!(names("01-Core/project/Git*", "01-Core/project/GitEvent.md"));
        // The longer one says more, and a folder more than what begins so.
        assert!(weight("01-Core/project/Git*") > weight("01-Core/project"));
        assert!(weight("01-Core/git") > weight("01-Core/git*"));
        assert!(weight("01-Core/git/A.md") > weight("01-Core/git/A*"));
    }
}
