//! The sidebar's tree of notes by feature: the same rows as `sidebar_tree`
//! draws, grouped by what the software does instead of by folder.
//!
//! A feature holds its parts and the notes of no part. What no feature holds
//! is under Behind The Scenes, so that each note of the vault has one place
//! here too. Only the maps have none, which list the notes of a folder, and
//! the notes about the features themselves, which say what a feature's page
//! says. Without a list of features the packages of the code stand in their
//! place.
//!
//! The ids of these folders start with `feature/`, which no folder of a vault
//! is called, so that they are kept beside those of the tree by folder.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use crate::features::{Feature, Package, Part, View};
use crate::sidebar_tree::{self, BACKSTAGE, Content, Folder, Kind, Note, Row, Zone};
use crate::{find, icons, names};

/// The headings over the features, and over the packages where nobody wrote
/// them down. Neither is a zone of a vault.
const FEATURES: &str = "Features";
const PACKAGES: &str = "Packages";
/// The id of the folder of what is no feature.
const BEHIND: &str = "feature//behind";
/// The zone of the notes about the code.
const CODE: &str = "01-Core";

/// The most notes a feature or a part shows in one list, and how many of
/// them it shows when it has more: the others are in a folder of their own.
const LIST_CAP: usize = 10;
const LIST_SHOWN: usize = 8;

/// The id of the folder of the feature `name`.
pub fn feature_id(name: &str) -> String {
    format!("feature/{name}")
}

/// The notes that have no place yet, by their vault paths.
struct Left<'a>(BTreeMap<&'a str, &'a Note<'a>>);

impl<'a> Left<'a> {
    /// The notes about the features of `view` are left out: a feature's page
    /// says what they say. Another note in their folder is a person's.
    fn of(notes: &'a [Note<'a>], view: &View) -> Self {
        let about: HashSet<&str> = view
            .features
            .iter()
            .filter_map(|feature| feature.note.as_deref())
            .collect();
        let shown = |note: &&Note| !note.is_map() && !about.contains(note.path);
        Self(
            notes
                .iter()
                .filter(shown)
                .map(|note| (note.path, note))
                .collect(),
        )
    }

    /// Those of `paths` that are still left. Two features that both name a
    /// note do not both get it.
    fn take(&mut self, paths: &[String]) -> Vec<&'a Note<'a>> {
        let taken = paths.iter().filter_map(|path| self.0.remove(path.as_str()));
        taken.collect()
    }
}

/// `notes` in the order a feature lists them: those its steps name first, in
/// the order of the steps, then the rest by title.
pub fn in_order<'a>(feature: Option<&Feature>, mut notes: Vec<&'a Note<'a>>) -> Vec<&'a Note<'a>> {
    notes.sort_by_cached_key(|note| {
        let step = feature.and_then(|feature| feature.step_of(note.path));
        (
            step.unwrap_or(usize::MAX),
            !note.leads,
            note.title.to_lowercase(),
        )
    });
    notes
}

fn folder<'a>(
    kind: Kind,
    id: String,
    name: impl Into<String>,
    matched: Option<Range<usize>>,
    content: Content<'a>,
) -> Folder<'a> {
    Folder {
        kind,
        id,
        joined: Vec::new(),
        name: name.into(),
        matched,
        notes: content.notes(),
        content,
    }
}

/// What the feature or the part with the id `id` holds: `folders`, then
/// `notes`, of which a long list shows the first. While a filter holds text,
/// every note it leaves shows, those it matched by name first and all of them
/// before the folders.
fn content<'a>(
    id: &str,
    folders: Vec<Folder<'a>>,
    notes: Vec<&'a Note<'a>>,
    filter: &str,
    named: bool,
) -> Content<'a> {
    let mut rows: Vec<Row> = notes
        .into_iter()
        .filter_map(|note| sidebar_tree::row(note, filter, named))
        .collect();
    if !filter.is_empty() {
        rows.sort_by_key(|row| row.matched.is_none());
        return Content {
            before: rows,
            folders,
            ..Content::default()
        };
    }
    let more = if rows.len() > LIST_CAP {
        rows.split_off(LIST_SHOWN)
    } else {
        Vec::new()
    };
    let rest = (!more.is_empty()).then(|| {
        let held = Content {
            after: more,
            ..Content::default()
        };
        let id = format!("{id}//more");
        Box::new(folder(Kind::More, id, "More Notes", None, held))
    });
    Content {
        folders,
        after: rows,
        rest,
        ..Content::default()
    }
}

/// The part `part` of the folder with the id `around`, unless no note is left
/// in it. `named` says that the filter's text names the folder around it.
fn part<'a>(
    around: &str,
    part: &'a Part,
    feature: Option<&Feature>,
    left: &mut Left<'a>,
    filter: &str,
    named: bool,
) -> Option<Folder<'a>> {
    let id = format!("{around}/{}", part.name);
    let matched = find::word_start(&part.name, filter);
    let notes = in_order(feature, left.take(&part.notes));
    let held = content(&id, Vec::new(), notes, filter, named || matched.is_some());
    (held.notes() > 0).then(|| folder(Kind::Folder, id, &part.name, matched, held))
}

/// The row of `feature` and what it opens; `None` when a filter leaves
/// nothing of it. One whose notes are all gone keeps its row, whose page says
/// so.
fn feature<'a>(feature: &'a Feature, left: &mut Left<'a>, filter: &str) -> Option<Folder<'a>> {
    let id = feature_id(&feature.name);
    let matched = find::word_start(&feature.name, filter);
    let named = matched.is_some();
    let mut parts = Vec::new();
    for of_it in &feature.parts {
        parts.extend(part(&id, of_it, Some(feature), left, filter, named));
    }
    let own = in_order(Some(feature), left.take(&feature.notes));
    let held = content(&id, parts, own, filter, named);
    let kind = Kind::Feature(icons::feature_icon(&feature.icon));
    (filter.is_empty() || named || held.notes() > 0)
        .then(|| folder(kind, id, &feature.name, matched, held))
}

/// The folder of a vault path: what is before its last `/`.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Each package with the notes below its folder, by the folders there; the
/// one with the most notes first. A package inside another has its own.
fn packages<'a>(packages: &'a [Package], left: &mut Left<'a>, filter: &str) -> Vec<Folder<'a>> {
    let mut places: HashMap<&str, usize> = HashMap::new();
    for (place, package) in packages.iter().enumerate() {
        places.entry(folder_of(&package.note)).or_insert(place);
    }
    let mut held: Vec<Vec<(&'a str, &'a Note<'a>)>> = vec![Vec::new(); packages.len()];
    left.0.retain(|path, note| {
        let (path, note) = (*path, *note);
        if note.backstage {
            return true;
        }
        // From the note's own folder outwards.
        let mut outer = folder_of(path);
        while !outer.is_empty() {
            if let Some(place) = places.get(outer) {
                held[*place].push((folder_of(&path[outer.len() + 1..]), note));
                return false;
            }
            outer = folder_of(outer);
        }
        true
    });
    let mut folders: Vec<Folder> = packages
        .iter()
        .zip(held)
        .filter_map(|(package, notes)| {
            let id = format!("feature//package/{}", folder_of(&package.note));
            let matched = find::word_start(&package.name, filter);
            let rows = notes.into_iter().filter_map(|(inner, note)| {
                let named = matched.is_some() || find::word_start(inner, filter).is_some();
                Some((inner, sidebar_tree::row(note, filter, named)?))
            });
            let held = sidebar_tree::nested(&id, rows, filter);
            (held.notes() > 0).then(|| folder(Kind::Folder, id, &package.name, matched, held))
        })
        .collect();
    folders.sort_by_key(|folder| Reverse(folder.notes));
    folders
}

/// `notes` by their folders below the zone, as the folder `name`. Its name is
/// one of the app's, so a filter does not find it.
fn by_folder<'a>(
    id: String,
    name: impl Into<String>,
    notes: Vec<&'a Note<'a>>,
    filter: &str,
) -> Option<Folder<'a>> {
    let rows = notes.into_iter().filter_map(|note| {
        let (_, inner) = sidebar_tree::place(note.path);
        let named = find::word_start(inner, filter).is_some();
        Some((inner, sidebar_tree::row(note, filter, named)?))
    });
    let held = sidebar_tree::nested(&id, rows, filter);
    (held.notes() > 0).then(|| folder(Kind::Folder, id, name, None, held))
}

/// What is no feature: the parts the list names, the tests and tools, the
/// code that no feature holds yet, and every other note by its zone.
fn behind<'a>(view: &'a View, mut left: Left<'a>, filter: &str) -> Option<Zone<'a>> {
    let mut folders = Vec::new();
    for of_it in &view.behind {
        folders.extend(part(BEHIND, of_it, None, &mut left, filter, false));
    }
    let mut tests = left.take(&view.tests);
    let mut not_placed = left.take(&view.not_placed);
    let mut zones: BTreeMap<&str, Vec<&Note>> = BTreeMap::new();
    for (path, note) in left.0 {
        match sidebar_tree::place(path).0 {
            // The answer names neither a note whose code is gone nor one
            // that came after it.
            _ if note.backstage => tests.push(note),
            CODE if view.listed => not_placed.push(note),
            zone => zones.entry(zone).or_default().push(note),
        }
    }
    // The notes at the vault's root lie in no folder here either.
    let loose = zones.remove("").unwrap_or_default();
    let loose = loose
        .into_iter()
        .filter_map(|note| Some(("", sidebar_tree::row(note, filter, false)?)));
    let mut held = sidebar_tree::nested(BEHIND, loose, filter);
    folders.extend(by_folder(
        "feature//tests".into(),
        "Tests And Tools",
        tests,
        filter,
    ));
    folders.extend(by_folder(
        "feature//not placed".into(),
        "Not Placed Yet",
        not_placed,
        filter,
    ));
    for (zone, notes) in zones {
        let id = format!("feature//zone/{zone}");
        folders.extend(by_folder(id, names::zone_label(zone), notes, filter));
    }
    held.folders = folders;
    (held.notes() > 0).then(|| Zone {
        name: BACKSTAGE,
        content: Content {
            folders: vec![folder(
                Kind::Backstage,
                BEHIND.into(),
                names::BACKSTAGE,
                None,
                held,
            )],
            ..Content::default()
        },
    })
}

/// `notes` by feature, as `view` places them: the features, or the packages,
/// under their heading, then one folder of everything else. `filter` leaves
/// out what `sidebar_tree::layout` leaves out, where the name of a feature or
/// a part counts as a folder's.
pub fn layout<'a>(notes: &'a [Note<'a>], view: &'a View, filter: &str) -> Vec<Zone<'a>> {
    let filter = filter.trim();
    let mut left = Left::of(notes, view);
    let (name, folders) = if view.listed {
        let mut features = Vec::new();
        for of_it in &view.features {
            features.extend(feature(of_it, &mut left, filter));
        }
        (FEATURES, features)
    } else {
        (PACKAGES, packages(&view.packages, &mut left, filter))
    };
    let mut zones = Vec::new();
    if !folders.is_empty() {
        zones.push(Zone {
            name,
            content: Content {
                folders,
                ..Content::default()
            },
        });
    }
    zones.extend(behind(view, left, filter));
    zones
}

#[cfg(test)]
mod tests;
