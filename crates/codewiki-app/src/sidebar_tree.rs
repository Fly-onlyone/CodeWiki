//! The sidebar's tree of notes: how the notes of a repository are grouped,
//! and which of its folders are open.
//!
//! A note's vault path names its zone (the first folder, such as `01-Core`)
//! and the folder below the zone it sits in. The sidebar draws a zone as a
//! heading, the notes directly in it as rows, and every deeper folder as one
//! folder that opens and closes. A folder is known by `<zone>/<folder>`.
//!
//! [`Tree`] keeps the set of folders that are **open**. A folder that is not
//! in it is closed, so a folder that appears later, as notes are written,
//! starts closed, as every folder did before the app kept the set; and the
//! folder of the note that is opened is added (`reveal`), so a folder starts
//! open when it holds the note on show.

use std::collections::BTreeSet;

/// A note as the sidebar lists it.
pub struct Note<'a> {
    /// Its vault path.
    pub path: &'a str,
    /// Its title, by which the rows of a folder are ordered.
    pub title: &'a str,
    /// What its row says.
    pub label: String,
}

/// The notes of one zone, in the order they are drawn.
pub struct Zone<'a> {
    /// The zone's folder name; empty for the notes at the vault's root.
    pub name: &'a str,
    /// The notes directly in the zone first (a folder with no `id`), then
    /// one folder for each folder below it, by name.
    pub folders: Vec<Folder<'a>>,
}

/// The notes of one folder, in the order they are drawn.
pub struct Folder<'a> {
    /// The folder's id, `<zone>/<folder>`; `None` for the notes directly in
    /// the zone, which are no folder.
    pub id: Option<String>,
    /// Its path below the zone.
    pub name: &'a str,
    pub notes: Vec<&'a Note<'a>>,
}

/// Where the note at `path` is drawn: its zone, and its folder below the
/// zone, empty when it lies directly in the zone.
pub fn place(path: &str) -> (&str, &str) {
    match path.split_once('/') {
        Some((zone, rest)) => (zone, rest.rsplit_once('/').map_or("", |(folder, _)| folder)),
        None => ("", ""),
    }
}

/// The id of the folder the note at `path` is drawn in, or `None` when it
/// lies directly in a zone.
pub fn folder_of(path: &str) -> Option<String> {
    match place(path) {
        (_, "") => None,
        (zone, folder) => Some(folder_id(zone, folder)),
    }
}

fn folder_id(zone: &str, folder: &str) -> String {
    format!("{zone}/{folder}")
}

/// `notes` grouped by zone, then by folder, each in the order the sidebar
/// draws them: zones and folders by name, and in a folder the maps (whose
/// titles start with `_`) first, then the rest by title.
pub fn layout<'a>(notes: &'a [Note<'a>]) -> Vec<Zone<'a>> {
    let mut zones: std::collections::BTreeMap<&str, std::collections::BTreeMap<&str, Vec<&Note>>> =
        std::collections::BTreeMap::new();
    for note in notes {
        let (zone, folder) = place(note.path);
        zones
            .entry(zone)
            .or_default()
            .entry(folder)
            .or_default()
            .push(note);
    }
    zones
        .into_iter()
        .map(|(zone, folders)| Zone {
            name: zone,
            folders: folders
                .into_iter()
                .map(|(folder, mut notes)| {
                    notes.sort_by_key(|note| {
                        (!note.title.starts_with('_'), note.title.to_lowercase())
                    });
                    Folder {
                        id: (!folder.is_empty()).then(|| folder_id(zone, folder)),
                        name: folder,
                        notes,
                    }
                })
                .collect(),
        })
        .collect()
}

/// Which folders of one repository's sidebar are open.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tree {
    open: BTreeSet<String>,
}

impl Tree {
    /// Whether the folder `id` is open.
    pub fn is_open(&self, id: &str) -> bool {
        self.open.contains(id)
    }

    /// Open the folder `id` when it is closed, close it when it is open.
    pub fn toggle(&mut self, id: &str) {
        if !self.open.remove(id) {
            self.open.insert(id.to_string());
        }
    }

    /// Open the folder of the note at `path`, so that its row shows.
    /// Whether that changed anything: a note directly in a zone, or one
    /// whose folder is open, changes nothing.
    pub fn reveal(&mut self, path: &str) -> bool {
        folder_of(path).is_some_and(|id| self.open.insert(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note<'a>(path: &'a str, title: &'a str) -> Note<'a> {
        Note {
            path,
            title,
            label: title.to_string(),
        }
    }

    #[test]
    fn a_note_is_placed_by_its_zone_and_its_folder_below_it() {
        assert_eq!(place("_HOME.md"), ("", ""));
        assert_eq!(place("01-Core/_index.md"), ("01-Core", ""));
        assert_eq!(
            place("01-Core/crates/cw-core/Paths.md"),
            ("01-Core", "crates/cw-core")
        );
        assert_eq!(folder_of("01-Core/_index.md"), None);
        assert_eq!(
            folder_of("01-Core/crates/cw-core/Paths.md").as_deref(),
            Some("01-Core/crates/cw-core")
        );
    }

    #[test]
    fn notes_are_grouped_by_zone_then_folder_maps_first() {
        let notes = [
            note("02-Flows/Sync.md", "Sync"),
            note("01-Core/b/Zeta.md", "Zeta"),
            note("01-Core/b/alpha.md", "alpha"),
            note("01-Core/b/_index.md", "_index"),
            note("01-Core/_index.md", "_index"),
            note("_HOME.md", "_HOME"),
        ];
        let zones = layout(&notes);
        let names: Vec<&str> = zones.iter().map(|zone| zone.name).collect();
        assert_eq!(names, ["", "01-Core", "02-Flows"]);
        let core = &zones[1];
        assert_eq!(core.folders[0].id, None);
        assert_eq!(core.folders[1].id.as_deref(), Some("01-Core/b"));
        let titles: Vec<&str> = core.folders[1].notes.iter().map(|n| n.title).collect();
        assert_eq!(titles, ["_index", "alpha", "Zeta"]);
    }

    #[test]
    fn a_folder_starts_closed_and_toggles() {
        let mut tree = Tree::default();
        assert!(!tree.is_open("01-Core/b"));
        tree.toggle("01-Core/b");
        assert!(tree.is_open("01-Core/b"));
        tree.toggle("01-Core/b");
        assert!(!tree.is_open("01-Core/b"));
        // A folder nobody named stays closed.
        assert!(!tree.is_open("nowhere/at all"));
    }

    #[test]
    fn opening_a_note_opens_its_folder_once() {
        let mut tree = Tree::default();
        assert!(tree.reveal("01-Core/b/Zeta.md"));
        assert!(tree.is_open("01-Core/b"));
        assert!(!tree.reveal("01-Core/b/alpha.md"), "already open");
        // A note directly in a zone, or at the root, has no folder.
        assert!(!tree.reveal("01-Core/_index.md"));
        assert!(!tree.reveal("_HOME.md"));
    }
}
