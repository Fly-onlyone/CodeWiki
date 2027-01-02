//! Concept selection: decide which notes a repository gets.
//!
//! The vault holds curated concept notes, not a page per file. Selection uses
//! only structural facts, so it works without an LLM and is deterministic.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use std::path::Path;

use cl_core::{Edge, EdgeKind, Language, Symbol, SymbolKind};
use cl_index::NodeMetrics;
use cl_parse::{GENERATED_ATTR, RepoFacts};
use cl_vault::NoteKind;

use crate::filemap::FileMap;
use crate::manifests::Packages;
use crate::suites::Suite;
use crate::testmap::{TestMap, test_map_of};
use crate::units::{self, Unit, Units, is_test_file};
use crate::words::title_case;
use crate::workflows::WorkflowView;
use crate::zones::ZONE_CORE;

mod stages;

use stages::Pins;

const MAX_TYPES_PER_CRATE: usize = 12;
const MAX_MODULE_NOTES: usize = 300;
const MAX_INTEGRATIONS: usize = 15;
const MAX_PATTERNS: usize = 10;
const MAX_FLOW_MESSAGES: usize = 14;
const MAX_FLOW_DEPTH: usize = 4;
/// Files a suite note cites, those with the most tests.
const MAX_SUITE_SOURCES: usize = 10;
/// Startup flows drawn for one unit with several entry points.
const MAX_FLOWS_PER_UNIT: usize = 3;
/// Outside Rust every file is a module, so only those that hold this many
/// items, or this many symbols counting nested ones, get a note.
const MIN_MODULE_ITEMS: usize = 3;
const MIN_MODULE_SYMBOLS: usize = 5;

/// One step of a startup flow: `from` note calls into `to` note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowMessage {
    pub from: String,
    pub to: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Home,
    /// Map of Content for a vault folder.
    Index(String),
    Crate(String),
    Module(String),
    Type(String),
    CrateFlow,
    StartupFlow {
        krate: String,
        /// Qualified name of the function or module the flow starts at.
        entry: String,
        messages: Vec<FlowMessage>,
    },
    Integration(String),
    TraitPattern(String),
    Operations,
    /// A unit of source files no parser maps, by its name in the file map.
    FileUnit(String),
    /// A folder of such files, by its repo-relative path.
    Folder(String),
    /// A group of test files, by the id of its suite.
    Suite(String),
    /// How the tests of the repository run, and what they leave out.
    Testing,
    /// A GitHub Actions workflow file, by its repo-relative path.
    Workflow(String),
    /// How a push becomes a checked, built and released version.
    PushToRelease,
    /// A feature of the list in `features.json`.
    Feature(Box<cl_vault::Feature>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// Stable id, for example `type:cl_core::model::Symbol`.
    pub id: String,
    /// Vault folder the note belongs in.
    pub dir: String,
    pub title: String,
    pub kind: NoteKind,
    pub tags: Vec<String>,
    pub subject: Subject,
    /// Repo-relative source files the note describes, primary first.
    pub sources: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub notes: Vec<Planned>,
    /// Symbol qualified name -> id of the note that documents it.
    pub owner: HashMap<String, String>,
    /// The units and folders of source no parser maps.
    pub files: FileMap,
    /// The groups of test files that have a note, by id.
    pub suites: Vec<Suite>,
}

/// Lookup tables over the scanned facts.
pub struct Repo<'a> {
    pub facts: &'a RepoFacts,
    /// Name of the repository's folder.
    pub name: String,
    /// Crates and their counterparts in other languages.
    pub units: Units,
    pub symbols: HashMap<&'a str, &'a Symbol>,
    /// Parent qualified name -> children, in name order.
    pub children: HashMap<&'a str, Vec<&'a Symbol>>,
    pub rank: HashMap<&'a str, f64>,
    /// Trait -> implementing types.
    pub implementors: BTreeMap<&'a str, Vec<&'a str>>,
    pub outgoing: HashMap<&'a str, Vec<&'a Edge>>,
    pub incoming: HashMap<&'a str, Vec<&'a Edge>>,
    /// What the repository's files say about packages from outside it.
    pub packages: Packages,
    /// The tests of the repository and the code they reach; empty for a
    /// repository read from facts alone ([`Repo::new`]).
    pub tests: TestMap,
    /// The workflow files of the repository, read once for the planner and
    /// the renderer.
    pub(crate) workflows: WorkflowView<'a>,
    /// The module symbols of each unit, by unit name, in the order of the
    /// facts; modules of tests alone left out. Built when first asked:
    /// [`Repo::top_modules`] and [`Repo::module_count`] ask once for each
    /// unit, and a pass over every symbol for each would grow with units
    /// times symbols.
    unit_modules: std::cell::OnceCell<HashMap<String, Vec<&'a Symbol>>>,
}

impl<'a> Repo<'a> {
    /// Lookup tables from facts alone. Units outside Rust are named from the
    /// layout only; use [`Repo::at`] to also read their manifests.
    pub fn new(facts: &'a RepoFacts, metrics: &'a [(String, NodeMetrics)]) -> Self {
        Self::build(
            facts,
            metrics,
            "repository",
            units::discover(facts, "repository", &|_| None),
            Packages::default(),
            TestMap {
                tests_total: 0,
                test_files: Vec::new(),
                files: Vec::new(),
                untested: Vec::new(),
                lib_roots: Default::default(),
            },
        )
    }

    /// Lookup tables for the repository checked out at `root`.
    pub fn at(root: &Path, facts: &'a RepoFacts, metrics: &'a [(String, NodeMetrics)]) -> Self {
        let name = crate::git::repo_name(root).unwrap_or_else(|| "repository".into());
        let read = |path: &str| std::fs::read_to_string(root.join(path)).ok();
        Self::build(
            facts,
            metrics,
            &name,
            units::discover(facts, &name, &read),
            Packages::read(&read),
            test_map_of(root, facts),
        )
    }

    fn build(
        facts: &'a RepoFacts,
        metrics: &'a [(String, NodeMetrics)],
        name: &str,
        units: Units,
        packages: Packages,
        tests: TestMap,
    ) -> Self {
        let mut symbols = HashMap::new();
        let mut children: HashMap<&str, Vec<&Symbol>> = HashMap::new();
        for s in &facts.symbols {
            symbols.insert(s.qualified.as_str(), s);
            if let Some(parent) = &s.parent {
                children.entry(parent.as_str()).or_default().push(s);
            }
        }
        let mut implementors: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut outgoing: HashMap<&str, Vec<&Edge>> = HashMap::new();
        let mut incoming: HashMap<&str, Vec<&Edge>> = HashMap::new();
        for e in &facts.edges {
            outgoing.entry(e.src.as_str()).or_default().push(e);
            incoming.entry(e.dst.as_str()).or_default().push(e);
            if e.kind == EdgeKind::Implements {
                implementors
                    .entry(e.dst.as_str())
                    .or_default()
                    .push(e.src.as_str());
            }
        }
        Self {
            facts,
            name: name.to_string(),
            units,
            symbols,
            children,
            rank: metrics
                .iter()
                .map(|(k, m)| (k.as_str(), m.pagerank))
                .collect(),
            implementors,
            outgoing,
            incoming,
            packages,
            tests,
            workflows: WorkflowView::new(facts),
            unit_modules: std::cell::OnceCell::new(),
        }
    }

    /// The module symbols of the unit named `unit`, in the order of the
    /// facts, without modules of tests alone.
    fn modules_of(&self, unit: &str) -> &[&'a Symbol] {
        self.unit_modules
            .get_or_init(|| {
                let mut out: HashMap<String, Vec<&'a Symbol>> = HashMap::new();
                for s in self
                    .facts
                    .symbols
                    .iter()
                    .filter(|s| s.kind == SymbolKind::Module && !self.is_go_test_package(s))
                {
                    if let Some(index) = self.unit_index(&s.qualified) {
                        let unit = &self.units.list[index];
                        if !self.is_test_module(unit, s) {
                            out.entry(unit.name.clone()).or_default().push(s);
                        }
                    }
                }
                out
            })
            .get(unit)
            .map_or(&[], Vec::as_slice)
    }

    /// The calls `qualified` makes, in the order they stand in its source,
    /// each callee once.
    pub fn calls_from(&self, qualified: &str) -> Vec<&'a Edge> {
        let mut calls: Vec<&Edge> = self
            .outgoing
            .get(qualified)
            .map(|edges| {
                edges
                    .iter()
                    .copied()
                    .filter(|e| e.kind == EdgeKind::Calls)
                    .collect()
            })
            .unwrap_or_default();
        calls.sort_by(|a, b| a.site.cmp(&b.site).then_with(|| a.dst.cmp(&b.dst)));
        let mut seen = HashSet::new();
        calls.retain(|e| seen.insert(e.dst.as_str()));
        calls
    }

    /// Index of the unit that holds the symbol named `qualified`.
    pub fn unit_index(&self, qualified: &str) -> Option<usize> {
        match self.symbols.get(qualified) {
            Some(symbol) => self.units.index_of(symbol),
            None => self.units.rust_index(qualified),
        }
    }

    /// The unit that holds the symbol named `qualified`.
    pub fn unit_of(&self, qualified: &str) -> Option<&Unit> {
        self.unit_index(qualified).map(|i| &self.units.list[i])
    }

    /// Modules directly below the top of `unit`, in name order.
    pub fn top_modules(&self, unit: &Unit) -> Vec<&'a Symbol> {
        if let Some(root) = unit.root.as_deref().filter(|_| unit.is_rust()) {
            return self
                .children_of(root)
                .iter()
                .copied()
                .filter(|s| s.kind == SymbolKind::Module)
                .collect();
        }
        let root = unit.root.as_deref();
        self.modules_of(&unit.name)
            .iter()
            .copied()
            .filter(|s| {
                Some(s.qualified.as_str()) != root
                    // Nested in another module of the unit: not at the top.
                    && !s.parent.as_deref().is_some_and(|p| {
                        Some(p) != root
                            && self.symbols.get(p).is_some_and(|parent| {
                                parent.kind == SymbolKind::Module
                                    && self.units.index_of(parent) == self.units.index_of(s)
                            })
                    })
            })
            .collect()
    }

    /// Number of source modules in `unit`. A package's `__init__` file is the
    /// package itself, not one of its modules.
    pub fn module_count(&self, unit: &Unit) -> usize {
        self.modules_of(&unit.name)
            .iter()
            .filter(|s| !s.file.contains("__init__."))
            .count()
    }

    /// Number of symbols nested anywhere below `qualified`.
    pub fn descendants(&self, qualified: &str) -> usize {
        self.children_of(qualified)
            .iter()
            .map(|c| 1 + self.descendants(&c.qualified))
            .sum()
    }

    /// True for a Go package that holds tests alone (an external test
    /// package, or a folder of `_test.go` files): no part of the code.
    fn is_go_test_package(&self, module: &Symbol) -> bool {
        Language::from_path(&module.file) == Language::Go && self.is_test(module)
    }

    /// True for a module of `unit` that holds tests alone, such as a file
    /// `cart.test.ts`: it is no part of what the unit is made of. A project of
    /// tests is made of nothing else, and a C# project is one or is not, as a
    /// whole. A namespace is recorded with the first of its files, so what it
    /// holds counts as well.
    fn is_test_module(&self, unit: &Unit, module: &Symbol) -> bool {
        let of_tests = |file: &str| is_test_file(file) || self.units.is_test(file);
        !unit.tests
            && !matches!(unit.language, Language::Rust | Language::CSharp)
            && of_tests(&module.file)
            && self
                .children_of(&module.qualified)
                .iter()
                .all(|child| of_tests(&child.file))
    }

    /// True for test code, which gets no notes of its own. Generated Go code
    /// is kept out the same way: its symbols exist and are called, but a
    /// note about code nobody writes would rank among those that matter.
    pub fn is_test(&self, symbol: &Symbol) -> bool {
        is_test_path(&symbol.qualified)
            || (Language::from_path(&symbol.file) != Language::Rust
                && (is_test_file(&symbol.file)
                    || self.units.is_test(&symbol.file)
                    || symbol.attrs.iter().any(|a| a == GENERATED_ATTR)))
    }

    pub fn rank_of(&self, qualified: &str) -> f64 {
        self.rank.get(qualified).copied().unwrap_or(0.0)
    }

    pub fn children_of(&self, qualified: &str) -> &[&'a Symbol] {
        self.children
            .get(qualified)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Rank of a symbol plus everything nested in it.
    pub fn subtree_rank(&self, qualified: &str) -> f64 {
        self.rank_of(qualified)
            + self
                .children_of(qualified)
                .iter()
                .map(|c| self.subtree_rank(&c.qualified))
                .sum::<f64>()
    }
}

/// A file that builds or configures a .NET solution: the solution itself,
/// the files every project below a folder takes, the SDK pin.
fn is_dotnet_build_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.ends_with(".sln")
        || name.ends_with(".slnx")
        || matches!(
            name,
            "Directory.Build.props"
                | "Directory.Build.targets"
                | "Directory.Packages.props"
                | "global.json"
                | "nuget.config"
                | "NuGet.Config"
        )
}

/// Title of the note about `module`. A TypeScript `index` file is named
/// after its folder.
fn module_title(module: &Symbol) -> String {
    let mut segs = module.qualified.rsplit("::");
    let name = match (segs.next(), segs.next()) {
        (Some("index"), Some(folder)) => folder,
        _ => module.name.as_str(),
    };
    format!("{} Module", title_case(name))
}

fn is_test_path(qualified: &str) -> bool {
    qualified
        .split("::")
        .any(|s| matches!(s, "tests" | "test" | "benches" | "examples"))
}

/// Vault folder for notes about `module` and the types it defines.
fn module_dir(unit: &Unit, module: &str) -> String {
    let mut segs: Vec<&str> = module.split("::").skip(unit.strip).collect();
    segs.pop();
    let mut dir = format!("{ZONE_CORE}/{}", unit.slug);
    for s in segs {
        dir.push('/');
        dir.push_str(s);
    }
    dir
}

/// The file a symbol stands in and, for C and C++ code, the files that
/// define what a header declares: a change in either changes the note.
fn files_of(symbol: &Symbol) -> Vec<String> {
    let mut files = vec![symbol.file.clone()];
    files.extend(
        symbol
            .attrs
            .iter()
            .filter_map(|a| a.strip_prefix(cl_parse::IMPL_ATTR))
            .map(str::to_string),
    );
    files
}

/// Nearest enclosing module of a symbol (itself when it is a module).
fn enclosing_module<'a>(repo: &Repo<'a>, symbol: &'a Symbol) -> &'a str {
    let mut current = symbol;
    loop {
        if current.kind == SymbolKind::Module {
            return &current.qualified;
        }
        match current.parent.as_deref().and_then(|p| repo.symbols.get(p)) {
            Some(parent) => current = parent,
            None => return current.qualified.split("::").next().unwrap_or(""),
        }
    }
}

/// Select notes. `covered` maps source files already documented by adopted
/// notes to the id of the adopted note; those files get no new module or type
/// notes.
///
/// `pinned` holds the ids of the notes a coding agent explained. Which
/// modules, types, integrations and patterns get a note is a ranking with
/// limits, and a ranking moves when other code changes. A pinned note keeps
/// its place for as long as what it describes exists, so that an
/// explanation is lost only with its subject.
pub fn plan(repo: &Repo, covered: &HashMap<String, String>, pinned: &HashSet<String>) -> Plan {
    let pins = Pins::of(pinned);
    let mut notes: Vec<Planned> = Vec::new();
    stages::unit_notes(repo, &mut notes);
    stages::module_notes(repo, covered, &pins, &mut notes);
    stages::type_notes(repo, covered, &pins, &mut notes);
    let owner = stages::owners(repo, covered, &notes);
    stages::crate_flow_note(repo, &mut notes);
    stages::startup_flow_notes(repo, &owner, pinned, &mut notes);
    stages::integration_notes(repo, &pins, &mut notes);
    stages::pattern_notes(repo, &pins, &mut notes);
    stages::build_note(repo, &mut notes);
    let files = stages::file_notes(repo, pinned, &mut notes);
    let suites = stages::suite_notes(repo, &mut notes);
    stages::testing_note(repo, &mut notes);
    stages::workflow_notes(repo, &mut notes);
    stages::index_notes(&mut notes);
    stages::home_note(&mut notes);
    Plan {
        notes,
        owner,
        files,
        suites,
    }
}

/// Follow calls outward from an entry point and keep those that cross from
/// one note into another.
fn startup_messages(repo: &Repo, owner: &HashMap<String, String>, entry: &str) -> Vec<FlowMessage> {
    let mut messages: Vec<FlowMessage> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::from([entry]);
    let mut queue: VecDeque<(&str, usize)> = VecDeque::from([(entry, 0)]);
    // A script also runs the initialisers of its module-level values.
    if repo
        .symbols
        .get(entry)
        .is_some_and(|s| s.kind == SymbolKind::Module)
    {
        for child in repo.children_of(entry) {
            if matches!(child.kind, SymbolKind::Const | SymbolKind::Static)
                && seen.insert(child.qualified.as_str())
            {
                queue.push_back((child.qualified.as_str(), 0));
            }
        }
    }
    while let Some((current, depth)) = queue.pop_front() {
        let Some(from) = owner.get(current) else {
            continue;
        };
        for edge in repo.calls_from(current) {
            let callee = edge.dst.as_str();
            if !seen.insert(callee) {
                continue;
            }
            if let Some(to) = owner.get(callee)
                && to != from
            {
                if messages.len() >= MAX_FLOW_MESSAGES {
                    return messages;
                }
                let name = callee.rsplit("::").next().unwrap_or(callee);
                messages.push(FlowMessage {
                    from: from.clone(),
                    to: to.clone(),
                    label: format!("{name}()"),
                });
            }
            if depth + 1 < MAX_FLOW_DEPTH {
                queue.push_back((callee, depth + 1));
            }
        }
    }
    messages
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn detects_test_paths() {
        assert!(is_test_path("app::tests::helper"));
        assert!(!is_test_path("app::testing_tools"));
    }

    /// A repository of several units in several languages, with nested
    /// folders, calls between functions and a Go folder of tests alone.
    pub(crate) fn sample_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let write = |rel: &str, text: &str| {
            let path = dir.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "package.json",
            "{ \"name\": \"root\", \"private\": true, \"workspaces\": [\"packages/*\"] }\n",
        );
        for package in ["alpha", "beta"] {
            write(
                &format!("packages/{package}/package.json"),
                &format!("{{ \"name\": \"@s/{package}\", \"version\": \"1.0.0\" }}\n"),
            );
            for (file, body) in [
                (
                    "src/index.ts",
                    "import { one } from \"./one\";\n\nexport function main(x: number): number {\n  return one(x);\n}\n",
                ),
                (
                    "src/one.ts",
                    "import { two } from \"./deep/two\";\n\nexport function one(x: number): number {\n  return two(x) + 1;\n}\n",
                ),
                (
                    "src/deep/two.ts",
                    "export function two(x: number): number {\n  return x * 2;\n}\n\nexport class Pair {\n  sum(a: number, b: number): number {\n    return two(a) + b;\n  }\n}\n",
                ),
                (
                    "src/deep/er/three.ts",
                    "export function three(x: number): number {\n  return x * 3;\n}\n",
                ),
                (
                    "tests/one.test.ts",
                    "import { one } from \"../src/one\";\n\ntest(\"one\", () => {\n  expect(one(1)).toBe(3);\n});\n",
                ),
            ] {
                write(&format!("packages/{package}/{file}"), body);
            }
        }
        write(
            "pyproject.toml",
            "[project]\nname = \"tool\"\nversion = \"0.1.0\"\n",
        );
        write("tool/__init__.py", "from .core import run\n");
        write(
            "tool/core.py",
            "def run(x):\n    return helper(x)\n\n\ndef helper(x):\n    return x + 1\n",
        );
        write("tool/sub/__init__.py", "");
        write("tool/sub/extra.py", "def extra(x):\n    return x\n");
        write("go.mod", "module example.com/s\n\ngo 1.22\n");
        write(
            "svc/a.go",
            "package svc\n\n// A adds.\nfunc A(x int) int {\n\treturn B(x) + 1\n}\n",
        );
        write(
            "svc/b.go",
            "package svc\n\n// B doubles.\nfunc B(x int) int {\n\treturn x * 2\n}\n",
        );
        write(
            "svc/a_test.go",
            "package svc\n\nimport \"testing\"\n\nfunc TestA(t *testing.T) {\n\tif A(1) != 3 {\n\t\tt.Fatal(\"a\")\n\t}\n}\n",
        );
        write(
            "svc/e2e/flow_test.go",
            "package e2e\n\nimport \"testing\"\n\nfunc TestFlow(t *testing.T) {}\n",
        );
        dir
    }

    #[test]
    fn the_modules_of_each_unit_are_the_ones_a_pass_over_all_symbols_finds() {
        let dir = sample_repo();
        let facts = cl_parse::scan_repo(dir.path()).unwrap();
        let repo = Repo::at(dir.path(), &facts, &[]);
        assert!(repo.units.list.len() >= 3, "{:?}", repo.units.list);
        let mut modules = 0;
        for unit in &repo.units.list {
            // The pass over every symbol the cache stands for.
            let of_unit = |s: &&Symbol| {
                s.kind == SymbolKind::Module
                    && !repo.is_go_test_package(s)
                    && !repo.is_test_module(unit, s)
                    && repo
                        .unit_of(&s.qualified)
                        .is_some_and(|u| u.name == unit.name)
            };
            let count = facts
                .symbols
                .iter()
                .filter(of_unit)
                .filter(|s| !s.file.contains("__init__."))
                .count();
            assert_eq!(repo.module_count(unit), count, "{}", unit.name);
            modules += count;
            if unit.is_rust() {
                continue;
            }
            let root = unit.root.as_deref();
            let top: Vec<&str> = facts
                .symbols
                .iter()
                .filter(of_unit)
                .filter(|s| {
                    Some(s.qualified.as_str()) != root
                        && !s.parent.as_deref().is_some_and(|p| {
                            Some(p) != root
                                && repo.symbols.get(p).is_some_and(|parent| {
                                    parent.kind == SymbolKind::Module
                                        && repo.units.index_of(parent) == repo.units.index_of(s)
                                })
                        })
                })
                .map(|s| s.qualified.as_str())
                .collect();
            let cached: Vec<&str> = repo
                .top_modules(unit)
                .iter()
                .map(|s| s.qualified.as_str())
                .collect();
            assert_eq!(cached, top, "{}", unit.name);
        }
        assert!(modules > 0);
    }
}
