//! The sidebar's tree of notes: how the notes of a repository are grouped,
//! and which of its folders are open.
//!
//! A note's vault path names its zone (the first folder, such as `01-Core`)
//! and the folders below the zone it sits in. The sidebar draws a zone as a
//! heading, the notes directly in it as rows, and the folders below it as a
//! tree. A folder is known by its vault path, `<zone>/<folder>/<folder>`.
//! A folder that holds nothing but one other folder is one row with it
//! (`evals / fixtures`), so no click opens a folder onto a single folder.
//!
//! [`Tree`] keeps the set of folders that are **open**. A folder that is not
//! in it is closed, so a folder that appears later, as notes are written,
//! starts closed, as every folder did before the app kept the set; and the
//! folders of the note that is opened are added (`reveal`), so a folder
//! starts open when it holds the note on show.
//!
//! The same notes by feature are `sidebar_features`, which builds the same
//! [`Zone`]s: everything here but [`layout`] works on both, and the one set
//! holds the open folders of both, whose ids never meet.
//!
//! "Remember which folders are collapsed" (Settings → Appearance, on unless
//! `remember_folders.txt` says `off`) keeps the set of each repository in a
//! file of its own, `sidebar_folders-<repo id>.txt`, one folder id per line
//! after the line [`NESTED`] (`prefs`). A file without that line is of a
//! version that drew every folder at the top: what it says is open shows
//! only with the folders around it open too, so they are opened with it. The
//! line is no folder id, so an older version reads the file as its own. With
//! the setting off nothing is read or written, and the files already written
//! stay.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::icons::Tinted;
use crate::{find, prefs};

/// The setting that says whether the open folders are kept between runs.
const REMEMBER: &str = "remember_folders";
/// The start of the name of the setting that holds a repository's set.
const SAVED: &str = "sidebar_folders-";
/// The first line of a set saved by a version that nests the folders.
const NESTED: &str = "nested";
/// The zone of the folder behind the scenes, which has no heading.
pub const BACKSTAGE: &str = "behind";
/// The id of that folder. The folders in it have their vault path after
/// `behind/`, so that one that is half there, as `agent/tools/evals` is in
/// `agent`, opens in each place by itself.
pub const BACKSTAGE_ID: &str = "behind/the scenes";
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
    /// It is about code that is no part of the product: it is drawn in the
    /// last folder of the list, [`BACKSTAGE_ID`].
    pub backstage: bool,
    /// It comes first among the notes of its folder.
    pub leads: bool,
}

impl Note<'_> {
    /// Whether it is a map: a folder's overview, or the map of the wiki.
    pub fn is_map(&self) -> bool {
        self.title.starts_with('_')
    }
}

/// What a zone or a folder holds, in the order it is drawn: `before`, then
/// `folders`, then `after`, then `rest`.
#[derive(Default)]
pub struct Content<'a> {
    /// The overviews; while a filter holds text, every note it leaves here.
    pub before: Vec<Row<'a>>,
    pub folders: Vec<Folder<'a>>,
    pub after: Vec<Row<'a>>,
    /// The folder under the notes that holds those a long list leaves out.
    pub rest: Option<Box<Folder<'a>>>,
}

/// What a folder's row stands for, which its icon says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    /// The folder behind the scenes.
    Backstage,
    /// A feature, with its icon. Its row also opens its page.
    Feature(Tinted),
    /// The notes that a long list leaves out.
    More,
}

/// The notes of one zone.
pub struct Zone<'a> {
    /// The zone's folder name; empty for the notes at the vault's root.
    pub name: &'a str,
    pub content: Content<'a>,
}

/// One folder's row, and what it opens.
pub struct Folder<'a> {
    pub kind: Kind,
    /// The folder's id, `<zone>/<folder>`; of a row that joins several, the
    /// innermost's.
    pub id: String,
    /// The ids of the folders around it that the row joins with it.
    pub joined: Vec<String>,
    /// What its row says: its own name, or the joined names.
    pub name: String,
    /// Where a filter's text is in `name`.
    pub matched: Option<Range<usize>>,
    /// How many notes it holds at any depth, its overviews not counted.
    pub notes: usize,
    pub content: Content<'a>,
}

/// A note's row.
pub struct Row<'a> {
    pub note: &'a Note<'a>,
    /// What the row says in place of the note's label: the overview of a
    /// folder that is joined into the row above it, `evals overview`.
    pub renamed: Option<String>,
    /// Where a filter's text is in what the row says; `None` without a
    /// filter, or when the row is shown because its folder matched.
    pub matched: Option<Range<usize>>,
}

impl Row<'_> {
    pub fn label(&self) -> &str {
        self.renamed.as_deref().unwrap_or(&self.note.label)
    }
}

/// Where the note at `path` is drawn: its zone, and its folder below the
/// zone, empty when it lies directly in the zone.
pub fn place(path: &str) -> (&str, &str) {
    match path.split_once('/') {
        Some((zone, rest)) => (zone, rest.rsplit_once('/').map_or("", |(folder, _)| folder)),
        None => ("", ""),
    }
}

/// The ids of the folder the note at `path` is drawn in and of every folder
/// around it, the outermost first. None when it lies directly in a zone.
fn folders_of(path: &str) -> impl Iterator<Item = &str> {
    let (zone, folder) = place(path);
    let end = if folder.is_empty() {
        0
    } else {
        zone.len() + 1 + folder.len()
    };
    around(&path[..end])
}

/// The folder `id` and the folders around it, the outermost first: the zone
/// is no folder.
fn around(id: &str) -> impl Iterator<Item = &str> {
    id.match_indices('/')
        .skip(1)
        .map(|(at, _)| &id[..at])
        .chain((!id.is_empty()).then_some(id))
}

/// The id of the folder `id` of the vault behind the scenes.
fn behind(id: &str) -> String {
    format!("{BACKSTAGE}/{id}")
}

/// The folder of the vault the row `folder` stands for, and whether the row
/// is behind the scenes. Of the folders it joins it is the innermost: the
/// others may hold more than the row shows, which a filter or the other side
/// of the scenes hides. `None` for the row that holds them all.
pub fn vault_folder<'f>(folder: &'f Folder) -> Option<(&'f str, bool)> {
    let id = folder.id.as_str();
    match id.strip_prefix("behind/") {
        Some(_) if id == BACKSTAGE_ID => None,
        Some(inner) => Some((inner, true)),
        None => Some((id, false)),
    }
}

/// A folder while the tree is put together.
#[derive(Default)]
struct Node<'a> {
    rows: Vec<Row<'a>>,
    folders: BTreeMap<&'a str, Node<'a>>,
}

impl<'a> Node<'a> {
    /// Put `row` into the folder `folder` below this one, itself when empty.
    fn place(&mut self, folder: &'a str, row: Row<'a>) {
        let mut node = self;
        for part in folder.split('/').filter(|part| !part.is_empty()) {
            node = node.folders.entry(part).or_default();
        }
        node.rows.push(row);
    }

    /// What it holds, as the sidebar draws it. `id` is its own.
    fn content(self, id: &str, filter: &str) -> Content<'a> {
        let mut rows = self.rows;
        // The map leads, then the notes a filter matched by name, then those
        // their folder brought.
        rows.sort_by_cached_key(|row| {
            (
                !row.note.is_map(),
                !filter.is_empty() && row.matched.is_none(),
                !row.note.leads,
                row.note.title.to_lowercase(),
            )
        });
        let maps = if filter.is_empty() {
            rows.partition_point(|row| row.note.is_map())
        } else {
            rows.len()
        };
        let after = rows.split_off(maps);
        Content {
            before: rows,
            folders: self
                .folders
                .into_iter()
                .map(|(name, node)| node.folder(format!("{id}/{name}"), name, filter))
                .collect(),
            after,
            rest: None,
        }
    }

    /// Its row in the folder around it, joined with the folders below it as
    /// long as each holds nothing but the next.
    fn folder(mut self, mut id: String, name: &str, filter: &str) -> Folder<'a> {
        let mut name = name.to_string();
        let mut joined = Vec::new();
        let mut overviews = Vec::new();
        while self.folders.len() == 1
            && self.rows.iter().all(|row| row.note.is_map())
            && let Some((inner, node)) = self.folders.pop_first()
        {
            // Its overview would say nothing but "Overview" under a row that
            // stands for two folders.
            let own = id.rsplit('/').next().unwrap_or(&id);
            overviews.extend(self.rows.into_iter().map(|row| {
                let label = crate::names::overview_label(own);
                Row {
                    matched: row.matched.and_then(|_| find::first(&label, filter)),
                    renamed: Some(label),
                    note: row.note,
                }
            }));
            joined.push(id.clone());
            id = format!("{id}/{inner}");
            name = format!("{name} / {inner}");
            self = node;
        }
        let mut content = self.content(&id, filter);
        content.before.extend(overviews);
        Folder {
            kind: Kind::Folder,
            matched: find::word_start(&name, filter),
            notes: content.notes(),
            id,
            joined,
            name,
            content,
        }
    }
}

impl<'a> Content<'a> {
    /// Its folders, in the order they are drawn.
    pub fn every_folder(&self) -> impl Iterator<Item = &Folder<'a>> {
        self.folders.iter().chain(self.rest.as_deref())
    }

    /// How many notes it holds at any depth, the maps not counted.
    pub fn notes(&self) -> usize {
        let rows = self.before.iter().chain(&self.after);
        rows.filter(|row| !row.note.is_map()).count()
            + self.every_folder().map(|f| f.notes).sum::<usize>()
    }

    /// Its rows at any depth, in the order they are drawn with every folder
    /// open.
    fn rows<'z>(&'z self, out: &mut Vec<&'z Row<'a>>) {
        out.extend(&self.before);
        for folder in &self.folders {
            folder.content.rows(out);
        }
        out.extend(&self.after);
        if let Some(rest) = &self.rest {
            rest.content.rows(out);
        }
    }

    fn ids<'z>(&'z self, out: &mut Vec<&'z str>) {
        for folder in self.every_folder() {
            out.extend(folder.joined.iter().map(String::as_str));
            out.push(&folder.id);
            folder.content.ids(out);
        }
    }
}

/// The row of `note` while `filter` (trimmed) is typed: `None` when its label
/// does not hold the text and no folder around it is `named` by it.
pub fn row<'a>(note: &'a Note<'a>, filter: &str, named: bool) -> Option<Row<'a>> {
    let matched = find::first(&note.label, filter);
    (filter.is_empty() || named || matched.is_some()).then_some(Row {
        note,
        renamed: None,
        matched,
    })
}

/// `rows`, each with the folder it lies in below the folder `id`, as that
/// folder draws them.
pub fn nested<'a>(
    id: &str,
    rows: impl IntoIterator<Item = (&'a str, Row<'a>)>,
    filter: &str,
) -> Content<'a> {
    let mut node = Node::default();
    for (folder, row) in rows {
        node.place(folder, row);
    }
    node.content(id, filter)
}

/// `notes` grouped by zone and folder, each in the order the sidebar draws
/// them: zones and folders by name, and in a folder the maps (whose titles
/// start with `_`) first, then its folders, then the rest by title.
///
/// With a `filter` (trimmed, not empty) only the notes it matches are
/// left, ignoring case: those whose label holds it, and those whose path
/// below the zone has a word that starts with it (`find::word_start`, as
/// Home's search matches a folder). In a folder its map comes first, then
/// the notes matched by name, then those its folder brought, all of them before its folders, and
/// a zone or a folder with no note left is left out.
///
/// The notes behind the scenes are in one folder at the end, in the zone
/// [`BACKSTAGE`], with their own folders in it.
pub fn layout<'a>(notes: &'a [Note<'a>], filter: &str) -> Vec<Zone<'a>> {
    let filter = filter.trim();
    let mut zones: BTreeMap<&str, Node> = BTreeMap::new();
    let mut behind = Node::default();
    for note in notes {
        let (zone, folder) = place(note.path);
        let named = find::word_start(folder, filter).is_some();
        let Some(row) = row(note, filter, named) else {
            continue;
        };
        let node = if note.backstage {
            &mut behind
        } else {
            zones.entry(zone).or_default()
        };
        node.place(folder, row);
    }
    let mut zones: Vec<Zone> = zones
        .into_iter()
        .map(|(name, node)| Zone {
            name,
            content: node.content(name, filter),
        })
        .collect();
    // A folder there is of `01-Core`; the flows of its programs are not.
    let content = behind.content("behind/01-Core", filter);
    if content.notes() > 0 {
        zones.push(Zone {
            name: BACKSTAGE,
            content: Content {
                folders: vec![Folder {
                    kind: Kind::Backstage,
                    id: BACKSTAGE_ID.to_string(),
                    joined: Vec::new(),
                    name: crate::names::BACKSTAGE.to_string(),
                    matched: None,
                    notes: content.notes(),
                    content,
                }],
                ..Content::default()
            },
        });
    }
    zones
}

/// The rows of `zones` in the order they are drawn with every folder open:
/// the order the keys move through a filtered sidebar in.
pub fn drawn<'z, 'a>(zones: &'z [Zone<'a>]) -> Vec<&'z Row<'a>> {
    let mut rows = Vec::new();
    for zone in zones {
        zone.content.rows(&mut rows);
    }
    rows
}

/// The ids of every folder of `zones`, those joined into one row each by
/// itself.
pub fn folder_ids<'z>(zones: &'z [Zone]) -> Vec<&'z str> {
    let mut ids = Vec::new();
    for zone in zones {
        zone.content.ids(&mut ids);
    }
    ids
}

/// The ids of the folders around the row of the note at `path`, the
/// innermost first; `None` when `zones` have no row for it.
pub fn way_to<'z>(zones: &'z [Zone], path: &str) -> Option<Vec<&'z str>> {
    fn within<'z>(content: &'z Content<'_>, path: &str) -> Option<Vec<&'z str>> {
        let mut rows = content.before.iter().chain(&content.after);
        if rows.any(|row| row.note.path == path) {
            return Some(Vec::new());
        }
        content.every_folder().find_map(|folder| {
            let mut way = within(&folder.content, path)?;
            way.push(&folder.id);
            way.extend(folder.joined.iter().map(String::as_str));
            Some(way)
        })
    }
    zones.iter().find_map(|zone| within(&zone.content, path))
}

/// The note Enter opens in a filtered sidebar: the first drawn whose name
/// matched, else the first drawn.
pub fn first_match<'a>(zones: &[Zone<'a>]) -> Option<&'a str> {
    let rows = drawn(zones);
    rows.iter()
        .find(|row| row.matched.is_some())
        .or(rows.first())
        .map(|row| row.note.path)
}

/// The notes a filter leaves in `zones`, in the order the keys move through
/// them, and the place among them of the note at `keyed`, which the keys had
/// highlighted: `None` when it is no longer left. The notes change under a
/// filter when a sync adds or removes some.
pub fn rows_left<'a>(
    zones: &[Zone<'a>],
    keyed: Option<&str>,
) -> (Vec<&'a Note<'a>>, Option<usize>) {
    let rows: Vec<&Note> = drawn(zones).into_iter().map(|row| row.note).collect();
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

    /// Open the folder `id` when it is closed, close it when it is open, and
    /// with it the folders `joined` into its row: should one of them get a
    /// row of its own later, it is as the user left it.
    pub fn toggle(&mut self, id: &str, joined: &[String]) {
        let row = joined.iter().map(String::as_str).chain([id]);
        if self.is_open(id) {
            row.for_each(|id| {
                self.open.remove(id);
            });
        } else {
            self.open.extend(row.map(str::to_string));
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

    /// The set as it is saved: [`NESTED`], then one folder id per line.
    pub fn to_text(&self) -> String {
        let mut text = NESTED.to_string();
        for id in &self.open {
            text.push('\n');
            text.push_str(id);
        }
        text
    }

    /// The set `text` saved. A line that is no folder id (blank, or without
    /// a zone and a folder) is left out; an id of a folder that is gone is
    /// kept, and names nothing the sidebar draws. In a text without the line
    /// [`NESTED`] each folder stood at the top: those around it are opened
    /// too, so that what was open still shows.
    pub fn from_text(text: &str) -> Self {
        let lines = || text.lines().map(str::trim);
        let nested = lines().any(|line| line == NESTED);
        let ids = lines().filter(|line| {
            line.split_once('/')
                .is_some_and(|(zone, folder)| !zone.is_empty() && !folder.is_empty())
        });
        let mut open = BTreeSet::new();
        for id in ids {
            if nested {
                open.insert(id.to_string());
            } else {
                // Or it is behind the scenes now, and open there.
                open.extend(around(id).map(behind));
                open.extend(around(id).map(str::to_string));
            }
        }
        Self { open }
    }

    /// Open the folder of the note at `path` and the folders around it, so
    /// that its row shows. Whether that changed anything: a note directly in
    /// a zone, or one whose folders are open, changes nothing. `backstage`
    /// says that it is drawn behind the scenes.
    pub fn reveal(&mut self, path: &str, backstage: bool) -> bool {
        if !backstage {
            return self.expand_all(folders_of(path));
        }
        let inner: Vec<String> = folders_of(path).map(behind).collect();
        self.expand_all(
            [BACKSTAGE_ID]
                .into_iter()
                .chain(inner.iter().map(String::as_str)),
        )
    }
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
            backstage: false,
            leads: false,
        }
    }

    #[test]
    fn a_note_is_placed_by_its_zone_and_its_folder_below_it() {
        assert_eq!(place("_HOME.md"), ("", ""));
        assert_eq!(place("01-Core/_index.md"), ("01-Core", ""));
        assert_eq!(
            place("01-Core/crates/cl-core/Paths.md"),
            ("01-Core", "crates/cl-core")
        );
        assert_eq!(folders_of("_HOME.md").count(), 0);
        assert_eq!(folders_of("01-Core/_index.md").count(), 0);
        assert_eq!(
            folders_of("01-Core/crates/cl-core/Paths.md").collect::<Vec<_>>(),
            ["01-Core/crates", "01-Core/crates/cl-core"]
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
        let core = &zones[1].content;
        assert_eq!(core.before[0].note.path, "01-Core/_index.md");
        assert_eq!(core.folders[0].id, "01-Core/b");
        let titles: Vec<&str> = drawn(&zones[1..2]).iter().map(|r| r.note.title).collect();
        assert_eq!(titles, ["_index", "_index", "alpha", "Zeta"]);
        assert!(drawn(&zones).iter().all(|row| row.matched.is_none()));
    }

    /// The notes a filter leaves, in the order they are drawn, each with
    /// the text it matched in its label.
    fn filtered<'a>(notes: &'a [Note<'a>], filter: &str) -> Vec<(&'a str, Option<String>)> {
        let zones = layout(notes, filter);
        drawn(&zones)
            .into_iter()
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
            note("01-Core/crates/cl-graph/Graph Module.md", "Graph Module"),
            note("01-Core/crates/cl-graph/Layout.md", "Layout"),
            note("01-Core/crates/cl-core/Paths.md", "Paths"),
            note("01-Core/crates/cl-core/Paragraph.md", "Paragraph"),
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
                    "01-Core/crates/cl-core/Paragraph.md",
                    Some("graph".to_string())
                ),
                // In the folder that matched, the note matched by name
                // first, then the rest of the folder.
                (
                    "01-Core/crates/cl-graph/Graph Module.md",
                    Some("Graph".to_string())
                ),
                ("01-Core/crates/cl-graph/Layout.md", None),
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
    fn a_filter_leaves_the_map_of_a_folder_first() {
        let notes = [
            note("01-Core/graph/_index.md", "_index"),
            note("01-Core/graph/Edge.md", "Edge"),
            note("01-Core/graph/Graph Module.md", "Graph Module"),
        ];
        let paths: Vec<&str> = filtered(&notes, "graph").iter().map(|(p, _)| *p).collect();
        assert_eq!(
            paths,
            [
                "01-Core/graph/_index.md",
                "01-Core/graph/Graph Module.md",
                "01-Core/graph/Edge.md"
            ]
        );
        // Enter still opens what the name matched.
        let zones = layout(&notes, "graph");
        assert_eq!(first_match(&zones), Some("01-Core/graph/Graph Module.md"));
    }

    #[test]
    fn a_matched_folder_says_where_its_name_matched() {
        let notes = corpus();
        let zones = layout(&notes, "cl-g");
        // Only `cl-graph` is left below `crates`, so the two are one row.
        let folder = &zones[0].content.folders[0];
        assert_eq!(folder.id, "01-Core/crates/cl-graph");
        assert_eq!(folder.name, "crates / cl-graph");
        assert_eq!(&folder.name[folder.matched.clone().unwrap()], "cl-g");
        // What is done to the row is done to that folder, not to the others
        // of `crates`, which the filter hides.
        assert_eq!(
            vault_folder(folder),
            Some(("01-Core/crates/cl-graph", false))
        );
    }

    #[test]
    fn enter_opens_the_first_note_matched_by_its_name() {
        let notes = corpus();
        // "cl-graph" brings "Layout" by its folder; "Graph Module" is
        // matched by its name and leads.
        let zones = layout(&notes, "graph m");
        assert_eq!(
            first_match(&zones),
            Some("01-Core/crates/cl-graph/Graph Module.md")
        );
        let zones = layout(&notes, "layout");
        assert_eq!(
            first_match(&zones),
            Some("01-Core/crates/cl-graph/Layout.md")
        );
        // With only folder matches, the first drawn.
        let zones = layout(&notes, "cl-core");
        assert_eq!(
            first_match(&zones),
            Some("01-Core/crates/cl-core/Paragraph.md")
        );
        assert_eq!(first_match(&layout(&notes, "zzz")), None);
    }

    #[test]
    fn filtering_does_not_change_the_remembered_folders() {
        let notes = corpus();
        let mut tree = Tree::default();
        tree.toggle("01-Core/crates/cl-core", &[]);
        let before = tree.clone();
        // While the filter holds text every folder left is drawn open, the
        // closed one too, and the tree is not written to.
        let zones = layout(&notes, "graph");
        let ids = folder_ids(&zones);
        assert!(ids.contains(&"01-Core/crates/cl-graph"));
        assert!(ids.iter().all(|id| drawn_open(&tree, id, true)));
        assert_eq!(tree, before);
        // Clearing the filter gives the folders back as they were.
        assert!(!drawn_open(&tree, "01-Core/crates/cl-graph", false));
        assert!(drawn_open(&tree, "01-Core/crates/cl-core", false));
        assert_eq!(tree.to_text(), "nested\n01-Core/crates/cl-core");
    }

    #[test]
    fn the_filtered_rows_follow_the_notes_and_keep_the_highlighted_one() {
        let notes = corpus();
        fn paths<'a>(rows: &[&Note<'a>]) -> Vec<&'a str> {
            rows.iter().map(|note| note.path).collect()
        }
        let layout_md = "01-Core/crates/cl-graph/Layout.md";
        let (rows, at) = rows_left(&layout(&notes, "graph"), Some(layout_md));
        assert_eq!(rows.len(), 3);
        assert_eq!(at, Some(2));
        // A sync removed "Paragraph": the rows are those left now, and the
        // highlighted note keeps the highlight where it has moved to.
        let synced: Vec<Note> = corpus()
            .into_iter()
            .filter(|note| note.title != "Paragraph")
            .collect();
        let (rows, at) = rows_left(&layout(&synced, "graph"), Some(layout_md));
        assert_eq!(
            paths(&rows),
            [
                "01-Core/crates/cl-graph/Graph Module.md",
                "01-Core/crates/cl-graph/Layout.md"
            ]
        );
        assert_eq!(at, Some(1));
        // A highlighted note that is gone leaves no highlight.
        let synced: Vec<Note> = corpus()
            .into_iter()
            .filter(|note| note.title != "Layout")
            .collect();
        assert_eq!(
            rows_left(&layout(&synced, "graph"), Some(layout_md)).1,
            None
        );
        // Nothing highlighted stays so; a note of another repository is not
        // found among these.
        let zones = layout(&notes, "graph");
        assert_eq!(rows_left(&zones, None).1, None);
        assert_eq!(rows_left(&zones, Some("Other/x/Graph.md")).1, None);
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
        tree.toggle("01-Core/b", &[]);
        assert!(tree.is_open("01-Core/b"));
        tree.toggle("01-Core/b", &[]);
        assert!(!tree.is_open("01-Core/b"));
        // A folder nobody named stays closed.
        assert!(!tree.is_open("nowhere/at all"));
    }

    #[test]
    fn collapse_all_closes_every_folder_and_expand_all_opens_those_listed() {
        let notes = [
            note("01-Core/a/One.md", "One"),
            note("01-Core/b/c/Two.md", "Two"),
            note("01-Core/_index.md", "_index"),
            note("02-Flows/x/Three.md", "Three"),
        ];
        let zones = layout(&notes, "");
        let ids = folder_ids(&zones);
        // `b` is joined into the row of `c`, and is a folder all the same.
        assert_eq!(ids, ["01-Core/a", "01-Core/b", "01-Core/b/c", "02-Flows/x"]);
        let mut tree = Tree::default();
        tree.reveal("01-Core/a/One.md", false);
        assert!(tree.expand_all(ids.iter().copied()));
        assert!(ids.iter().all(|id| tree.is_open(id)));
        assert!(!tree.expand_all(ids.iter().copied()), "no change");
        assert!(tree.collapse_all());
        // The folder of the note on show closes too.
        assert!(ids.iter().all(|id| !tree.is_open(id)));
        assert!(!tree.collapse_all(), "nothing left to close");
    }

    #[test]
    fn the_saved_text_reads_back_the_same_set() {
        let mut tree = Tree::default();
        tree.toggle("01-Core/b", &[]);
        tree.toggle("02-Flows/x y/z", &[]);
        let text = tree.to_text();
        assert_eq!(text, "nested\n01-Core/b\n02-Flows/x y/z");
        assert_eq!(Tree::from_text(&text), tree);
        assert_eq!(Tree::from_text(""), Tree::default());
    }

    #[test]
    fn lines_that_are_no_folder_are_ignored() {
        let tree = Tree::from_text("\r\n  01-Core/b \r\nloose\n/b\n01-Core/\n\n");
        assert_eq!(tree.to_text(), "nested\n01-Core/b\nbehind/01-Core/b");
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
            saved_name("codelore-1a2b3c"),
            "sidebar_folders-codelore-1a2b3c"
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
        assert!(tree.reveal("01-Core/b/Zeta.md", false));
        assert!(tree.is_open("01-Core/b"));
        assert!(!tree.reveal("01-Core/b/alpha.md", false), "already open");
        // A note directly in a zone, or at the root, has no folder.
        assert!(!tree.reveal("01-Core/_index.md", false));
        assert!(!tree.reveal("_HOME.md", false));
    }

    /// The folders of `content` as an outline: each row's name and count,
    /// indented by its depth.
    fn outline(content: &Content, depth: usize, out: &mut Vec<String>) {
        for folder in &content.folders {
            out.push(format!(
                "{}{} {}",
                "  ".repeat(depth),
                folder.name,
                folder.notes
            ));
            outline(&folder.content, depth + 1, out);
        }
    }

    fn agent() -> Vec<Note<'static>> {
        vec![
            note("01-Core/agent/Thread.md", "Thread"),
            note("01-Core/agent/_index.md", "_index"),
            note("01-Core/agent/tools/Edit.md", "Edit"),
            note("01-Core/agent/tools/evals/_index.md", "_index"),
            note("01-Core/agent/tools/evals/fixtures/_index.md", "_index"),
            note("01-Core/agent/tools/evals/fixtures/blink/A.md", "A"),
            note("01-Core/agent/tools/evals/fixtures/wasm/B.md", "B"),
        ]
    }

    #[test]
    fn folders_nest_and_a_folder_with_one_folder_is_one_row_with_it() {
        let notes = agent();
        let zones = layout(&notes, "");
        let mut rows = Vec::new();
        outline(&zones[0].content, 0, &mut rows);
        assert_eq!(
            rows,
            [
                "agent 4",
                "  tools 3",
                "    evals / fixtures 2",
                "      blink 1",
                "      wasm 1"
            ]
        );
        let agent = &zones[0].content.folders[0];
        // The overview, then the folders, then the notes.
        assert_eq!(agent.content.before[0].note.title, "_index");
        assert_eq!(agent.content.after[0].note.title, "Thread");
        let joined = &agent.content.folders[0].content.folders[0];
        assert_eq!(joined.id, "01-Core/agent/tools/evals/fixtures");
        assert_eq!(joined.joined, ["01-Core/agent/tools/evals"]);
        // Both overviews can be reached, and they can be told apart.
        let labels: Vec<&str> = joined.content.before.iter().map(Row::label).collect();
        assert_eq!(labels, ["_index", "evals overview"]);
    }

    #[test]
    fn a_joined_row_opens_and_closes_every_folder_it_stands_for() {
        let notes = agent();
        let zones = layout(&notes, "");
        let row = &zones[0].content.folders[0].content.folders[0]
            .content
            .folders[0];
        let mut tree = Tree::default();
        tree.toggle(&row.id, &row.joined);
        assert!(tree.is_open("01-Core/agent/tools/evals"));
        assert!(tree.is_open("01-Core/agent/tools/evals/fixtures"));
        tree.toggle(&row.id, &row.joined);
        assert_eq!(tree, Tree::default());
        // The upper one was left open before the two became one row.
        tree.toggle("01-Core/agent/tools/evals", &[]);
        tree.toggle(&row.id, &row.joined);
        assert!(tree.is_open(&row.id));
    }

    #[test]
    fn folders_saved_open_by_an_older_version_still_show() {
        // Each folder had a row at the top there: this one showed though
        // `agent` was closed.
        let tree = Tree::from_text("01-Core/agent/tools\n02-Flows/x");
        assert!(tree.is_open("01-Core/agent/tools"));
        assert!(tree.is_open("01-Core/agent"));
        assert!(tree.is_open("02-Flows/x"));
        // What this version saves is taken as it is: a folder open inside a
        // closed one stays inside it.
        let text = "nested\n01-Core/agent/tools";
        let tree = Tree::from_text(text);
        assert!(!tree.is_open("01-Core/agent"));
        assert_eq!(tree.to_text(), text);
    }

    #[test]
    fn a_filter_finds_a_folder_by_its_path() {
        let notes = agent();
        let zones = layout(&notes, "tools/evals");
        assert_eq!(drawn(&zones).len(), 4);
        // Every row it leaves is drawn before the folders of its folder.
        let notes = [
            note("01-Core/graph/Zeta.md", "Zeta"),
            note("01-Core/graph/draw/Graph Line.md", "Graph Line"),
        ];
        let titles: Vec<&str> = drawn(&layout(&notes, "graph"))
            .iter()
            .map(|row| row.note.title)
            .collect();
        assert_eq!(titles, ["Zeta", "Graph Line"]);
    }

    #[test]
    fn what_is_behind_the_scenes_is_one_folder_at_the_end() {
        let behind = |path: &'static str, title: &'static str| Note {
            backstage: true,
            ..note(path, title)
        };
        let notes = [
            note("01-Core/agent/Thread.md", "Thread"),
            note("05-Operations/Build.md", "Build"),
            behind("01-Core/agent/tools/evals/Before.md", "Before"),
            behind("01-Core/benches/_index.md", "_index"),
            behind("01-Core/benches/Draw.md", "Draw"),
            behind(
                "00-Architecture/benches Startup Flow.md",
                "benches Startup Flow",
            ),
        ];
        let zones = layout(&notes, "");
        let names: Vec<&str> = zones.iter().map(|zone| zone.name).collect();
        assert_eq!(names, ["01-Core", "05-Operations", BACKSTAGE]);
        let mut rows = Vec::new();
        outline(&zones[2].content, 0, &mut rows);
        assert_eq!(
            rows,
            [
                "Behind The Scenes 3",
                "  agent / tools / evals 1",
                "  benches 1"
            ]
        );
        let all = &zones[2].content.folders[0];
        assert_eq!(all.content.after[0].note.title, "benches Startup Flow");
        assert_eq!(vault_folder(all), None);
        assert_eq!(
            vault_folder(&all.content.folders[0]),
            Some(("01-Core/agent/tools/evals", true))
        );
        assert_eq!(
            vault_folder(&zones[0].content.folders[0]),
            Some(("01-Core/agent", false))
        );

        // It starts closed, and opens for the note on show.
        let mut tree = Tree::default();
        assert!(!tree.is_open(BACKSTAGE_ID));
        assert!(tree.reveal("01-Core/benches/Draw.md", true));
        assert!(tree.is_open(BACKSTAGE_ID));
        assert!(tree.is_open(&all.content.folders[1].id));
        // `agent` opens in each place by itself.
        tree.reveal("01-Core/agent/Thread.md", false);
        assert!(tree.is_open("01-Core/agent"));
        assert!(!tree.is_open(&all.content.folders[0].id));
        assert_eq!(Tree::from_text(&tree.to_text()), tree);
        // A folder an older version saved open is open there too.
        let old = Tree::from_text("01-Core/benches");
        assert!(old.is_open(&all.content.folders[1].id));
        assert!(!old.is_open(BACKSTAGE_ID));
    }

    #[test]
    fn the_way_to_a_note_names_every_folder_around_it() {
        let notes = agent();
        let zones = layout(&notes, "");
        let mut way = way_to(&zones, "01-Core/agent/tools/evals/fixtures/blink/A.md").unwrap();
        way.reverse();
        assert_eq!(
            way,
            [
                "01-Core/agent",
                "01-Core/agent/tools",
                "01-Core/agent/tools/evals",
                "01-Core/agent/tools/evals/fixtures",
                "01-Core/agent/tools/evals/fixtures/blink"
            ]
        );
        assert_eq!(way_to(&zones, "01-Core/agent/Gone.md"), None);
    }

    #[test]
    fn the_flow_that_starts_the_app_comes_first() {
        let mut notes = vec![
            note("00-Architecture/_index.md", "_index"),
            note("00-Architecture/cli Startup Flow.md", "cli Startup Flow"),
            note("00-Architecture/zed Startup Flow.md", "zed Startup Flow"),
        ];
        notes[2].leads = true;
        let zones = layout(&notes, "");
        let titles: Vec<&str> = drawn(&zones).iter().map(|row| row.note.title).collect();
        assert_eq!(titles, ["_index", "zed Startup Flow", "cli Startup Flow"]);
    }
}
