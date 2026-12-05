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
//!
//! "Remember which folders are collapsed" (Settings → Appearance, on unless
//! `remember_folders.txt` says `off`) keeps the set of each repository in a
//! file of its own, `sidebar_folders-<repo id>.txt`, one folder id per line
//! (`prefs`). With the setting off nothing is read or written, and the
//! files already written stay.

use std::collections::BTreeSet;

use crate::prefs;

/// The setting that says whether the open folders are kept between runs.
const REMEMBER: &str = "remember_folders";
/// The start of the name of the setting that holds a repository's set.
const SAVED: &str = "sidebar_folders-";
/// The longest repository id a file name takes whole.
const ID_CAP: usize = 100;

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

    /// Close every folder, that of the note on show too. Whether any was
    /// open.
    pub fn collapse_all(&mut self) -> bool {
        let changed = !self.open.is_empty();
        self.open.clear();
        changed
    }

    /// Open every folder of `ids`, the folders the sidebar lists. Whether
    /// any was closed.
    pub fn expand_all<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) -> bool {
        let mut changed = false;
        for id in ids {
            changed |= self.open.insert(id.to_string());
        }
        changed
    }

    /// The set as it is saved: one folder id per line.
    pub fn to_text(&self) -> String {
        self.open.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    /// The set `text` saved. A line that is no folder id (blank, or without
    /// a zone and a folder) is left out; an id of a folder that is gone is
    /// kept, and names nothing the sidebar draws.
    pub fn from_text(text: &str) -> Self {
        let open = text
            .lines()
            .map(str::trim)
            .filter(|line| {
                line.split_once('/')
                    .is_some_and(|(zone, folder)| !zone.is_empty() && !folder.is_empty())
            })
            .map(str::to_string)
            .collect();
        Self { open }
    }

    /// Open the folder of the note at `path`, so that its row shows.
    /// Whether that changed anything: a note directly in a zone, or one
    /// whose folder is open, changes nothing.
    pub fn reveal(&mut self, path: &str) -> bool {
        folder_of(path).is_some_and(|id| self.open.insert(id))
    }
}

/// The ids of the folders the notes at `paths` are drawn in.
pub fn folder_ids<'a>(paths: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    paths.into_iter().filter_map(folder_of).collect()
}

/// Whether the open folders are kept between runs: on until the user turns
/// it off.
pub fn remember() -> bool {
    remembers(prefs::read(REMEMBER).as_deref())
}

fn remembers(stored: Option<&str>) -> bool {
    stored != Some("off")
}

pub fn set_remember(on: bool) {
    prefs::write(REMEMBER, if on { "on" } else { "off" });
}

/// The name of the setting that holds the set of the repository `repo_id`.
/// The backend's ids are safe in a file name already; one from elsewhere
/// is made so, a character at a time.
fn saved_name(repo_id: &str) -> String {
    let safe: String = repo_id
        .chars()
        .take(ID_CAP)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{SAVED}{safe}")
}

/// The set saved for the repository `repo_id`, or an empty one: with the
/// setting off, or nothing saved.
pub fn load(repo_id: &str) -> Tree {
    if !remember() {
        return Tree::default();
    }
    prefs::read(&saved_name(repo_id))
        .map(|text| Tree::from_text(&text))
        .unwrap_or_default()
}

/// Keep `tree` as the set of the repository `repo_id`, unless the setting
/// is off.
pub fn store(repo_id: &str, tree: &Tree) {
    if remember() {
        prefs::write(&saved_name(repo_id), &tree.to_text());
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
    fn collapse_all_closes_every_folder_and_expand_all_opens_those_listed() {
        let notes = [
            "01-Core/a/One.md",
            "01-Core/b/c/Two.md",
            "01-Core/_index.md",
            "02-Flows/x/Three.md",
        ];
        let ids = folder_ids(notes);
        assert_eq!(
            ids.iter().map(String::as_str).collect::<Vec<_>>(),
            ["01-Core/a", "01-Core/b/c", "02-Flows/x"]
        );
        let mut tree = Tree::default();
        tree.reveal("01-Core/a/One.md");
        assert!(tree.expand_all(ids.iter().map(String::as_str)));
        assert!(ids.iter().all(|id| tree.is_open(id)));
        assert!(
            !tree.expand_all(ids.iter().map(String::as_str)),
            "no change"
        );
        assert!(tree.collapse_all());
        // The folder of the note on show closes too.
        assert!(ids.iter().all(|id| !tree.is_open(id)));
        assert!(!tree.collapse_all(), "nothing left to close");
    }

    #[test]
    fn the_saved_text_reads_back_the_same_set() {
        let mut tree = Tree::default();
        tree.toggle("01-Core/b");
        tree.toggle("02-Flows/x y/z");
        let text = tree.to_text();
        assert_eq!(text, "01-Core/b\n02-Flows/x y/z");
        assert_eq!(Tree::from_text(&text), tree);
        assert_eq!(Tree::from_text(""), Tree::default());
    }

    #[test]
    fn lines_that_are_no_folder_are_ignored() {
        let tree = Tree::from_text("\r\n  01-Core/b \r\nloose\n/b\n01-Core/\n\n");
        assert_eq!(tree.to_text(), "01-Core/b");
        // An id of a folder that is gone is harmless.
        let tree = Tree::from_text("09-Gone/old");
        assert!(tree.is_open("09-Gone/old"));
        assert!(!tree.is_open("01-Core/b"));
    }

    #[test]
    fn remembering_is_on_unless_turned_off() {
        assert!(remembers(None));
        assert!(remembers(Some("on")));
        assert!(remembers(Some("anything")));
        assert!(!remembers(Some("off")));
    }

    #[test]
    fn each_repository_saves_in_a_file_of_its_own_with_a_safe_name() {
        assert_eq!(
            saved_name("codewiki-1a2b3c"),
            "sidebar_folders-codewiki-1a2b3c"
        );
        assert_ne!(saved_name("a-1"), saved_name("b-1"));
        assert_eq!(saved_name(r"C:\x/y:z*?"), "sidebar_folders-C__x_y_z__");
        assert!(saved_name(&"x".repeat(500)).len() <= SAVED.len() + ID_CAP);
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
