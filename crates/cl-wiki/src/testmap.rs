//! Test map: which tests exist, what they exercise, and which to run after a
//! change.
//!
//! What a test exercises is read from the file dependency graph: a test file
//! exercises the files it depends on, directly or through further hops. No
//! coverage data is involved, so "exercises" means "can reach", not
//! "executes". That part is the same for every language.
//!
//! Two things differ between languages, and a [`TestLanguage`] holds both:
//! what a test is (which files hold tests, and which of their parts are
//! tests) and the command that runs it. Rust finds tests with a lexical scan
//! ([`crate::rustscan`]) because the structural parser leaves unit-test
//! modules out of the index; C# reads them from the attributes the parser
//! recorded; Go reads them from the names and signatures of the functions of
//! its `_test.go` files; C and C++ read them from the test macros the parser
//! recorded (`TEST`, `TEST_CASE`, `BOOST_AUTO_TEST_CASE`) and from what CMake
//! registers with CTest; Python reads the functions and methods the parser
//! recorded (`python.rs`); TypeScript and JavaScript read the titled calls
//! of `test`, `it` and `describe` from the file's text (`js.rs`). A language joins the map by adding one entry to
//! [`LANGUAGES`].

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;

use cl_core::{Edge, FileRecord, Language, Result, Symbol, SymbolKind};
use cl_index::Index;
use cl_parse::cmake::{Cmake, read_cmake};
use cl_parse::{CrateInfo, JsRepo, PythonRoots, RepoFacts, module_path, owning_crate};
use serde::{Deserialize, Serialize};

use crate::MAX_LISTED;
use crate::gitintel::dependents_by_file;
use crate::rustscan::{
    LibRoots, Scanned, build_script, is_test_path, is_unit_test_file, lib_roots, unit_test_parent,
};

mod c;
mod csharp;
mod go;
mod js;
mod jvm;
mod python;

use c::{CTests, add_c_pair_dependents};
use csharp::CSharpTests;
use go::{GoTests, go_package_groups};
use jvm::JvmTests;

/// Where a test is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestKind {
    /// Tests inside a source file, usually in `#[cfg(test)] mod tests`.
    Unit,
    /// Tests in a file kept apart from the code: under a `tests/` directory,
    /// or in a test project.
    Integration,
}

/// One test: its name and the line it starts on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCase {
    pub name: String,
    pub line: u32,
}

/// A file that contains tests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestFile {
    pub path: String,
    pub kind: TestKind,
    pub tests: Vec<TestCase>,
    /// Command that runs these tests; empty when none can be derived.
    pub command: String,
    /// Vault path of the suite note that covers this file; `None` when no
    /// note of its own covers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// How one source file is tested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTests {
    pub path: String,
    /// Tests written inside the file itself.
    pub unit_tests: usize,
    /// Other test files that depend on this file directly, by path. Files
    /// with the same list share one ([`SharedPaths`]): every file of a Go
    /// package has every test file of it here, so a list of its own for each
    /// file would grow with files times tests.
    pub direct: Arc<[String]>,
    /// Test files that reach this file only through other files, by path:
    /// the first 8 (`MAX_LISTED`). Behind a file that re-exports a whole
    /// package every test reaches every file, so a full list for each file
    /// grows with tests times files: 5 GB of paths at 16,000 files and 4,000
    /// tests.
    pub indirect: Vec<String>,
    /// How many test files reach this file only through other files.
    #[serde(default)]
    pub indirect_total: usize,
    /// The test files kept apart from the code (of kind
    /// [`TestKind::Integration`]) that reach this file in the fewest steps,
    /// with that step count; `None` when none reaches it. Each is its place
    /// in [`TestMap::test_files`], so the list is in path order, and files
    /// with the same list share one ([`SharedLists`]), for the reason
    /// `indirect` is cut. Left out of the JSON: [`TestMap::nearest`] reads
    /// it. A map read back from JSON has `None` here for every file, so it
    /// has no nearest test files.
    #[serde(skip)]
    pub(crate) nearest: Option<(u32, Arc<[u32]>)>,
    /// The same for the files that hold the unit tests of other source files
    /// apart from them (`src/tests.rs`), and never for its own.
    #[serde(skip)]
    pub(crate) nearest_units: Option<(u32, Arc<[u32]>)>,
}

/// Lists of test file numbers, each kept once however many source files
/// have it: the files behind one re-exporting file all have the same.
#[derive(Default)]
struct SharedLists(HashSet<Arc<[u32]>>);

impl SharedLists {
    /// The kept list equal to `list`, kept now when it is new.
    fn of(&mut self, list: &[u32]) -> Arc<[u32]> {
        if let Some(kept) = self.0.get(list) {
            return Arc::clone(kept);
        }
        let kept: Arc<[u32]> = Arc::from(list);
        self.0.insert(Arc::clone(&kept));
        kept
    }
}

/// The test files fewest steps away from one source file, while the search
/// goes over them in path order.
#[derive(Default)]
struct Nearest {
    hops: Option<u32>,
    numbers: Vec<u32>,
}

impl Nearest {
    fn clear(&mut self) {
        self.hops = None;
        self.numbers.clear();
    }

    /// Take the test file `number`, `hops` steps away.
    fn take(&mut self, number: u32, hops: u32) {
        match self.hops {
            Some(at) if at < hops => {}
            Some(at) if at == hops => self.numbers.push(number),
            _ => {
                self.hops = Some(hops);
                self.numbers.clear();
                self.numbers.push(number);
            }
        }
    }

    /// The step count and the files at it, as [`FileTests`] keeps them.
    fn kept(&self, lists: &mut SharedLists) -> Option<(u32, Arc<[u32]>)> {
        self.hops.map(|hops| (hops, lists.of(&self.numbers)))
    }
}

/// Lists of test file paths, each kept once however many source files have
/// it, by the numbers of its test files: the files of one Go package all have
/// the same.
#[derive(Default)]
struct SharedPaths(HashMap<Box<[u32]>, Arc<[String]>>);

impl SharedPaths {
    /// The kept list of the test files numbered `list`, made with `path`
    /// when it is new.
    fn of(&mut self, list: &[u32], path: impl Fn(u32) -> String) -> Arc<[String]> {
        if let Some(kept) = self.0.get(list) {
            return Arc::clone(kept);
        }
        let kept: Arc<[String]> = list.iter().map(|&n| path(n)).collect();
        self.0.insert(list.into(), Arc::clone(&kept));
        kept
    }
}

/// Files that reach a set of test files in one step, as one group: the
/// non-test files of a Go folder reach each `_test.go` file of it. A walk
/// takes the step once for a group, however many of its files it reaches,
/// so a group costs files plus tests, not files times tests.
#[derive(Debug, Default)]
struct Groups {
    /// The group of each file in one.
    of: HashMap<String, usize>,
    /// The test files each group reaches, in path order.
    tests: Vec<Vec<String>>,
}

impl Groups {
    /// Add the group of `files`, which reach `tests`.
    fn add(&mut self, files: Vec<&String>, tests: Vec<&String>) {
        let group = self.tests.len();
        let mut tests: Vec<String> = tests.into_iter().cloned().collect();
        tests.sort();
        tests.dedup();
        self.tests.push(tests);
        for file in files {
            self.of.insert(file.clone(), group);
        }
    }

    /// The group of `file` and the test files it reaches; `None` for a file
    /// in no group.
    fn tests_of(&self, file: &str) -> Option<(usize, &[String])> {
        let group = *self.of.get(file)?;
        Some((group, &self.tests[group]))
    }
}

/// The tests of a repository and how they reach its source files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestMap {
    pub tests_total: usize,
    pub test_files: Vec<TestFile>,
    /// Every source file of a language the map knows, outside test code, by
    /// path.
    pub files: Vec<FileTests>,
    /// Source files that define functions, have no unit tests, and are
    /// reached by no test file.
    pub untested: Vec<String>,
    /// The library roots a manifest names, for [`TestMap::nearest`], which a
    /// map read back from JSON is not asked for.
    #[serde(skip)]
    pub(crate) lib_roots: LibRoots,
}

/// What a language's test code is, found in a repository. Built once for a
/// run from the repository's facts and the checkout.
struct Env<'a> {
    root: &'a Path,
    crates: &'a [CrateInfo],
    symbols_by_file: HashMap<String, Vec<Symbol>>,
    /// C# project files by their folder.
    projects: BTreeMap<String, String>,
    /// The C# project files that hold tests.
    test_projects: HashSet<String>,
    /// The folders of the Go modules, by `go.mod`.
    go_modules: BTreeSet<String>,
    /// Every file of the repository, for the build files of Gradle and Maven.
    files: HashSet<String>,
    /// The CMake targets and the tests registered with CTest.
    cmake: Cmake,
    /// What the JavaScript build files say: packages, workspaces, the
    /// package manager of each.
    js: JsRepo,
    /// The import roots and projects of Python.
    py_roots: PythonRoots,
    /// What each Python project says about its test runner, read when asked.
    py_projects: RefCell<python::Projects>,
}

impl Env<'_> {
    fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.root.join(path)).ok()
    }

    fn symbols_of(&self, path: &str) -> &[Symbol] {
        self.symbols_by_file.get(path).map_or(&[], Vec::as_slice)
    }
}

/// The two things that differ between languages: what a test is, and the
/// command that runs one. Everything else about the map is reachability over
/// the dependency graph.
trait TestLanguage: Sync {
    fn language(&self) -> Language;

    /// True for a language whose tests this entry runs. Java and Kotlin
    /// share one: a Gradle or Maven module runs the tests of both with one
    /// command.
    fn covers(&self, language: Language) -> bool {
        language == self.language()
    }

    /// True for a file of test code kept apart from the code it tests. Such
    /// a file is no source file of the map.
    fn is_test_file(&self, env: &Env, path: &str) -> bool;

    /// The tests in a file, in source order.
    fn tests(&self, env: &Env, path: &str, text: &str) -> Vec<TestCase>;

    /// The command that runs the tests of `path`; empty when none can be
    /// derived.
    fn command(&self, env: &Env, path: &str, kind: TestKind, tests: &[TestCase]) -> String;

    /// The distinct commands that run every one of `files`, nearest first.
    /// A language whose runner takes several files in one run may fold them.
    fn commands(&self, files: &[&ImpactedTestFile]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for file in files {
            if !file.command.is_empty() && !out.contains(&file.command) {
                out.push(file.command.clone());
            }
        }
        out
    }
}

/// The languages whose tests the map follows. Adding a language is adding an
/// entry here and the type that fills in [`TestLanguage`]: reachability,
/// the report, the MCP tool and the app need no change.
static LANGUAGES: [&dyn TestLanguage; 7] = [
    &RustTests,
    &CSharpTests,
    &GoTests,
    &JvmTests,
    &CTests,
    &python::PythonTests,
    &js::JsTests,
];

fn language_of(language: Language) -> Option<&'static dyn TestLanguage> {
    LANGUAGES.iter().copied().find(|l| l.covers(language))
}

struct RustTests;

impl TestLanguage for RustTests {
    /// The language this entry follows: Rust.
    fn language(&self) -> Language {
        Language::Rust
    }

    /// A file `is_test_path` accepts.
    fn is_test_file(&self, _: &Env, path: &str) -> bool {
        is_test_path(path)
    }

    /// The tests the scan of the text found.
    fn tests(&self, _: &Env, _: &str, text: &str) -> Vec<TestCase> {
        Scanned::new(text)
            .tests
            .into_iter()
            .map(|t| TestCase {
                name: t.name,
                line: t.line,
            })
            .collect()
    }

    /// The cargo command for the file's crate.
    fn command(&self, env: &Env, path: &str, kind: TestKind, _: &[TestCase]) -> String {
        command(env.crates, &env.files, path, kind)
    }
}

/// The cargo command that runs the tests of `path`, one of `files`.
fn command(crates: &[CrateInfo], files: &HashSet<String>, path: &str, kind: TestKind) -> String {
    let Some(krate) = owning_crate(crates, path) else {
        return String::new();
    };
    let rel = if krate.dir.is_empty() {
        path
    } else {
        &path[krate.dir.len() + 1..]
    };
    match kind {
        TestKind::Integration => {
            // A file directly in `tests/` is a test target, and so is a
            // folder there with a `main.rs`, whose other files are its
            // modules. The files under `tests/<stem>/` beside a target
            // `tests/<stem>.rs` are its modules too. A folder with neither
            // (`tests/common/`) is shared code.
            let Some(inner) = rel
                .strip_prefix("tests/")
                .and_then(|r| r.strip_suffix(".rs"))
            else {
                return String::new();
            };
            let stem = match inner.split_once('/') {
                None => inner,
                Some((stem, _)) => {
                    let main = join_path(&krate.dir, &format!("tests/{stem}/main.rs"));
                    let file = join_path(&krate.dir, &format!("tests/{stem}.rs"));
                    if !files.contains(&main) && !files.contains(&file) {
                        return String::new();
                    }
                    stem
                }
            };
            format!("cargo test -p {} --test {stem}", krate.package)
        }
        TestKind::Unit => {
            if rel == "src/main.rs" || rel.starts_with("src/bin/") {
                return format!("cargo test -p {} --bins", krate.package);
            }
            let target = if krate.has_lib { " --lib" } else { "" };
            let module = module_path(crates, path);
            match module.split_once("::") {
                Some((_, inner)) => {
                    format!("cargo test -p {}{target} {inner}::", krate.package)
                }
                None => format!("cargo test -p {}{target}", krate.package),
            }
        }
    }
}

fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn join_path(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// What the map reads of a repository: the facts of its scan, borrowed from
/// the scan itself or from the index, which holds the same facts.
struct RepoView<'a> {
    files: &'a [FileRecord],
    /// One symbol to a qualified name, as the scan keeps them.
    symbols: &'a [Symbol],
    edges: &'a [Edge],
    crates: &'a [CrateInfo],
}

impl<'a> RepoView<'a> {
    fn of(facts: &'a RepoFacts) -> Self {
        Self {
            files: &facts.files,
            symbols: &facts.symbols,
            edges: &facts.edges,
            crates: &facts.crates,
        }
    }
}

/// The facts of a repository, read out of its index.
struct Indexed {
    files: Vec<FileRecord>,
    symbols: Vec<Symbol>,
    edges: Vec<Edge>,
    crates: Vec<CrateInfo>,
}

impl Indexed {
    fn read(index: &Index) -> Result<Self> {
        Ok(Self {
            files: index.files()?,
            symbols: index.symbols()?,
            edges: index.edges()?,
            crates: index.crates()?,
        })
    }

    fn repo(&self) -> RepoView<'_> {
        RepoView {
            files: &self.files,
            symbols: &self.symbols,
            edges: &self.edges,
            crates: &self.crates,
        }
    }
}

/// Everything the analyses below need, gathered once.
struct Facts {
    test_files: Vec<TestFile>,
    /// Source files outside test code, of the languages the map knows.
    sources: Vec<String>,
    /// file -> files that depend on it.
    dependents: HashMap<String, BTreeSet<String>>,
    /// Files that reach test files as a group, besides `dependents`.
    groups: Groups,
    /// Source file -> the unit-test files of its module kept apart from it
    /// (`src/net/tests.rs` for `src/net.rs`), in path order.
    credits: HashMap<String, Vec<String>>,
    lib_roots: LibRoots,
}

fn gather(root: &Path, repo: &RepoView) -> Facts {
    // In path order, whichever of the two holds them.
    let mut records: Vec<&FileRecord> = repo.files.iter().collect();
    records.sort_by(|a, b| a.path.cmp(&b.path));
    let mut symbols_by_file: HashMap<String, Vec<Symbol>> = HashMap::new();
    for symbol in repo.symbols {
        if language_of(Language::from_path(&symbol.file))
            .is_some_and(|l| l.language() != Language::Rust)
        {
            symbols_by_file
                .entry(symbol.file.clone())
                .or_default()
                .push(symbol.clone());
        }
    }
    for symbols in symbols_by_file.values_mut() {
        symbols.sort_by_key(|s| (s.start_line, s.qualified.clone()));
    }
    let files: Vec<String> = records.iter().map(|f| f.path.clone()).collect();
    let mut projects: BTreeMap<String, String> = BTreeMap::new();
    for path in files.iter().filter(|f| f.ends_with(".csproj")) {
        let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        projects
            .entry(dir.to_string())
            .or_insert_with(|| path.clone());
    }
    let test_projects: HashSet<String> = projects
        .values()
        .filter(|path| {
            std::fs::read_to_string(root.join(path))
                .is_ok_and(|text| crate::units::references_a_test_framework(&text))
        })
        .cloned()
        .collect();
    let go_modules: BTreeSet<String> = files
        .iter()
        .filter(|f| f.rsplit('/').next() == Some("go.mod"))
        .map(|f| f.rsplit_once('/').map_or("", |(d, _)| d).to_string())
        .collect();
    let env = Env {
        root,
        crates: repo.crates,
        symbols_by_file,
        projects,
        test_projects,
        go_modules,
        files: files.iter().cloned().collect(),
        cmake: if records.iter().any(|f| f.language.is_c_family()) {
            read_cmake(&files, &|path| {
                std::fs::read_to_string(root.join(path)).ok()
            })
        } else {
            Cmake::default()
        },
        js: JsRepo::read(&files, &|path| {
            std::fs::read_to_string(root.join(path)).ok()
        }),
        py_roots: PythonRoots::read(&files, &|path| {
            std::fs::read_to_string(root.join(path)).ok()
        }),
        py_projects: RefCell::new(HashMap::new()),
    };
    let mut test_files = Vec::new();
    let mut sources = Vec::new();
    for file in records {
        let Some(language) = language_of(file.language) else {
            continue;
        };
        let in_test_dir = language.is_test_file(&env, &file.path);
        if !in_test_dir {
            sources.push(file.path.clone());
        }
        let Ok(text) = std::fs::read_to_string(root.join(&file.path)) else {
            continue;
        };
        let tests = language.tests(&env, &file.path, &text);
        if tests.is_empty() {
            continue;
        }
        // Unit tests moved out of their module (`src/net/tests.rs`) are
        // test code, yet unit tests of that module.
        let kind = if in_test_dir && !is_unit_test_file(&file.path) {
            TestKind::Integration
        } else {
            TestKind::Unit
        };
        test_files.push(TestFile {
            command: language.command(&env, &file.path, kind, &tests),
            path: file.path.clone(),
            kind,
            tests,
            note: None,
        });
    }
    test_files.sort_by(|a, b| a.path.cmp(&b.path));
    sources.sort();
    let mut dependents = dependents_by_file(repo.symbols, repo.edges);
    add_c_pair_dependents(&files, &mut dependents);
    let groups = go_package_groups(&files);
    let lib_roots = lib_roots(repo.crates);
    let credits = credits_of(&test_files, &sources, &lib_roots);
    Facts {
        lib_roots,
        test_files,
        sources,
        dependents,
        groups,
        credits,
    }
}

/// The file of the module whose unit tests the unit-test file `test` holds
/// (`src/net.rs` for `src/net/tests.rs`), one of `sources` (sorted).
fn credited_source(test: &str, sources: &[String], roots: &LibRoots) -> Option<String> {
    unit_test_parent(test, roots, |f| {
        sources.binary_search_by(|s| s.as_str().cmp(f)).is_ok()
    })
}

/// Source file -> the unit-test files that hold its tests apart from it.
fn credits_of(
    test_files: &[TestFile],
    sources: &[String],
    roots: &LibRoots,
) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for test in test_files.iter().filter(|t| t.kind == TestKind::Unit) {
        if let Some(source) = credited_source(&test.path, sources, roots) {
            out.entry(source).or_default().push(test.path.clone());
        }
    }
    out
}

/// Breadth-first distances from `start` along `next` and `groups`, `start`
/// itself at 0.
fn distances<'a>(
    start: &'a str,
    next: &'a HashMap<String, BTreeSet<String>>,
    groups: &'a Groups,
) -> BTreeMap<&'a str, u32> {
    let mut seen: BTreeMap<&str, u32> = BTreeMap::from([(start, 0)]);
    let mut queue: VecDeque<&str> = VecDeque::from([start]);
    // A group's files all reach its tests in one step: the first of them
    // the walk takes is the nearest, so the step is taken once.
    let mut groups_seen: HashSet<usize> = HashSet::new();
    while let Some(current) = queue.pop_front() {
        let hop = seen[current] + 1;
        let group = groups
            .tests_of(current)
            .filter(|(group, _)| groups_seen.insert(*group))
            .map(|(_, tests)| tests);
        for node in next
            .get(current)
            .into_iter()
            .flatten()
            .chain(group.into_iter().flatten())
        {
            if !seen.contains_key(node.as_str()) {
                seen.insert(node, hop);
                queue.push_back(node);
            }
        }
    }
    seen
}

/// The file dependency graph with its files numbered in path order, and a
/// breadth-first search over it that finds the test files reaching a file.
///
/// Numbering in path order makes sorting numbers sort by path. The table of
/// step counts and the queue are kept between searches; a search clears only
/// the entries it set.
struct TestReach<'a> {
    /// The file of each number.
    paths: Vec<&'a str>,
    number_of: HashMap<&'a str, u32>,
    /// The numbers of the files that depend on each file, in path order.
    next: Vec<Vec<u32>>,
    /// The group of each file ([`Self::NONE`] for a file in none), and the
    /// numbers of the test files of each group.
    group_of: Vec<u32>,
    group_tests: Vec<Vec<u32>>,
    /// Whether the running search took the step of each group.
    group_seen: Vec<bool>,
    /// Whether each file is a test file.
    is_test: Vec<bool>,
    /// Steps from the start of the running search; [`Self::UNSEEN`] when the
    /// search has not reached the file.
    steps: Vec<u32>,
    /// The numbers the running search set in `steps`.
    touched: Vec<u32>,
    /// The groups the running search set in `group_seen`.
    groups_touched: Vec<u32>,
    queue: Vec<u32>,
}

impl<'a> TestReach<'a> {
    const UNSEEN: u32 = u32::MAX;
    const NONE: u32 = u32::MAX;

    /// The graph of `dependents` (file -> files that depend on it) and of
    /// `groups` over `sources`, `tests` and every file `dependents` and
    /// `groups` name.
    fn new(
        sources: &'a [String],
        tests: impl Iterator<Item = &'a str>,
        dependents: &'a HashMap<String, BTreeSet<String>>,
        groups: &'a Groups,
    ) -> Self {
        let tests: Vec<&str> = tests.collect();
        let mut paths: Vec<&str> = sources.iter().map(String::as_str).collect();
        paths.extend(tests.iter().copied());
        for (file, users) in dependents {
            paths.push(file);
            paths.extend(users.iter().map(String::as_str));
        }
        paths.extend(groups.of.keys().map(String::as_str));
        paths.extend(groups.tests.iter().flatten().map(String::as_str));
        paths.sort_unstable();
        paths.dedup();
        let number_of: HashMap<&str, u32> = paths.iter().zip(0..).map(|(p, n)| (*p, n)).collect();
        let mut next = vec![Vec::new(); paths.len()];
        for (file, users) in dependents {
            next[number_of[file.as_str()] as usize] =
                users.iter().map(|u| number_of[u.as_str()]).collect();
        }
        let mut group_of = vec![Self::NONE; paths.len()];
        for (file, &group) in &groups.of {
            group_of[number_of[file.as_str()] as usize] = group as u32;
        }
        let group_tests: Vec<Vec<u32>> = groups
            .tests
            .iter()
            .map(|tests| tests.iter().map(|t| number_of[t.as_str()]).collect())
            .collect();
        let mut is_test = vec![false; paths.len()];
        for test in tests {
            is_test[number_of[test] as usize] = true;
        }
        Self {
            steps: vec![Self::UNSEEN; paths.len()],
            paths,
            number_of,
            next,
            group_of,
            group_seen: vec![false; group_tests.len()],
            group_tests,
            is_test,
            touched: Vec::new(),
            groups_touched: Vec::new(),
            queue: Vec::new(),
        }
    }

    /// The test files that depend on `start`, directly or through other
    /// files, with their step counts, in path order. `start` itself is left
    /// out, and so is a file that is no node of the graph.
    fn reaching(&mut self, start: &str) -> Vec<(&'a str, u32)> {
        let Some(&first) = self.number_of.get(start) else {
            return Vec::new();
        };
        self.steps[first as usize] = 0;
        self.touched.push(first);
        self.queue.push(first);
        let mut head = 0;
        while head < self.queue.len() {
            let current = self.queue[head] as usize;
            head += 1;
            let hop = self.steps[current] + 1;
            // A group's files all reach its tests in one step: the first of
            // them the search takes is the nearest, so the step is taken once.
            let group = self.group_of[current];
            let group_tests: &[u32] = if group != Self::NONE && !self.group_seen[group as usize] {
                self.group_seen[group as usize] = true;
                self.groups_touched.push(group);
                &self.group_tests[group as usize]
            } else {
                &[]
            };
            for &node in self.next[current].iter().chain(group_tests) {
                if self.steps[node as usize] == Self::UNSEEN {
                    self.steps[node as usize] = hop;
                    self.touched.push(node);
                    self.queue.push(node);
                }
            }
        }
        let mut found: Vec<u32> = self
            .touched
            .iter()
            .copied()
            .filter(|&n| self.is_test[n as usize] && self.steps[n as usize] > 0)
            .collect();
        found.sort_unstable();
        let out = found
            .into_iter()
            .map(|n| (self.paths[n as usize], self.steps[n as usize]))
            .collect();
        for &n in &self.touched {
            self.steps[n as usize] = Self::UNSEEN;
        }
        for &g in &self.groups_touched {
            self.group_seen[g as usize] = false;
        }
        self.touched.clear();
        self.groups_touched.clear();
        self.queue.clear();
        out
    }
}

/// Tests per file and the files nothing tests.
pub fn test_map(root: &Path, index: &Index) -> Result<TestMap> {
    let indexed = Indexed::read(index)?;
    Ok(map_of(root, &indexed.repo()))
}

/// [`test_map`] from the facts of a scan, for a caller that has no index:
/// the same map for the same repository.
pub fn test_map_of(root: &Path, facts: &RepoFacts) -> TestMap {
    map_of(root, &RepoView::of(facts))
}

fn map_of(root: &Path, repo: &RepoView) -> TestMap {
    let facts = gather(root, repo);
    // Each test file with its number: its place in `test_files`, which are
    // in path order.
    let own: HashMap<&str, (u32, &TestFile)> = facts
        .test_files
        .iter()
        .zip(0..)
        .map(|(t, number)| (t.path.as_str(), (number, t)))
        .collect();
    let mut reach = TestReach::new(
        &facts.sources,
        facts.test_files.iter().map(|t| t.path.as_str()),
        &facts.dependents,
        &facts.groups,
    );
    let mut lists = SharedLists::default();
    let mut direct_lists = SharedPaths::default();
    let mut direct: Vec<u32> = Vec::new();
    let mut near = Nearest::default();
    let mut near_units = Nearest::default();
    let files: Vec<FileTests> = facts
        .sources
        .iter()
        .map(|path| {
            direct.clear();
            let mut indirect = Vec::new();
            let mut indirect_total = 0;
            near.clear();
            near_units.clear();
            let credited = facts.credits.get(path);
            // In path order, so each list is too.
            for (file, hops) in reach.reaching(path) {
                let Some(&(number, test)) = own.get(file) else {
                    continue;
                };
                if hops == 1 {
                    direct.push(number);
                } else {
                    indirect_total += 1;
                    if indirect.len() < MAX_LISTED {
                        indirect.push(file.to_string());
                    }
                }
                if test.kind == TestKind::Integration {
                    near.take(number, hops);
                } else if is_unit_test_file(file)
                    && !credited.is_some_and(|own| own.iter().any(|f| f == file))
                {
                    near_units.take(number, hops);
                }
            }
            // Its own unit tests, and those kept in a file of their own.
            let unit_tests = std::iter::once(path)
                .chain(facts.credits.get(path).into_iter().flatten())
                .filter_map(|file| own.get(file.as_str()))
                .map(|(_, t)| t.tests.len())
                .sum();
            FileTests {
                unit_tests,
                path: path.clone(),
                direct: direct_lists.of(&direct, |n| facts.test_files[n as usize].path.clone()),
                indirect,
                indirect_total,
                nearest: near.kept(&mut lists),
                nearest_units: near_units.kept(&mut lists),
            }
        })
        .collect();
    // A file of declarations and re-exports has nothing to test.
    let with_code: BTreeSet<&str> = repo
        .symbols
        .iter()
        .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
        .map(|s| s.file.as_str())
        .collect();
    // Cargo runs a crate's build script, not its tests.
    let build_scripts: HashSet<String> = repo.crates.iter().map(|c| build_script(&c.dir)).collect();
    let untested = files
        .iter()
        .filter(|f| f.unit_tests == 0 && f.direct.is_empty() && f.indirect.is_empty())
        .filter(|f| with_code.contains(f.path.as_str()))
        .filter(|f| !build_scripts.contains(&f.path))
        .map(|f| f.path.clone())
        .collect();
    TestMap {
        tests_total: facts.test_files.iter().map(|t| t.tests.len()).sum(),
        test_files: facts.test_files,
        files,
        untested,
        lib_roots: facts.lib_roots,
    }
}

/// Steps over the file dependency graph a test file may be from the code
/// and still be one of its nearest tests.
pub const NEAR_HOPS: u32 = 3;

/// The tests nearest to a set of source files, such as the files of one
/// note.
///
/// Two cases have no test file to list: `reached` false is code no test
/// reaches at all; `reached` true with `hops` `None` is code that tests
/// reach, its own or ones farther than [`NEAR_HOPS`] steps, with no test
/// file that near.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NearTests {
    /// Tests written inside the files themselves.
    pub inline_tests: usize,
    /// The files that hold unit tests of the files apart from them
    /// (`src/net/tests.rs` for `src/net.rs`), by path.
    pub unit_files: Vec<String>,
    /// The tests in `unit_files`.
    pub unit_file_tests: usize,
    /// The test files kept apart from the code (of kind
    /// [`TestKind::Integration`]) fewest steps from any of the files, by
    /// path, at most 8. When none is within [`NEAR_HOPS`], the files that
    /// hold unit tests of other source files apart from them
    /// (`src/tests.rs`). Tests written inside another source file are never
    /// listed.
    pub files: Vec<String>,
    /// Test files at that step count left out of `files`.
    pub more: usize,
    /// The step count of `files`, at most [`NEAR_HOPS`]; `None` when no test
    /// file is that near.
    pub hops: Option<u32>,
    /// True when any test reaches the files: their own, or the tests of any
    /// other file at any distance.
    pub reached: bool,
    /// The commands that run the inline tests and the listed test files,
    /// grouped by language in the order of the map's languages (Rust first).
    /// Each language folds its own from the inline tests, then the listed
    /// files, as it folds the commands of impacted tests.
    pub commands: Vec<String>,
}

impl TestMap {
    /// The unit-test files kept apart from the code that test one of `of`
    /// ([`unit_test_parent`]), in path order.
    fn apart_of(&self, of: &[&FileTests]) -> Vec<&TestFile> {
        let is_source = |p: &str| {
            self.files
                .binary_search_by(|f| f.path.as_str().cmp(p))
                .is_ok()
        };
        // Only a file under `<dir>/tests` can test a file of the module of
        // `<dir>`: those are looked up by path, not all test files for each
        // call, which grows with notes times test files.
        let mut near_files: Vec<usize> = of
            .iter()
            .flat_map(|f| module_dirs(&f.path, &self.lib_roots))
            .flat_map(|dir| {
                let start = format!("{dir}/tests");
                let from = self
                    .test_files
                    .partition_point(|t| t.path.as_str() < start.as_str());
                let to = from
                    + self.test_files[from..]
                        .iter()
                        .take_while(|t| t.path.starts_with(&start))
                        .count();
                from..to
            })
            .collect();
        near_files.sort_unstable();
        near_files.dedup();
        near_files
            .into_iter()
            .map(|at| &self.test_files[at])
            .filter(|t| t.kind == TestKind::Unit && is_unit_test_file(&t.path))
            .filter(|t| {
                unit_test_parent(&t.path, &self.lib_roots, is_source)
                    .is_some_and(|source| of.iter().any(|f| f.path == source))
            })
            .collect()
    }

    /// The tests nearest to `files`, repository-relative paths. A path that
    /// is no source file of the map adds nothing. A map read back from JSON
    /// has no nearest data (see [`FileTests`]), so it lists no test file and
    /// gives `hops` `None`.
    pub fn nearest(&self, files: &[String]) -> NearTests {
        let wanted: BTreeSet<&str> = files.iter().map(String::as_str).collect();
        let of: Vec<&FileTests> = wanted
            .into_iter()
            .filter_map(|path| {
                let at = self
                    .files
                    .binary_search_by(|f| f.path.as_str().cmp(path))
                    .ok()?;
                Some(&self.files[at])
            })
            .collect();
        // Unit tests kept in a file of their own run with the file they test.
        let apart = self.apart_of(&of);
        let (hops, mut near) = match nearest_of(of.iter().map(|f| &f.nearest), &|_| false) {
            (None, _) => nearest_of(of.iter().map(|f| &f.nearest_units), &|number| {
                let path = self.test_files.get(number as usize).map(|t| &t.path);
                apart.iter().any(|t| Some(&t.path) == path)
            }),
            found => found,
        };
        let more = near.len().saturating_sub(MAX_LISTED);
        near.truncate(MAX_LISTED);
        // The numbers are places in `test_files`, so they are in path order.
        let near: Vec<&TestFile> = near
            .into_iter()
            .filter_map(|number| self.test_files.get(number as usize))
            .collect();

        let test_file = |path: &str| {
            self.test_files
                .binary_search_by(|t| t.path.as_str().cmp(path))
                .ok()
                .map(|at| &self.test_files[at])
        };
        let unit_file_tests: usize = apart.iter().map(|t| t.tests.len()).sum();
        let unit_files: Vec<String> = apart
            .iter()
            .filter(|t| !t.tests.is_empty())
            .map(|t| t.path.clone())
            .collect();
        let runs: Vec<ImpactedTestFile> = of
            .iter()
            .filter_map(|f| Some(ImpactedTestFile::of(test_file(&f.path)?, 0, Vec::new())))
            .chain(
                apart
                    .into_iter()
                    .map(|t| ImpactedTestFile::of(t, 0, Vec::new())),
            )
            .chain(
                near.iter()
                    .map(|test| ImpactedTestFile::of(test, hops.unwrap_or(0), Vec::new())),
            )
            .collect();
        NearTests {
            // The map credits a file with the tests kept apart from it too.
            inline_tests: of
                .iter()
                .map(|f| f.unit_tests)
                .sum::<usize>()
                .saturating_sub(unit_file_tests),
            unit_files,
            unit_file_tests,
            files: near.iter().map(|test| test.path.clone()).collect(),
            more,
            hops,
            reached: of
                .iter()
                .any(|f| f.unit_tests > 0 || !f.direct.is_empty() || !f.indirect.is_empty()),
            commands: commands_of(&runs),
        }
    }
}

/// The smallest step count of `lists` that is at most [`NEAR_HOPS`], and the
/// test files at it, in path order and without those `own` names.
fn nearest_of<'a>(
    lists: impl Iterator<Item = &'a Option<(u32, Arc<[u32]>)>> + Clone,
    own: &dyn Fn(u32) -> bool,
) -> (Option<u32>, Vec<u32>) {
    let hops = lists
        .clone()
        .filter_map(|list| list.as_ref())
        .filter(|(hops, near)| *hops <= NEAR_HOPS && !near.iter().all(|n| own(*n)))
        .map(|(hops, _)| *hops)
        .min();
    // Files that share a list give it once.
    let mut at_hops: Vec<&Arc<[u32]>> = lists
        .filter_map(|list| list.as_ref())
        .filter(|(at, _)| Some(*at) == hops)
        .map(|(_, near)| near)
        .collect();
    at_hops.sort_unstable_by_key(|list| Arc::as_ptr(list).cast::<u32>());
    at_hops.dedup_by(|a, b| Arc::ptr_eq(a, b));
    let mut near: Vec<u32> = at_hops
        .into_iter()
        .flat_map(|list| list.iter().copied())
        .filter(|number| !own(*number))
        .collect();
    near.sort_unstable();
    near.dedup();
    (hops, near)
}

/// The folders whose unit-test files (`<dir>/tests.rs`, `<dir>/tests/…`)
/// may test the source file `path` ([`unit_test_parent`]): `src/net` for
/// `src/net.rs`, `src` for `src/lib.rs` (and `src/lib`) and for the root file
/// a manifest names.
fn module_dirs<'a>(path: &'a str, roots: &LibRoots) -> impl Iterator<Item = &'a str> {
    let own = path.strip_suffix(".rs");
    let parent = ["mod.rs", "lib.rs", "main.rs"]
        .into_iter()
        .find_map(|name| path.strip_suffix(name)?.strip_suffix('/'));
    let folder = path.rsplit_once('/').map(|(dir, _)| dir);
    let named = folder.filter(|dir| roots.get(*dir).is_some_and(|root| root == path));
    own.into_iter().chain(parent.or(named))
}

/// A test file worth running after a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactedTestFile {
    pub path: String,
    pub kind: TestKind,
    pub tests: Vec<String>,
    /// Dependency hops from the nearest changed file; 0 when the test file
    /// itself changed.
    pub distance: u32,
    /// Changed files that reach this test file.
    pub because: Vec<String>,
    pub command: String,
    /// Vault path of the suite note that covers this file; `None` when no
    /// note of its own covers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl ImpactedTestFile {
    fn of(file: &TestFile, distance: u32, because: Vec<String>) -> Self {
        Self {
            path: file.path.clone(),
            kind: file.kind,
            tests: file.tests.iter().map(|t| t.name.clone()).collect(),
            distance,
            because,
            command: file.command.clone(),
            note: None,
        }
    }
}

/// The distinct commands that run every one of `files`, each language's
/// folded as it folds them, in the order of `files` within a language.
fn commands_of(files: &[ImpactedTestFile]) -> Vec<String> {
    let mut commands: Vec<String> = Vec::new();
    for language in LANGUAGES {
        let own: Vec<&ImpactedTestFile> = files
            .iter()
            .filter(|f| language.covers(Language::from_path(&f.path)))
            .collect();
        commands.extend(language.commands(&own));
    }
    commands
}

/// The tests that a set of changed files impacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Impact {
    pub changed: Vec<String>,
    /// Nearest first.
    pub test_files: Vec<ImpactedTestFile>,
    pub tests_total: usize,
    /// Distinct commands that run every impacted test, nearest first.
    pub commands: Vec<String>,
    /// Changed source files that no test reaches.
    pub untested_changes: Vec<String>,
}

/// Tests to run when `changed` files change: tests in the changed files, and
/// tests in every file that depends on them, however many hops away.
pub fn impacted_tests(root: &Path, index: &Index, changed: &[String]) -> Result<Impact> {
    let indexed = Indexed::read(index)?;
    let facts = gather(root, &indexed.repo());
    let by_path: HashMap<&str, &TestFile> = facts
        .test_files
        .iter()
        .map(|t| (t.path.as_str(), t))
        .collect();
    let mut changed: Vec<String> = changed.iter().map(|c| c.replace('\\', "/")).collect();
    changed.sort();
    changed.dedup();

    let (hit, untested_changes) = reached_by(&facts, &changed, |path| by_path.contains_key(path));
    let mut test_files: Vec<ImpactedTestFile> = hit
        .into_iter()
        .map(|(path, (distance, because))| ImpactedTestFile::of(by_path[path], distance, because))
        .collect();
    test_files.sort_by(|a, b| a.distance.cmp(&b.distance).then(a.path.cmp(&b.path)));
    Ok(Impact {
        tests_total: test_files.iter().map(|t| t.tests.len()).sum(),
        commands: commands_of(&test_files),
        changed,
        test_files,
        untested_changes,
    })
}

/// Each test file reached, with the fewest hops and the changed files that
/// reach it.
type Reached<'a> = BTreeMap<&'a str, (u32, Vec<String>)>;

/// The test files (`is_test`) that `changed` files reach, each with the
/// fewest hops from any of them and the changed files that reach it in
/// their order, and the changed source files that no test file reaches.
fn reached_by<'a>(
    facts: &'a Facts,
    changed: &'a [String],
    is_test: impl Fn(&str) -> bool,
) -> (Reached<'a>, Vec<String>) {
    let mut hit: Reached = BTreeMap::new();
    let mut untested_changes = Vec::new();
    for file in changed {
        let mut reached = false;
        // Unit tests kept in a file of their own test the file itself.
        let apart = facts
            .credits
            .get(file)
            .into_iter()
            .flatten()
            .map(|test| (test.as_str(), 0));
        for (path, hops) in distances(file, &facts.dependents, &facts.groups)
            .into_iter()
            .chain(apart)
        {
            if is_test(path) {
                reached = true;
                let entry = hit.entry(path).or_insert((hops, Vec::new()));
                entry.0 = entry.0.min(hops);
                if !entry.1.contains(file) {
                    entry.1.push(file.clone());
                }
            }
        }
        if !reached && facts.sources.binary_search(file).is_ok() {
            untested_changes.push(file.clone());
        }
    }
    (hit, untested_changes)
}

#[cfg(test)]
mod tests;
