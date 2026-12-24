//! Notes that follow their subject to another place in the code.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use cl_core::Result;
use cl_vault::{NoteEntry, NoteKind, Origin, VaultMeta, body_hash};

use super::adopt::{planned_path, read_optional};
use super::sync::TypesIn;
use super::{CARRIED, Moved, Report};
use crate::gone;
use crate::plan::{Planned, Subject};
use crate::suites;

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
/// unless that names what the unit was (see [`Places::renewed`]), and
/// everything written in it. A note moves only to a free place.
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
    let mut places = Places::of(meta, notes);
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
        let file = places
            .renewed(&entry.path, note, &note.dir)
            .unwrap_or_else(|| file_name(&entry.path).to_string());
        let new_path = format!("{}/{file}", note.dir);
        places.rename(vault, meta, &note.id, new_path, report)?;
    }
    Ok(places.renames)
}

/// A note carried by an older CodeLore kept a name the registry had made
/// unique with its old folder (`Graph Module (codewiki-app)` in the folder
/// `codelore-app` after a package rename), or the name of its old package
/// (`Tests of codewiki-app`). Each such note takes, in its own folder, the
/// name a fresh generation would give it (see [`Places::renewed`]). A note
/// whose name names its own folder, or does not come from a folder at all,
/// keeps it: links in Obsidian depend on stable names.
///
/// The files are not touched here; the renames are returned like those of
/// [`carry_moves`].
pub(super) fn requalify_names(
    vault: &Path,
    meta: &mut VaultMeta,
    notes: &[Planned],
    report: &mut Report,
) -> Result<Vec<(String, String)>> {
    let mut places = Places::of(meta, notes);
    for note in notes {
        let Some(entry) = meta.notes.get(&note.id) else {
            continue;
        };
        if entry.origin != Origin::Generated
            || matches!(note.kind, NoteKind::Home | NoteKind::Index)
        {
            continue;
        }
        let Some((dir, _)) = entry.path.rsplit_once('/') else {
            continue;
        };
        let Some(file) = places.renewed(&entry.path, note, dir) else {
            continue;
        };
        let new_path = format!("{dir}/{file}");
        places.rename(vault, meta, &note.id, new_path, report)?;
    }
    Ok(places.renames)
}

/// The paths and names the notes of the vault hold while notes move, and
/// the renames made so far.
struct Places {
    /// Every note's vault path, lowercased.
    occupied: HashSet<String>,
    /// Every named note's file stem, lowercased (see [`file_stem_lower`]).
    names: HashSet<String>,
    /// The package of every planned unit as a note's name has it,
    /// lowercased.
    packages: HashSet<String>,
    renames: Vec<(String, String)>,
}

impl Places {
    fn of(meta: &VaultMeta, notes: &[Planned]) -> Self {
        Self {
            occupied: meta.notes.values().map(|e| e.path.to_lowercase()).collect(),
            names: meta
                .notes
                .values()
                .filter(|e| !matches!(e.kind, NoteKind::Home | NoteKind::Index))
                .map(|e| file_stem_lower(&e.path))
                .collect(),
            packages: notes
                .iter()
                .filter(|n| matches!(n.subject, Subject::Crate(_)))
                .map(|n| cl_vault::sanitize_name(&n.title).to_lowercase())
                .collect(),
            renames: Vec::new(),
        }
    }

    /// The file name the note at `own_path`, planned as `note`, takes in
    /// `dir`, the folder it is in or goes to, when its own names what its
    /// unit was: another folder (see [`requalified`]), or, in the name of a
    /// suite, a package that no unit has any more (`Tests of shop-core` after
    /// the rename to `shop-kernel`). Such a suite takes its planned name when
    /// that is free. `None` for a name that stays.
    fn renewed(&self, own_path: &str, note: &Planned, dir: &str) -> Option<String> {
        if note.kind == NoteKind::Suite && self.names_no_package(own_path) {
            let name = cl_vault::sanitize_name(&note.title);
            if !self.names.contains(&name.to_lowercase()) {
                return Some(format!("{name}.md"));
            }
        }
        requalified(own_path, &note.title, dir, &self.names)
    }

    /// Whether the name of the suite note at `path` is that of a package no
    /// planned unit has. The planned title of a suite changes for other
    /// reasons too (another suite of the unit became its largest); the name
    /// then still names a package that exists, and stays.
    fn names_no_package(&self, path: &str) -> bool {
        file_stem_lower(path)
            .strip_prefix(&suites::TITLE.to_lowercase())
            .is_some_and(|named| {
                !self.packages.iter().any(|package| {
                    named
                        .strip_prefix(package.as_str())
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
                })
            })
    }

    /// Move the note `id`, with its picture, to `new_path`, when that place
    /// is free. A note with written work in it is reported as moved.
    fn rename(
        &mut self,
        vault: &Path,
        meta: &mut VaultMeta,
        id: &str,
        new_path: String,
        report: &mut Report,
    ) -> Result<()> {
        let Some(entry) = meta.notes.get(id) else {
            return Ok(());
        };
        if new_path == entry.path
            || self.occupied.contains(&new_path.to_lowercase())
            || vault.join(&new_path).exists()
        {
            return Ok(());
        }
        let written_work = read_optional(&vault.join(&entry.path))?
            .is_some_and(|text| entry.explained.is_some() || body_hash(&text) != entry.body_hash);
        let Some(mut entry) = meta.notes.remove(id) else {
            return Ok(());
        };
        let old_path = entry.path.clone();
        self.renames.push((old_path.clone(), new_path.clone()));
        if entry.illustration.is_some() {
            let pictures = cl_illustrate::file_for(&new_path);
            self.renames
                .push((cl_illustrate::file_for(&old_path), pictures.clone()));
            entry.illustration = Some(pictures);
        }
        self.occupied.insert(new_path.to_lowercase());
        self.names.insert(file_stem_lower(&new_path));
        entry.path = new_path;
        if written_work {
            report.moved.push(Moved {
                from: old_path,
                to: entry.path.clone(),
            });
        }
        meta.notes.insert(entry.id.clone(), entry);
        Ok(())
    }
}

/// The file name of the note at a vault path.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The name of the note at a vault path: its file name without `.md`,
/// lowercased, as the registry compares names.
fn file_stem_lower(path: &str) -> String {
    file_name(path).trim_end_matches(".md").to_lowercase()
}

/// The file name a note takes in `dir`, the folder it is in or goes to,
/// when its own name is one the registry made unique with another folder:
/// the subject's `title` followed by a folder's last segment that is not
/// `dir`'s (`Graph Module (codewiki-app)` in `01-Core/codelore-app`). The
/// registry names a note after its own folder only, so such a name says
/// where the note was. It takes the name a fresh generation would give it
/// ([`fresh_name`]). `None` when its name does not come from another folder
/// (a plain title, a counter, its own folder's segment), or when neither name
/// is free: it then keeps its own, which is unique.
fn requalified(own_path: &str, title: &str, dir: &str, names: &HashSet<String>) -> Option<String> {
    let base = cl_vault::sanitize_name(title);
    let own = file_stem_lower(own_path);
    let qualifier = dir.rsplit('/').next().unwrap_or("");
    let old_qualifier = own
        .strip_prefix(&format!("{} (", base.to_lowercase()))?
        .strip_suffix(')')?;
    if old_qualifier.is_empty() || old_qualifier == qualifier.to_lowercase() {
        return None;
    }
    fresh_name(title, dir, names)
}

/// The file name a fresh generation gives a note called `title` in `dir`:
/// the plain title, or the title with `dir`'s last segment, whichever is free
/// first in `names` (lowercased file stems).
fn fresh_name(title: &str, dir: &str, names: &HashSet<String>) -> Option<String> {
    let base = cl_vault::sanitize_name(title);
    let qualifier = dir.rsplit('/').next().unwrap_or("");
    let mut candidates = vec![base.clone()];
    if !qualifier.is_empty() {
        candidates.push(format!("{base} ({qualifier})"));
    }
    candidates
        .into_iter()
        .find(|name| !names.contains(&name.to_lowercase()))
        .map(|name| format!("{name}.md"))
}

/// What a note describes, for the kinds of subject that can move: the kind
/// and the name alone, without the place. `type:engine::pricing::Price`
/// gives `("type", "Price")`. A package and the startup flow of its program
/// have no name that outlives a rename, and give an empty one: `crate:engine`
/// is `("crate", "")`.
pub(super) fn movable(id: &str) -> Option<(&str, &str)> {
    let (kind, place) = id.split_once(':')?;
    match kind {
        "type" | "mod" | "pattern" => Some((kind, place.rsplit("::").next().unwrap_or(place))),
        "crate" => Some((kind, "")),
        "flow" if place.starts_with("startup:") => Some((kind, "")),
        _ => None,
    }
}

/// Where the subject of a note went, as far as anything tells.
enum End<'a> {
    /// To the subject of this planned note. `in_place` when both are about
    /// the same file, so that only the id changed.
    Found { note: &'a Planned, in_place: bool },
    /// Nothing speaks for a move.
    Nowhere,
    /// Something does, and does not say where to.
    Unclear,
}

/// The planned notes and the old ones that share a kind and a name (see
/// [`movable`]), while each of the old ones looks for its end.
struct Namesakes<'a> {
    kind: &'a str,
    name: &'a str,
    /// The planned notes that no entry of the vault has yet.
    fresh: &'a [&'a Planned],
    /// The ids of the old notes, which no planned note has.
    old_ids: &'a [String],
}

impl<'a> Namesakes<'a> {
    /// Whether the file `old` of an old note, which is the file `new` of a
    /// planned one or went there as git saw it, says that both notes have one
    /// subject. For a subject without a name nothing but its files says so,
    /// and several can share one, as the targets of a `CMakeLists.txt` do:
    /// such a file does not say which of them became which.
    fn told_by(&self, old: &str, new: &str, meta: &VaultMeta, notes: &[Planned]) -> bool {
        !self.name.is_empty()
            || (notes
                .iter()
                .filter(|n| movable(&n.id).is_some_and(|(kind, _)| kind == self.kind))
                .filter(|n| n.sources.iter().any(|source| source == new))
                .count()
                == 1
                && self
                    .old_ids
                    .iter()
                    .filter_map(|id| meta.notes.get(id))
                    .filter(|e| e.sources.iter().any(|source| source.path == old))
                    .count()
                    == 1)
    }

    /// The end of the old note `entry` among the planned ones that are not
    /// `taken`. [`carry_moves`] says what counts.
    fn end_of(
        &self,
        entry: &NoteEntry,
        taken: &HashSet<&str>,
        meta: &VaultMeta,
        notes: &[Planned],
        types: &TypesIn,
        git: &gone::Git,
    ) -> End<'a> {
        let free: Vec<&Planned> = self
            .fresh
            .iter()
            .copied()
            .filter(|c| !taken.contains(c.id.as_str()))
            .collect();
        let primary = entry.sources.first().map(|source| source.path.as_str());
        let in_its_file: Vec<&Planned> = free
            .iter()
            .copied()
            .filter(|c| {
                primary.is_some_and(|file| {
                    c.sources.first().is_some_and(|first| first == file)
                        && self.told_by(file, file, meta, notes)
                })
            })
            .collect();
        let by_git: Vec<&Planned> = free
            .iter()
            .copied()
            .filter(|c| {
                entry.sources.iter().any(|source| {
                    git.moves().get(&source.path).is_some_and(|end| {
                        c.sources.contains(end) && self.told_by(&source.path, end, meta, notes)
                    })
                })
            })
            .collect();
        let stayed = || {
            primary.is_some_and(|file| match self.kind {
                "mod" => git.root().join(file).is_file(),
                _ => !types.named(file, self.name).is_empty(),
            })
        };
        match (in_its_file.as_slice(), by_git.as_slice(), free.as_slice()) {
            ([note], ..) => End::Found {
                note,
                in_place: true,
            },
            ([], [note], _) => End::Found {
                note,
                in_place: false,
            },
            // Without a name there is nothing else to go by. Any other
            // subject that is still there lost its note (a crate's root
            // module is in the note of the crate): not to be looked for
            // elsewhere.
            ([], [], _) if self.name.is_empty() || stayed() => End::Nowhere,
            ([], [], [note]) if self.old_ids.len() == 1 && self.fresh.len() == 1 => End::Found {
                note,
                in_place: false,
            },
            _ => End::Unclear,
        }
    }
}

/// The vault path for the old note at `own_path` as the planned note
/// `target`: see [`carry_moves`].
fn path_as(own_path: &str, target: &Planned, names: &HashSet<String>) -> String {
    let planned = planned_path(target);
    let name = file_stem_lower(&planned);
    if name == file_stem_lower(own_path) || !names.contains(&name) {
        return planned;
    }
    let file = if movable(&target.id).is_some_and(|(_, name)| name.is_empty()) {
        fresh_name(&target.title, &target.dir, names)
    } else {
        requalified(own_path, &target.title, &target.dir, names)
    }
    .unwrap_or_else(|| file_name(own_path).to_string());
    if target.dir.is_empty() {
        file
    } else {
        format!("{}/{file}", target.dir)
    }
}

/// Give each note whose subject moved to the planned note of that subject
/// in its new place, so that what was written in it is kept.
///
/// A subject that moves gets a new id, because the id names the place. The
/// old note is then a note of something gone and the new one starts empty.
/// Here the old entry takes the new id and the new path instead. Only a
/// clear match counts, the surest first: the one planned note is about the
/// very file the old one is about, so that only the id changed (a manifest
/// that names the library's root file); git saw the file move to the one
/// planned note's file; or exactly one new note and one old note share kind
/// and name. The last does not count for a subject that is still where it
/// was (a module whose file is there, a type its file still declares): the
/// new one of that name is another one. It never counts for a package and its
/// startup flow, whose name is just what a rename changes: only the same
/// manifest or entry file, or a file git saw move, says that the new one is
/// the old one.
///
/// A subject that stayed in its file did not move. Its explanation is not
/// behind the code for that, and the report names a move only when the note
/// itself went elsewhere.
///
/// The note takes the planned file name of the new subject only when no other
/// note has that name (compared without case): names are unique in the whole
/// vault, because links resolve by name, and the old note may carry a name the
/// registry made unique (`Motion Module (mui)`). Otherwise a name the
/// registry made unique with the old folder takes the new folder's (see
/// [`requalified`]), the note of a package or of its startup flow takes the
/// new name with its folder ([`fresh_name`]), and any other keeps its own file name, which is unique,
/// in the folder of the new subject.
///
/// The files are not touched here. Returns the renames to make, old and new
/// vault path, once the run can no longer fail before it writes.
pub(super) fn carry_moves(
    vault: &Path,
    meta: &mut VaultMeta,
    notes: &[Planned],
    types: &TypesIn,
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
        let namesakes = Namesakes {
            kind,
            name,
            fresh: candidates,
            old_ids,
        };
        for old_id in old_ids {
            let entry = &meta.notes[old_id];
            let target = match namesakes.end_of(entry, &taken, meta, notes, types, git) {
                End::Found { note, in_place } => Some((note, in_place)),
                End::Nowhere => continue,
                End::Unclear => None,
            };
            // The new place must be free: a file already there is not ours
            // to replace.
            let new_path = target.map(|(note, _)| path_as(&entry.path, note, &names));
            let free_place = new_path.as_ref().is_some_and(|path| {
                *path == entry.path
                    || (!occupied.contains(&path.to_lowercase()) && !vault.join(path).exists())
            });
            let (Some((target, in_place)), Some(new_path), true) = (target, new_path, free_place)
            else {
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
            if entry.explained.is_some() && !in_place {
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
                    let pictures = cl_illustrate::file_for(&new_path);
                    renames.push((cl_illustrate::file_for(&old_path), pictures.clone()));
                    entry.illustration = Some(pictures);
                }
                occupied.insert(new_path.to_lowercase());
                names.insert(file_stem_lower(&new_path));
                entry.path = new_path;
            }
            entry.id = target.id.clone();
            if entry.path != old_path {
                report.moved.push(Moved {
                    from: old_path,
                    to: entry.path.clone(),
                });
            }
            meta.notes.insert(entry.id.clone(), entry);
        }
    }
    report.possible_moves.sort();
    Ok(renames)
}
