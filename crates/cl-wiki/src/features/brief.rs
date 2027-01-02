//! What a coding agent needs to write the list of features.

use std::collections::BTreeMap;
use std::path::Path;

use cl_core::{Error, Result, VAULT_DIR};
use cl_index::Index;
use cl_vault::features::Features;
use cl_vault::{NoteKind, VaultMeta};
use serde::{Deserialize, Serialize};

use super::offers::{Offer, offers};
use super::submit::ICONS;
use super::{Placement, folder, packages, placeable, sentence};
use crate::zones::ZONE_CORE;

/// A package with more notes than this is told with its folders: it is often
/// several features in one.
const LARGE: usize = 30;
/// Notes of one folder told at once.
const MAX_NOTES: usize = 300;
/// Notes that are not placed told by name; more are told by folder.
const MAX_NOT_PLACED: usize = 60;

/// One package, with what its note says it is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BriefPackage {
    /// Folder of its notes in the vault, as a member names it.
    pub folder: String,
    pub says: String,
    pub notes: usize,
    /// The folders in a large one, each with how many notes it holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<(String, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BriefNote {
    /// Vault path, as a member or a step names it.
    pub path: String,
    pub says: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brief {
    /// Send it back with the list: another one means that the list changed.
    pub base: String,
    /// Whether a person wrote the present list or changed it: a new one will
    /// wait for their yes.
    pub edited: bool,
    /// The present list, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub present: Option<Features>,
    /// How many notes about the code there are to place.
    pub notes: usize,
    /// How many more go behind the scenes by the rule, and are not to be
    /// placed: tests, benchmarks, examples, tools.
    #[serde(default)]
    pub by_rule: usize,
    /// Notes that no feature of the present list holds: each, or the folders
    /// they are in when there are many.
    pub not_placed: Vec<String>,
    pub packages: Vec<BriefPackage>,
    /// Menu entries, commands and routes, by package.
    pub offers: Vec<Offer>,
    /// The notes about how programs start: a good first step of a way.
    pub flows: Vec<String>,
    /// The names an icon may have.
    pub icons: Vec<String>,
    /// For a brief of one folder: its notes. Nothing else is told then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folder_notes: Vec<BriefNote>,
    /// How many more notes that folder holds.
    #[serde(default)]
    pub more: usize,
}

/// The base of `list` in a brief.
pub(super) fn base(list: Option<&Features>) -> String {
    list.map_or_else(|| "none".to_string(), Features::hash)
}

/// How many of `paths` each folder right below `outer` holds.
fn by_folder<'a>(outer: &str, paths: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in paths {
        let Some(rest) = path
            .strip_prefix(outer)
            .and_then(|rest| rest.strip_prefix('/'))
        else {
            continue;
        };
        if let Some((inner, _)) = rest.split_once('/') {
            *counts.entry(format!("{outer}/{inner}")).or_default() += 1;
        }
    }
    counts.into_iter().collect()
}

/// The brief for the repository at `root`, or the notes of one `folder` of
/// its wiki.
pub fn brief(root: &Path, index: &Index, within: Option<&str>) -> Result<Brief> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let within = within.map(|folder| folder.trim().trim_matches('/').replace('\\', "/"));
    if let Some(within) = within.filter(|folder| !folder.is_empty()) {
        return of_folder(&vault, &meta, &within);
    }
    let present = Features::load(&vault)?;
    let none = Features::default();
    let placement = Placement::of(present.as_ref().unwrap_or(&none), &meta, &vault);
    let paths = || {
        meta.notes
            .values()
            .filter(|e| placeable(e))
            .map(|e| e.path.as_str())
    };
    let packages = packages(&meta, &vault)
        .into_iter()
        .map(|(note, notes)| {
            let dir = folder(&note).to_string();
            BriefPackage {
                says: sentence(&vault, &note),
                folders: if notes > LARGE {
                    by_folder(&dir, paths())
                } else {
                    Vec::new()
                },
                folder: dir,
                notes,
            }
        })
        .collect();
    let not_placed = match &present {
        None => Vec::new(),
        Some(_) if placement.not_placed.len() > MAX_NOT_PLACED => {
            by_folder(ZONE_CORE, placement.not_placed.iter().map(String::as_str))
                .into_iter()
                .map(|(folder, notes)| format!("{folder} ({notes} notes)"))
                .collect()
        }
        Some(_) => placement.not_placed.clone(),
    };
    let files = index.files()?;
    let by_rule = placement.by_rule();
    Ok(Brief {
        base: base(present.as_ref()),
        edited: present.as_ref().is_some_and(Features::edited),
        present: present.map(|mut list| {
            // CodeLore's own note, which an agent does not send.
            list.features.iter_mut().for_each(|f| f.was = None);
            list
        }),
        notes: placement.of.len() + placement.not_placed.len() - by_rule,
        by_rule,
        not_placed,
        packages,
        offers: offers(root, files.iter().map(|f| f.path.as_str()), &meta, &vault),
        flows: meta
            .notes
            .values()
            .filter(|e| e.kind == NoteKind::Flow && e.gone.is_none())
            .map(|e| e.path.clone())
            .collect(),
        icons: ICONS.iter().map(|icon| icon.to_string()).collect(),
        folder_notes: Vec::new(),
        more: 0,
    })
}

fn of_folder(vault: &Path, meta: &VaultMeta, within: &str) -> Result<Brief> {
    let inside = format!("{within}/");
    let mut paths: Vec<&str> = meta
        .notes
        .values()
        .filter(|e| placeable(e))
        .map(|e| e.path.as_str())
        .filter(|path| path.starts_with(&inside))
        .collect();
    if paths.is_empty() {
        return Err(Error::not_found(format!("folder '{within}' of the wiki")));
    }
    paths.sort_unstable();
    Ok(Brief {
        notes: paths.len(),
        more: paths.len().saturating_sub(MAX_NOTES),
        folder_notes: paths
            .iter()
            .take(MAX_NOTES)
            .map(|path| BriefNote {
                path: path.to_string(),
                says: sentence(vault, path),
            })
            .collect(),
        ..Brief::default()
    })
}
