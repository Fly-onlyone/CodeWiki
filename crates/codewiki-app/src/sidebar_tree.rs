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

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::{find, prefs};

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
    /// Where a filter's text is in `name`.
    pub matched: Option<Range<usize>>,
    pub rows: Vec<Row<'a>>,
}

/// A note's row.
pub struct Row<'a> {
    pub note: &'a Note<'a>,
    /// Where a filter's text is in the note's label; `None` without a
    /// filter, or when the row is shown because its folder matched.
    pub matched: Option<Range<usize>>,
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
///
/// With a `filter` (trimmed, not empty) only the notes it matches are
/// left, ignoring case: those whose label holds it, and those whose folder
/// below the zone has a word that starts with it (`find::word_start`, as
/// Home's search matches a folder). In a folder the notes matched by name
/// come before those its folder brought, and a zone or a folder with no
/// note left is left out.
pub fn layout<'a>(notes: &'a [Note<'a>], filter: &str) -> Vec<Zone<'a>> {
    let filter = filter.trim();
    let mut zones: BTreeMap<&str, BTreeMap<&str, Vec<Row>>> = BTreeMap::new();
    for note in notes {
        let (zone, folder) = place(note.path);
        let matched = find::first(&note.label, filter);
        let shown = filter.is_empty()
            || matched.is_some()
            || (!folder.is_empty() && find::word_start(folder, filter).is_some());
        if !shown {
            continue;
        }
        zones
            .entry(zone)
            .or_default()
            .entry(folder)
            .or_default()
            .push(Row { note, matched });
    }
    zones
        .into_iter()
        .map(|(zone, folders)| Zone {
            name: zone,
            folders: folders
                .into_iter()
                .map(|(folder, mut rows)| {
                    rows.sort_by_key(|row| {
                        (
                            !filter.is_empty() && row.matched.is_none(),
                            !row.note.title.starts_with('_'),
                            row.note.title.to_lowercase(),
                        )
                    });
                    Folder {
                        id: (!folder.is_empty()).then(|| folder_id(zone, folder)),
                        name: folder,
                        matched: find::word_start(folder, filter),
                        rows,
                    }
                })
                .collect(),
        })
        .collect()
}

/// The rows of `zones` in the order they are drawn, each with whether it
/// was matched by its name: the order the keys move through a filtered
/// sidebar in.
pub fn drawn<'z, 'a>(zones: &'z [Zone<'a>]) -> impl Iterator<Item = &'z Row<'a>> {
    zones
        .iter()
        .flat_map(|zone| &zone.folders)
        .flat_map(|folder| &folder.rows)
}

/// The note Enter opens in a filtered sidebar: the first drawn whose name
/// matched, else the first drawn.
pub fn first_match<'a>(zones: &[Zone<'a>]) -> Option<&'a str> {
    drawn(zones)
        .find(|row| row.matched.is_some())
        .or_else(|| drawn(zones).next())
        .map(|row| row.note.path)
}

/// The notes `filter` leaves, in the order the keys move through them, and
/// the place among them of the note at `keyed`, which the keys had
/// highlighted: `None` when it is no longer left. The notes change under a
/// filter when a sync adds or removes some.
pub fn rows_left<'a>(
    notes: &'a [Note<'a>],
    filter: &str,
    keyed: Option<&str>,
) -> (Vec<&'a Note<'a>>, Option<usize>) {
    let rows: Vec<&Note> = drawn(&layout(notes, filter)).map(|row| row.note).collect();
    let at = keyed.and_then(|path| rows.iter().position(|note| note.path == path));
    (rows, at)
}

/// Whether the sidebar draws the folder `id` open: every folder while the
/// filter holds text, else those `tree` holds. It only reads the tree, so
/// clearing the filter gives the folders back as they were.
pub fn drawn_open(tree: &Tree, id: &str, filtering: bool) -> bool {
    filtering || tree.is_open(id)
}

/// Whether showing the note at `shown` opens its folder, when `last` was the
/// note shown before: only when the note on show changes (a note opened,
/// Back or Forward, another tab). The same note shown again (a reload, a
/// sync) does not reopen a folder the user closed since.
pub fn opens_folder(last: Option<&str>, shown: &str) -> bool {
    last != Some(shown)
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
/// is made so, a character at a time. An id too long keeps its end: the
/// backend's ids end in a hash of the checkout's path
/// (`{folder name}-{8 hex}`), so two checkouts whose folder names start
/// alike still save apart.
fn saved_name(repo_id: &str) -> String {
    let long = repo_id.chars().count().saturating_sub(ID_CAP);
    let safe: String = repo_id
        .chars()
        .skip(long)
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
        let zones = layout(&notes, "  ");
        let names: Vec<&str> = zones.iter().map(|zone| zone.name).collect();
        assert_eq!(names, ["", "01-Core", "02-Flows"]);
        let core = &zones[1];
        assert_eq!(core.folders[0].id, None);
        assert_eq!(core.folders[1].id.as_deref(), Some("01-Core/b"));
        let titles: Vec<&str> = core.folders[1].rows.iter().map(|r| r.note.title).collect();
        assert_eq!(titles, ["_index", "alpha", "Zeta"]);
        assert!(drawn(&zones).all(|row| row.matched.is_none()));
    }

    /// The notes a filter leaves, in the order they are drawn, each with
    /// the text it matched in its label.
    fn filtered<'a>(notes: &'a [Note<'a>], filter: &str) -> Vec<(&'a str, Option<String>)> {
        let zones = layout(notes, filter);
        drawn(&zones)
            .map(|row| {
                (
                    row.note.path,
                    row.matched
                        .clone()
                        .map(|range| row.note.label[range].to_string()),
                )
            })
            .collect()
    }

    fn corpus() -> Vec<Note<'static>> {
        vec![
            note("_HOME.md", "_HOME"),
            note("01-Core/crates/cw-graph/Graph Module.md", "Graph Module"),
            note("01-Core/crates/cw-graph/Layout.md", "Layout"),
            note("01-Core/crates/cw-core/Paths.md", "Paths"),
            note("01-Core/crates/cw-core/Paragraph.md", "Paragraph"),
            note("02-Flows/Sync.md", "Sync"),
        ]
    }

    #[test]
    fn a_filter_keeps_the_notes_whose_name_or_folder_matches() {
        let notes = corpus();
        assert_eq!(
            filtered(&notes, " GRAPH "),
            [
                // "Paragraph" holds the text inside a word: a name may.
                (
                    "01-Core/crates/cw-core/Paragraph.md",
                    Some("graph".to_string())
                ),
                // In the folder that matched, the note matched by name
                // first, then the rest of the folder.
                (
                    "01-Core/crates/cw-graph/Graph Module.md",
                    Some("Graph".to_string())
                ),
                ("01-Core/crates/cw-graph/Layout.md", None),
            ]
        );
        // A folder matches only where a word of it starts.
        assert!(filtered(&notes, "ore").is_empty());
        assert_eq!(filtered(&notes, "core").len(), 2);
        // A zone with nothing left is not drawn, nor is a folder.
        let zones = layout(&notes, "sync");
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0].name, "02-Flows");
        assert!(layout(&notes, "zzz").is_empty(), "No notes match");
    }

    #[test]
    fn a_matched_folder_says_where_its_name_matched() {
        let notes = corpus();
        let zones = layout(&notes, "cw-g");
        let folder = &zones[0].folders[0];
        assert_eq!(folder.id.as_deref(), Some("01-Core/crates/cw-graph"));
        assert_eq!(&folder.name[folder.matched.clone().unwrap()], "cw-g");
    }

    #[test]
    fn enter_opens_the_first_note_matched_by_its_name() {
        let notes = corpus();
        // "cw-graph" brings "Layout" by its folder; "Graph Module" is
        // matched by its name and leads.
        let zones = layout(&notes, "graph m");
        assert_eq!(
            first_match(&zones),
            Some("01-Core/crates/cw-graph/Graph Module.md")
        );
        let zones = layout(&notes, "layout");
        assert_eq!(
            first_match(&zones),
            Some("01-Core/crates/cw-graph/Layout.md")
        );
        // With only folder matches, the first drawn.
        let zones = layout(&notes, "cw-core");
        assert_eq!(
            first_match(&zones),
            Some("01-Core/crates/cw-core/Paragraph.md")
        );
        assert_eq!(first_match(&layout(&notes, "zzz")), None);
    }

    #[test]
    fn filtering_does_not_change_the_remembered_folders() {
        let notes = corpus();
        let mut tree = Tree::default();
        tree.toggle("01-Core/crates/cw-core");
        let before = tree.clone();
        // While the filter holds text every folder left is drawn open, the
        // closed one too, and the tree is not written to.
        let zones = layout(&notes, "graph");
        let ids: Vec<String> = zones
            .iter()
            .flat_map(|zone| &zone.folders)
            .filter_map(|folder| folder.id.clone())
            .collect();
        assert!(ids.contains(&"01-Core/crates/cw-graph".to_string()));
        assert!(ids.iter().all(|id| drawn_open(&tree, id, true)));
        assert_eq!(tree, before);
        // Clearing the filter gives the folders back as they were.
        assert!(!drawn_open(&tree, "01-Core/crates/cw-graph", false));
        assert!(drawn_open(&tree, "01-Core/crates/cw-core", false));
        assert_eq!(tree.to_text(), "01-Core/crates/cw-core");
    }

    #[test]
    fn the_filtered_rows_follow_the_notes_and_keep_the_highlighted_one() {
        let notes = corpus();
        fn paths<'a>(rows: &[&Note<'a>]) -> Vec<&'a str> {
            rows.iter().map(|note| note.path).collect()
        }
        let layout_md = "01-Core/crates/cw-graph/Layout.md";
        let (rows, at) = rows_left(&notes, "graph", Some(layout_md));
        assert_eq!(rows.len(), 3);
        assert_eq!(at, Some(2));
        // A sync removed "Paragraph": the rows are those left now, and the
        // highlighted note keeps the highlight where it has moved to.
        let synced: Vec<Note> = corpus()
            .into_iter()
            .filter(|note| note.title != "Paragraph")
            .collect();
        let (rows, at) = rows_left(&synced, "graph", Some(layout_md));
        assert_eq!(
            paths(&rows),
            [
                "01-Core/crates/cw-graph/Graph Module.md",
                "01-Core/crates/cw-graph/Layout.md"
            ]
        );
        assert_eq!(at, Some(1));
        // A highlighted note that is gone leaves no highlight.
        let synced: Vec<Note> = corpus()
            .into_iter()
            .filter(|note| note.title != "Layout")
            .collect();
        assert_eq!(rows_left(&synced, "graph", Some(layout_md)).1, None);
        // Nothing highlighted stays so; a note of another repository is not
        // found among these.
        assert_eq!(rows_left(&notes, "graph", None).1, None);
        assert_eq!(rows_left(&notes, "graph", Some("Other/x/Graph.md")).1, None);
    }

    #[test]
    fn a_folder_opens_when_the_note_on_show_changes() {
        // The first note shown, and each other note after it, open theirs.
        assert!(opens_folder(None, "01-Core/b/Zeta.md"));
        assert!(opens_folder(Some("01-Core/b/Zeta.md"), "01-Core/a/One.md"));
        // Back to a note shown before another one opens it again.
        assert!(opens_folder(Some("01-Core/a/One.md"), "01-Core/b/Zeta.md"));
        // The same note shown again (a reload, a sync) does not.
        assert!(!opens_folder(
            Some("01-Core/b/Zeta.md"),
            "01-Core/b/Zeta.md"
        ));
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
        // Two checkouts whose long folder names start alike differ in the
        // hash at the end of their ids, which the name keeps.
        let folder = "x".repeat(150);
        let (one, two) = (format!("{folder}-1a2b3c4d"), format!("{folder}-9f8e7d6c"));
        assert_ne!(saved_name(&one), saved_name(&two));
        assert!(saved_name(&one).ends_with("-1a2b3c4d"));
        assert_eq!(saved_name(&one).len(), SAVED.len() + ID_CAP);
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
