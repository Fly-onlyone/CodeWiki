//! Suites: the groups of test files that get a note of their own.
//!
//! A test file kept apart from the code belongs to one unit and, inside it,
//! to the outermost test folder it stands in (`tests`, `__tests__`, a C#
//! `*.Tests` project, ...), or to the tests beside the unit's code, such as
//! Go's `_test.go` files. A test target with many tests in a folder of
//! other test files gets a suite of its own. A target is one test file, or,
//! in Rust, a file `tests/<stem>.rs` (or `tests/<stem>/main.rs`) with the
//! files under `tests/<stem>/` that it declares as modules: cargo builds
//! them as one test, and splitting the file keeps its suite. Source files
//! that merely hold inline tests belong to no suite.
//!
//! Everything here is pure: the test map and the units go in, the suites
//! come out. [`suite_for`] works from the ids of the suites alone, so that a
//! caller with a manifest and no sync can name the suite of a test file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use cl_core::VAULT_DIR;
use cl_vault::VaultMeta;

use crate::testmap::{ImpactedTestFile, TestFile, TestKind, TestMap};
use crate::units::Units;
use crate::words::title_safe;

/// Tests in one target that earn it a suite of its own when its folder holds
/// other test files: the point where a note's list of files is cut.
pub const OWN_NOTE_TESTS: usize = crate::filemap::MAX_FILES_LISTED;

/// How the title of a suite starts; the name of its unit's package follows.
pub(crate) const TITLE: &str = "Tests of ";

/// Where the tests of a suite stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// A test folder, repository-relative.
    Folder(String),
    /// One test target with a suite of its own, by the file that roots it.
    File(String),
    /// The test files beside the code of the unit in this folder.
    Loose(String),
}

/// A group of test files with a note of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suite {
    /// `suite:dir:<folder>`, `suite:file:<path>` or `suite:loose:<unit dir>`.
    pub id: String,
    /// Index of the unit the tests belong to, in [`Units::list`].
    pub unit: usize,
    pub place: Place,
    /// Title of the note, before the registry settles a clash.
    pub title: String,
    /// The test files, most tests first, ties by path.
    pub files: Vec<String>,
    /// Tests in all of them.
    pub tests: usize,
}

impl Place {
    fn id(&self) -> String {
        match self {
            Self::Folder(folder) => format!("{DIR}{folder}"),
            Self::File(path) => format!("{FILE}{path}"),
            Self::Loose(dir) => format!("{LOOSE}{dir}"),
        }
    }
}

const DIR: &str = "suite:dir:";
const FILE: &str = "suite:file:";
const LOOSE: &str = "suite:loose:";

/// Folders that hold tests, by name.
const TEST_FOLDERS: [&str; 7] = [
    "tests",
    "test",
    "__tests__",
    "spec",
    "e2e",
    "testing",
    "cypress",
];

/// How the folder of a C# test project ends, as `units::is_test_file`
/// reads it: `Core.Tests`.
const CSHARP_TEST_PROJECTS: [&str; 4] = [".Tests", ".Test", ".UnitTests", ".IntegrationTests"];

/// The suites of a repository, by id. `paths` are the repository's files
/// (repository-relative, with forward slashes): the file that roots a Rust
/// test target may hold no test itself, and is no test file then.
pub fn suites<'a>(
    map: &TestMap,
    units: &Units,
    paths: impl IntoIterator<Item = &'a str>,
) -> Vec<Suite> {
    let mut exists: HashSet<&str> = paths.into_iter().collect();
    exists.extend(map.test_files.iter().map(|t| t.path.as_str()));
    let reaches = direct_units(map, units);
    struct Group<'a> {
        place: Place,
        /// Unit index -> files of the group in it.
        units: BTreeMap<usize, usize>,
        files: Vec<&'a TestFile>,
    }
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut homeless: Vec<&TestFile> = Vec::new();
    for test in map
        .test_files
        .iter()
        .filter(|t| t.kind == TestKind::Integration)
    {
        let reached = reaches.get(test.path.as_str());
        let Some(unit) = unit_of_test(units, &test.path, reached) else {
            homeless.push(test);
            continue;
        };
        let dir = &units.list[unit].dir;
        let place = match test_folder(&test.path, dir) {
            Some(folder) => Place::Folder(folder),
            None if within(&test.path, dir) => Place::Loose(dir.clone()),
            // Neither in a test folder nor beside the unit's code.
            None => continue,
        };
        let group = groups.entry(place.id()).or_insert_with(|| Group {
            place,
            units: BTreeMap::new(),
            files: Vec::new(),
        });
        *group.units.entry(unit).or_default() += 1;
        group.files.push(test);
    }
    // A test file of no unit joins the folder suite it stands in, if there
    // is one, so that the suite of a path is always the one `suite_for`
    // finds.
    let folders: Vec<String> = groups
        .keys()
        .filter(|id| id.starts_with(DIR))
        .cloned()
        .collect();
    for test in homeless {
        if let Some(id) = suite_for(&test.path, folders.iter().map(String::as_str))
            && let Some(group) = groups.get_mut(id)
        {
            group.files.push(test);
        }
    }

    let mut out: Vec<Suite> = Vec::new();
    for group in groups.into_values() {
        // The unit most of the files belong to, the first on a tie.
        let unit = group
            .units
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
            .map_or(0, |(unit, _)| *unit);
        // The test targets of the group, by the file that roots each.
        let mut targets: BTreeMap<String, Vec<&TestFile>> = BTreeMap::new();
        for test in group.files {
            let root = match &group.place {
                Place::Folder(folder) => target_of(&test.path, folder, &exists),
                _ => test.path.clone(),
            };
            targets.entry(root).or_default().push(test);
        }
        let split = targets.len() > 1;
        let mut rest: Vec<&TestFile> = Vec::new();
        for (root, files) in targets {
            let tests: usize = files.iter().map(|t| t.tests.len()).sum();
            if split && tests >= OWN_NOTE_TESTS {
                let mut found = suite(Place::File(root.clone()), unit, &files);
                // The root comes first, also when it holds no test itself.
                found.files.retain(|path| *path != root);
                found.files.insert(0, root);
                out.push(found);
            } else {
                rest.extend(files);
            }
        }
        if !rest.is_empty() {
            out.push(suite(group.place, unit, &rest));
        }
    }
    for (index, unit) in units.list.iter().enumerate() {
        let main = main_suite(&out, index);
        for suite in out.iter_mut().filter(|s| s.unit == index) {
            suite.title = if Some(suite.id.as_str()) == main.as_deref() {
                format!("{TITLE}{}", title_safe(&unit.package))
            } else {
                let suffix = match &suite.place {
                    Place::File(path) => title_safe(path.rsplit('/').next().unwrap_or(path)),
                    Place::Folder(folder) => title_safe(relative(folder, &unit.dir)),
                    Place::Loose(_) => "beside the code".to_string(),
                };
                format!("{TITLE}{} ({suffix})", title_safe(&unit.package))
            };
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// A suite of `files`, untitled.
fn suite(place: Place, unit: usize, files: &[&TestFile]) -> Suite {
    let mut files: Vec<&TestFile> = files.to_vec();
    files.sort_by(|a, b| b.tests.len().cmp(&a.tests.len()).then(a.path.cmp(&b.path)));
    Suite {
        id: place.id(),
        unit,
        place,
        title: String::new(),
        tests: files.iter().map(|t| t.tests.len()).sum(),
        files: files.iter().map(|t| t.path.clone()).collect(),
    }
}

/// The file that roots the test target of the test file `path` in the test
/// folder `folder`. In a folder named `tests`, a Rust file under
/// `<stem>/` belongs to the target `<stem>.rs`, else `<stem>/main.rs`, when
/// that file is among `exists`: cargo builds it as a module of that target
/// (`mod x;`, `#[path = "<stem>/x.rs"]`). Any other file is a target of its
/// own. [`target_folder`] reads the same rule back.
fn target_of(path: &str, folder: &str, exists: &HashSet<&str>) -> String {
    let rust_tests = path.ends_with(".rs") && folder.rsplit('/').next() == Some("tests");
    let stem = path
        .strip_prefix(folder)
        .and_then(|rest| rest.strip_prefix('/'))
        .and_then(|inner| inner.split_once('/'))
        .map(|(stem, _)| stem);
    if let (true, Some(stem)) = (rust_tests, stem) {
        for root in [
            format!("{folder}/{stem}.rs"),
            format!("{folder}/{stem}/main.rs"),
        ] {
            if exists.contains(root.as_str()) {
                return root;
            }
        }
    }
    path.to_string()
}

/// The folder whose files belong to the test target rooted at `file`, as
/// [`target_of`] groups them: `tests/<stem>` for `tests/<stem>.rs` and for
/// `tests/<stem>/main.rs`. None for a file that roots no Rust target.
fn target_folder(file: &str) -> Option<&str> {
    let dir = file
        .strip_suffix("/main.rs")
        .or_else(|| file.strip_suffix(".rs"))?;
    let (parent, _) = dir.rsplit_once('/')?;
    (parent.rsplit('/').next() == Some("tests")).then_some(dir)
}

/// The suite of unit `unit` that carries the unit's name: its folder suite
/// with the most tests, else its tests beside the code, else its suite of
/// one file with the most tests. Ties go to the first id.
fn main_suite(suites: &[Suite], unit: usize) -> Option<String> {
    let mine: Vec<&Suite> = suites.iter().filter(|s| s.unit == unit).collect();
    let most = |of: &dyn Fn(&Place) -> bool| {
        mine.iter()
            .filter(|s| of(&s.place))
            .max_by(|a, b| a.tests.cmp(&b.tests).then(b.id.cmp(&a.id)))
            .map(|s| s.id.clone())
    };
    most(&|p| matches!(p, Place::Folder(_)))
        .or_else(|| most(&|p| matches!(p, Place::Loose(_))))
        .or_else(|| most(&|p| matches!(p, Place::File(_))))
}

/// How many units count each one for a test file's direct reach.
type UnitCounts = BTreeMap<usize, usize>;

/// The units of the source files each test file depends on directly, with
/// how many of those files each unit holds. Source files that share their
/// list of direct tests (every file of a Go package) are counted once for
/// the list: a count for each pair of a file and a test grows with files
/// times tests.
fn direct_units<'a>(map: &'a TestMap, units: &Units) -> HashMap<&'a str, UnitCounts> {
    let mut lists: HashMap<*const [String], (&[String], UnitCounts)> = HashMap::new();
    for source in map.files.iter().filter(|f| !f.direct.is_empty()) {
        let (_, counts) = lists
            .entry(Arc::as_ptr(&source.direct))
            .or_insert_with(|| (&source.direct, BTreeMap::new()));
        if let Some(unit) = unit_of_file(units, &source.path) {
            *counts.entry(unit).or_default() += 1;
        }
    }
    let mut reaches: HashMap<&str, UnitCounts> = HashMap::new();
    for (tests, counts) in lists.values() {
        for test in tests.iter() {
            let total = reaches.entry(test).or_default();
            for (unit, count) in counts {
                *total.entry(*unit).or_default() += count;
            }
        }
    }
    reaches
}

/// The unit a test file belongs to: the unit that holds it, else the unit
/// whose folder is the deepest one that holds it, else the unit that holds
/// most of the files it depends on directly (`reached`: how many of those
/// files each unit holds).
fn unit_of_test(units: &Units, path: &str, reached: Option<&UnitCounts>) -> Option<usize> {
    if let Some(unit) = unit_of_file(units, path) {
        return Some(unit);
    }
    reached?
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map(|(unit, _)| *unit)
}

/// Index of the unit that holds the file `path`: the unit it is a file of,
/// else the unit whose folder is the deepest one that holds it.
pub(crate) fn unit_of_file(units: &Units, path: &str) -> Option<usize> {
    if let Some(index) = units.index_of_file(path) {
        return Some(index);
    }
    units
        .list
        .iter()
        .enumerate()
        .filter(|(_, u)| within(path, &u.dir))
        .max_by(|a, b| a.1.dir.len().cmp(&b.1.dir.len()).then(b.0.cmp(&a.0)))
        .map(|(index, _)| index)
}

/// The test folder of a test file: the outermost folder that holds it and
/// is named for tests (JVM `src/test` among them) or is a C# test project.
/// When the file stands in the unit's folder `unit_dir`, only folders
/// strictly below it count: the unit's own folder is never its test folder,
/// whatever its name (`crates/testing`, a package folder `e2e`).
fn test_folder(path: &str, unit_dir: &str) -> Option<String> {
    let inside = within(path, unit_dir);
    let (dir, _) = path.rsplit_once('/')?;
    let mut folder = String::new();
    for part in dir.split('/') {
        if !folder.is_empty() {
            folder.push('/');
        }
        folder.push_str(part);
        if inside && !within(&folder, unit_dir) {
            continue;
        }
        let csharp = CSHARP_TEST_PROJECTS
            .iter()
            .any(|end| part.len() > end.len() && part.ends_with(end));
        if TEST_FOLDERS.contains(&part) || csharp {
            return Some(folder);
        }
    }
    None
}

/// Whether the folder `dir` holds `path`; the root holds everything.
fn within(path: &str, dir: &str) -> bool {
    dir.is_empty()
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// `folder` relative to the unit's folder `dir`, when it stands in it.
fn relative<'a>(folder: &'a str, dir: &str) -> &'a str {
    if dir.is_empty() {
        return folder;
    }
    folder
        .strip_prefix(dir)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(folder)
}

/// The id among `ids` of the suite that covers the test file `path`: the
/// suite of the file itself or of the test target it is a module of, else
/// the deepest folder suite that holds it, else the deepest suite of tests
/// beside the code whose unit holds it.
///
/// `path` is repository-relative; a path written with backslashes is read
/// with forward slashes, as the ids and the scan write them.
pub fn suite_for<'a>(path: &str, ids: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let path = path.replace('\\', "/");
    let path = path.as_str();
    let mut folder: Option<(&str, usize)> = None;
    let mut loose: Option<(&str, usize)> = None;
    for id in ids {
        if let Some(file) = id.strip_prefix(FILE) {
            if file == path || target_folder(file).is_some_and(|dir| within(path, dir)) {
                return Some(id);
            }
            continue;
        }
        let (best, dir) = if let Some(dir) = id.strip_prefix(DIR) {
            (&mut folder, dir)
        } else if let Some(dir) = id.strip_prefix(LOOSE) {
            (&mut loose, dir)
        } else {
            continue;
        };
        let deeper = best.is_none_or(|(_, depth)| dir.len() > depth);
        if within(path, dir) && deeper {
            *best = Some((id, dir.len()));
        }
    }
    folder.or(loose).map(|(id, _)| id)
}

/// Fill in [`TestFile::note`] and [`ImpactedTestFile::note`] with the vault
/// path of the suite note that covers each file, as the manifest `meta`
/// records it. A file of inline tests is covered by none.
pub fn name_notes(
    meta: &VaultMeta,
    test_files: &mut [TestFile],
    impacted: &mut [ImpactedTestFile],
) {
    let note_of = |path: &str, kind: TestKind| -> Option<String> {
        if kind != TestKind::Integration {
            return None;
        }
        let ids = meta.notes.keys().map(String::as_str);
        let id = suite_for(path, ids)?;
        Some(meta.notes[id].path.clone())
    };
    for file in test_files {
        file.note = note_of(&file.path, file.kind);
    }
    for file in impacted {
        file.note = note_of(&file.path, file.kind);
    }
}

/// Scripted or manual test files a note cites, and, counted apart, runner
/// configuration files it cites: each kind is cut at this many.
pub(crate) const MAX_SCRIPTED: usize = 10;

/// Files that run tests or tell how to run them by hand.
const SCRIPTED_EXTENSIONS: [&str; 6] = ["ps1", "sh", "cmd", "bat", "md", "txt"];

/// Words of a path that make a script or a note one of tests.
const TEST_WORDS: [&str; 5] = ["test", "tests", "e2e", "qa", "checklist"];

/// Scripts and notes of tests that the test map does not list, among the
/// repository's `paths` (repository-relative, with forward slashes, as the
/// scan writes them): a script or a note whose name, or the name of one of
/// whose folders, holds a whole word of [`TEST_WORDS`]. The first
/// [`MAX_SCRIPTED`] by path.
///
/// The scan leaves out the repository's own vault, the folder `obsidian` at
/// the root. Notes of another vault inside the repository, such as a nested
/// project's, are no tests either: a file in a folder that holds a vault's
/// manifest is left out. A plain folder named `obsidian` elsewhere is
/// ordinary content.
pub(crate) fn scripted_tests<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    map: &TestMap,
) -> Vec<String> {
    let paths: Vec<&str> = paths.into_iter().collect();
    // A nested vault made by CodeWiki keeps its meta folder's old name.
    let manifests = cl_core::vault_meta::NAMES.map(|dir| format!("/{dir}/manifest.json"));
    let vaults: Vec<&str> = paths
        .iter()
        .filter_map(|path| {
            manifests
                .iter()
                .find_map(|manifest| path.strip_suffix(manifest.as_str()))
        })
        .collect();
    let mut found: Vec<String> = paths
        .into_iter()
        .filter(|path| !within(path, VAULT_DIR) && !vaults.iter().any(|vault| within(path, vault)))
        .filter(|path| {
            let extension = path.rsplit_once('.').map_or("", |(_, e)| e);
            SCRIPTED_EXTENSIONS.contains(&extension.to_lowercase().as_str())
        })
        .filter(|path| {
            map.test_files
                .binary_search_by(|t| t.path.as_str().cmp(path))
                .is_err()
        })
        .filter(|path| {
            path.split('/').any(|name| {
                words(name)
                    .iter()
                    .any(|w| TEST_WORDS.contains(&w.to_lowercase().as_str()))
            })
        })
        .map(str::to_string)
        .collect();
    found.sort();
    found.truncate(MAX_SCRIPTED);
    found
}

/// The words of a name: its parts between `-`, `_` and `.`, split again
/// where the case changes (`ReleaseQA` is `Release` and `QA`, `E2ETests`
/// is `E2E` and `Tests`).
fn words(name: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for part in name.split(['-', '_', '.']) {
        let chars: Vec<(usize, char)> = part.char_indices().collect();
        let mut start = 0;
        for i in 1..chars.len() {
            let (at, c) = chars[i];
            let before = chars[i - 1].1;
            let next_lower = chars.get(i + 1).is_some_and(|(_, n)| n.is_lowercase());
            let boundary = c.is_uppercase()
                && (before.is_lowercase()
                    || before.is_ascii_digit() && next_lower
                    || before.is_uppercase() && next_lower);
            if boundary {
                out.push(&part[start..at]);
                start = at;
            }
        }
        if start < part.len() {
            out.push(&part[start..]);
        }
    }
    out
}

/// The configuration files of test runners among the repository's `paths`:
/// Jest, Vitest, Playwright and Cypress by name anywhere, `pytest.ini` and
/// `tox.ini`, and at the root `conftest.py` and `.config/nextest.toml`. The
/// first [`MAX_SCRIPTED`] by path.
pub(crate) fn runner_configs<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut found: Vec<String> = paths
        .into_iter()
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            ["jest", "vitest", "playwright", "cypress"]
                .iter()
                .any(|runner| name.starts_with(&format!("{runner}.config.")))
                || matches!(name, "pytest.ini" | "tox.ini")
                || matches!(*path, "conftest.py" | ".config/nextest.toml")
        })
        .map(str::to_string)
        .collect();
    found.sort();
    found.truncate(MAX_SCRIPTED);
    found
}

#[cfg(test)]
mod tests;
