//! Notes that follow their subject to another place in the code.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use cw_core::Result;
use cw_vault::{NoteKind, Origin, VaultMeta, body_hash};

use super::adopt::{planned_path, read_optional};
use super::{CARRIED, Moved, Report};
use crate::gone;
use crate::plan::Planned;

/// The folder a vault path is in, when it is below a unit of `01-Core`.
fn unit_subfolder(path: &str) -> Option<&str> {
    let (dir, _) = path.rsplit_once('/')?;
    (dir.starts_with("01-Core/")).then_some(dir)
}

/// A unit that changes its name or its folder (a `package.json` that gets a
/// `name`, two Python folders that become one project) leaves its notes with
/// their ids and their frozen paths in a folder that no planned note uses,
/// where the run removes the folder's map and the notes link a map that is
/// gone. Each such note, with its picture, moves to the folder its subject
/// is planned in; it keeps its file name, which is unique in the vault,
/// unless the registry made it unique with the old folder (see
/// [`requalified`]), and everything written in it. A note moves only to a
/// free place.
///
/// The files are not touched here; the renames are returned like those of
/// [`carry_moves`].
pub(super) fn follow_units(
    vault: &Path,
    meta: &mut VaultMeta,
    notes: &[Planned],
    report: &mut Report,
) -> Result<Vec<(String, String)>> {
    let live: HashSet<&str> = notes.iter().map(|n| n.dir.as_str()).collect();
    let mut occupied: HashSet<String> =
        meta.notes.values().map(|e| e.path.to_lowercase()).collect();
    let mut names: HashSet<String> = meta
        .notes
        .values()
        .filter(|e| !matches!(e.kind, NoteKind::Home | NoteKind::Index))
        .map(|e| file_stem_lower(&e.path))
        .collect();
    let mut renames: Vec<(String, String)> = Vec::new();
    for note in notes {
        let Some(entry) = meta.notes.get(&note.id) else {
            continue;
        };
        if entry.origin != Origin::Generated
            || matches!(note.kind, NoteKind::Home | NoteKind::Index)
        {
            continue;
        }
        let (Some(old_dir), true) = (
            unit_subfolder(&entry.path),
            note.dir.starts_with("01-Core/"),
        ) else {
            continue;
        };
        if old_dir == note.dir || live.contains(old_dir) {
            continue;
        }
        let file = requalified(&entry.path, &note.title, &note.dir, &names).unwrap_or_else(|| {
            entry
                .path
                .rsplit('/')
                .next()
                .unwrap_or(&entry.path)
                .to_string()
        });
        let new_path = format!("{}/{file}", note.dir);
        if occupied.contains(&new_path.to_lowercase()) || vault.join(&new_path).exists() {
            continue;
        }
        let written_work = read_optional(&vault.join(&entry.path))?
            .is_some_and(|text| entry.explained.is_some() || body_hash(&text) != entry.body_hash);
        let Some(mut entry) = meta.notes.remove(&note.id) else {
            continue;
        };
        let old_path = entry.path.clone();
        renames.push((old_path.clone(), new_path.clone()));
        if entry.illustration.is_some() {
            let pictures = cw_illustrate::file_for(&new_path);
            renames.push((cw_illustrate::file_for(&old_path), pictures.clone()));
            entry.illustration = Some(pictures);
        }
        occupied.insert(new_path.to_lowercase());
        names.insert(file_stem_lower(&new_path));
        entry.path = new_path;
        if written_work {
            report.moved.push(Moved {
                from: old_path,
                to: entry.path.clone(),
            });
        }
        meta.notes.insert(entry.id.clone(), entry);
    }
    Ok(renames)
}

/// The name of the note at a vault path: its file name without `.md`,
/// lowercased, as the registry compares names.
fn file_stem_lower(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.trim_end_matches(".md").to_lowercase()
}

/// The file name a carried note takes in `dir`, the folder of its subject,
/// when its own name is the one the registry made unique with its old
/// folder: the subject's `title` followed by that folder's last segment
/// (`Graph Module (codewiki-app)`). Such a name says where the note was. It
/// takes the name a fresh generation would give it: the plain title, or the
/// title with the new folder's segment, whichever is free first in `names`
/// (lowercased file stems). `None` when its name does not come from its old
/// folder (a plain title, a counter, a name someone gave it), or when
/// neither name is free: it then keeps its own, which is unique.
fn requalified(own_path: &str, title: &str, dir: &str, names: &HashSet<String>) -> Option<String> {
    let base = cw_vault::sanitize_name(title);
    let (old_dir, _) = own_path.rsplit_once('/')?;
    let old_qualifier = old_dir.rsplit('/').next().unwrap_or(old_dir);
    let own = file_stem_lower(own_path);
    if own != format!("{base} ({old_qualifier})").to_lowercase() {
        return None;
    }
    let qualifier = dir.rsplit('/').next().unwrap_or("");
    let mut candidates = vec![base.clone()];
    if !qualifier.is_empty() {
        candidates.push(format!("{base} ({qualifier})"));
    }
    candidates
        .into_iter()
        .find(|name| {
            let name = name.to_lowercase();
            name == own || !names.contains(&name)
        })
        .map(|name| format!("{name}.md"))
}

/// What a note describes, for the kinds of subject that can move: the kind
/// and the name alone, without the place. `type:engine::pricing::Price`
/// gives `("type", "Price")`.
fn movable(id: &str) -> Option<(&str, &str)> {
    let (kind, place) = id.split_once(':')?;
    matches!(kind, "type" | "mod" | "pattern")
        .then(|| (kind, place.rsplit("::").next().unwrap_or(place)))
}

/// Give each note whose subject moved to the planned note of that subject
/// in its new place, so that what was written in it is kept.
///
/// A subject that moves gets a new id, because the id names the place. The
/// old note is then a note of something gone and the new one starts empty.
/// Here the old entry takes the new id and the new path instead. Only a
/// clear match counts: git saw the file move to the one planned note's
/// file, or exactly one new note and one old note share kind and name.
///
/// The note takes the planned file name of the new subject only when no other
/// note has that name (compared without case): names are unique in the whole
/// vault, because links resolve by name, and the old note may carry a name the
/// registry made unique (`Motion Module (mui)`). Otherwise a name the
/// registry made unique with the old folder takes the new folder's (see
/// [`requalified`]), and any other keeps its own file name, which is unique,
/// in the folder of the new subject.
///
/// The files are not touched here. Returns the renames to make, old and new
/// vault path, once the run can no longer fail before it writes.
pub(super) fn carry_moves(
    vault: &Path,
    meta: &mut VaultMeta,
    notes: &[Planned],
    git: &gone::Git,
    report: &mut Report,
) -> Result<Vec<(String, String)>> {
    let mut fresh: BTreeMap<(&str, &str), Vec<&Planned>> = BTreeMap::new();
    for note in notes.iter().filter(|n| !meta.notes.contains_key(&n.id)) {
        if let Some(key) = movable(&note.id) {
            fresh.entry(key).or_default().push(note);
        }
    }
    if fresh.is_empty() {
        return Ok(Vec::new());
    }
    let planned: HashSet<&str> = notes.iter().map(|n| n.id.as_str()).collect();
    let mut left: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for entry in meta
        .notes
        .values()
        .filter(|e| e.origin == Origin::Generated && !planned.contains(e.id.as_str()))
    {
        if let Some((kind, name)) = movable(&entry.id) {
            left.entry((kind.to_string(), name.to_string()))
                .or_default()
                .push(entry.id.clone());
        }
    }

    let mut renames: Vec<(String, String)> = Vec::new();
    let mut taken: HashSet<&str> = HashSet::new();
    let mut occupied: HashSet<String> =
        meta.notes.values().map(|e| e.path.to_lowercase()).collect();
    let mut names: HashSet<String> = meta
        .notes
        .values()
        .filter(|e| !matches!(e.kind, NoteKind::Home | NoteKind::Index))
        .map(|e| file_stem_lower(&e.path))
        .collect();
    for ((kind, name), old_ids) in &left {
        let Some(candidates) = fresh.get(&(kind.as_str(), name.as_str())) else {
            continue;
        };
        for old_id in old_ids {
            let entry = &meta.notes[old_id];
            let free: Vec<&Planned> = candidates
                .iter()
                .copied()
                .filter(|c| !taken.contains(c.id.as_str()))
                .collect();
            let by_git: Vec<&Planned> = free
                .iter()
                .copied()
                .filter(|c| {
                    entry.sources.iter().any(|source| {
                        git.moves()
                            .get(&source.path)
                            .is_some_and(|end| c.sources.contains(end))
                    })
                })
                .collect();
            let target = match (by_git.as_slice(), free.as_slice()) {
                ([one], _) => Some(*one),
                ([], [one]) if old_ids.len() == 1 && candidates.len() == 1 => Some(*one),
                _ => None,
            };
            // The new place must be free: a file already there is not ours
            // to replace.
            let new_path = target.map(|target| {
                let planned = planned_path(target);
                let own = file_stem_lower(&entry.path);
                let name = file_stem_lower(&planned);
                if name == own || !names.contains(&name) {
                    return planned;
                }
                let file = requalified(&entry.path, &target.title, &target.dir, &names)
                    .unwrap_or_else(|| {
                        entry
                            .path
                            .rsplit('/')
                            .next()
                            .unwrap_or(&entry.path)
                            .to_string()
                    });
                if target.dir.is_empty() {
                    file
                } else {
                    format!("{}/{file}", target.dir)
                }
            });
            let free_place = new_path.as_ref().is_some_and(|path| {
                *path == entry.path
                    || (!occupied.contains(&path.to_lowercase()) && !vault.join(path).exists())
            });
            let (Some(target), Some(new_path), true) = (target, new_path, free_place) else {
                let written_work = read_optional(&vault.join(&entry.path))?.is_some_and(|text| {
                    entry.explained.is_some() || body_hash(&text) != entry.body_hash
                });
                if written_work {
                    report.possible_moves.push(entry.path.clone());
                }
                continue;
            };
            taken.insert(target.id.as_str());
            let Some(mut entry) = meta.notes.remove(old_id) else {
                continue;
            };
            let old_path = entry.path.clone();
            if entry.explained.is_some() {
                let from = entry
                    .sources
                    .first()
                    .map_or(old_path.as_str(), |source| source.path.as_str());
                entry.behind.retain(|line| !line.starts_with(CARRIED));
                entry.behind.push(format!("{CARRIED}`{from}`"));
            }
            if new_path != old_path {
                renames.push((old_path.clone(), new_path.clone()));
                if entry.illustration.is_some() {
                    let pictures = cw_illustrate::file_for(&new_path);
                    renames.push((cw_illustrate::file_for(&old_path), pictures.clone()));
                    entry.illustration = Some(pictures);
                }
                occupied.insert(new_path.to_lowercase());
                names.insert(file_stem_lower(&new_path));
                entry.path = new_path;
            }
            entry.id = target.id.clone();
            report.moved.push(Moved {
                from: old_path,
                to: entry.path.clone(),
            });
            meta.notes.insert(entry.id.clone(), entry);
        }
    }
    report.possible_moves.sort();
    Ok(renames)
}
