//! Finding the units of a repository, one step after another. The steps share
//! a [`Ctx`], the lookup tables over the scanned facts.

use std::collections::{BTreeMap, HashMap, HashSet};

use cw_core::{Language, Symbol, SymbolKind};
use cw_parse::cmake::{Cmake, TargetKind, read_cmake};
use cw_parse::{
    JsRepo, MAIN_GUARD_ATTR, PythonRoots, RepoFacts, TEST_ATTR, c_module_map, parse_go_mod,
    parse_go_work, python_project_name, resolve_js_entry,
};

use super::detect::{
    is_c_entry, is_csharp_entry, is_csharp_test_attribute, is_go_entry, is_kotlin_entry,
    is_test_file, is_test_name, links_a_test_framework, references_a_test_framework,
};
use super::package_json::{PackageJson, parse_package_json};
use super::xml::xml_element;
use super::{
    Entry, Family, Manifest, Unit, Units, ancestors, c_folder_unit, go_module_name, join,
    nearest_with, parent_dir, resolve_relative, slug,
};

mod deps;

const PYTHON_MANIFESTS: [&str; 5] = [
    "pyproject.toml",
    "setup.py",
    "setup.cfg",
    "requirements.txt",
    "Pipfile",
];
const JAVA_MANIFESTS: [&str; 3] = ["pom.xml", "build.gradle", "build.gradle.kts"];
/// Files a C# project shares with its neighbours: package versions, and
/// properties every project below the folder takes.
const CSHARP_SHARED: [&str; 2] = ["Directory.Packages.props", "Directory.Build.props"];
/// The lock file a C# project writes beside itself.
const CSHARP_LOCK: &str = "packages.lock.json";
/// The sums of a Go module's dependencies, kept apart from the files a note
/// describes as the lock file of a C# project is.
const GO_LOCK: &str = "go.sum";
/// Where Gradle's default version catalog stands, below the folder that holds
/// `settings.gradle(.kts)`.
const GRADLE_CATALOG: &str = "gradle/libs.versions.toml";

/// Files of one unit that is still being put together.
#[derive(Default)]
struct Group<'a> {
    /// Directory of the manifest that defines the unit, when one does.
    manifest_dir: Option<String>,
    files: Vec<&'a str>,
    /// The CMake target of a C or C++ unit, and whether it is a library.
    c_target: Option<(String, bool)>,
}

/// The lookup tables every step reads.
struct Ctx<'a> {
    facts: &'a RepoFacts,
    repo_name: &'a str,
    read: &'a dyn Fn(&str) -> Option<String>,
    symbols: HashMap<&'a str, &'a Symbol>,
    files: HashSet<&'a str>,
    lang_of: HashMap<&'a str, Language>,
    /// The module a file defines; Java files of one package share a module, so
    /// any symbol of the file stands in for it.
    module_of: HashMap<&'a str, &'a Symbol>,
    any_of: HashMap<&'a str, &'a Symbol>,
    in_file: HashMap<&'a str, Vec<&'a Symbol>>,
    /// The C# projects of the repository, by folder.
    projects: BTreeMap<&'a str, Vec<&'a str>>,
    /// The folders of the Go modules, which every `.go` file below belongs to.
    go_modules: HashSet<&'a str>,
    /// C and C++: the CMake targets, and which module each file belongs to.
    cmake: Cmake,
    c_modules: HashMap<String, String>,
    /// Where Python's import names start, and what the JavaScript build files
    /// say: both are read from files, never run.
    py_roots: PythonRoots,
    js_repo: JsRepo,
}

/// What the steps that make units from groups build up.
struct Build {
    units: Units,
    /// Keys and folders are taken separately: a unit's key may equal its
    /// folder.
    used: HashSet<String>,
    used_slugs: HashSet<String>,
    /// The module path of each Go unit, by unit index.
    go_unit_paths: Vec<(usize, String)>,
    /// The unit of each CMake target, by the target's name.
    c_unit_of_target: HashMap<String, usize>,
}

/// A group on its way to becoming a unit.
struct Part<'g, 'a> {
    family: Family,
    key: &'g str,
    group: &'g Group<'a>,
    members: Vec<&'a Symbol>,
    modules: Vec<&'a Symbol>,
    /// The leading segments of a qualified name that every module shares.
    common: Vec<&'a str>,
    dir: String,
    manifests: Vec<Manifest>,
    package_json: PackageJson,
    /// The module path a Go unit's `go.mod` declares.
    go_path: String,
}

/// Find the units of a repository. `repo_name` names a unit that is the
/// repository itself; `read` returns the text of a repo-relative file.
pub fn discover(
    facts: &RepoFacts,
    repo_name: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Units {
    let ctx = Ctx::new(facts, repo_name, read);
    let mut build = Build {
        units: Units::default(),
        used: HashSet::new(),
        used_slugs: HashSet::new(),
        go_unit_paths: Vec::new(),
        c_unit_of_target: HashMap::new(),
    };
    ctx.add_crates(&mut build.units);
    build.used = build
        .units
        .list
        .iter()
        .map(|u| u.name.to_lowercase())
        .collect();
    build.used_slugs = build
        .units
        .list
        .iter()
        .map(|u| u.slug.to_lowercase())
        .collect();
    for ((family, key), group) in &ctx.group_files() {
        ctx.add_group(&mut build, *family, key, group);
    }
    ctx.link_units(build)
}

impl<'a> Ctx<'a> {
    fn new(
        facts: &'a RepoFacts,
        repo_name: &'a str,
        read: &'a dyn Fn(&str) -> Option<String>,
    ) -> Self {
        let symbols: HashMap<&str, &Symbol> = facts
            .symbols
            .iter()
            .map(|s| (s.qualified.as_str(), s))
            .collect();
        let files: HashSet<&str> = facts.files.iter().map(|f| f.path.as_str()).collect();
        let lang_of: HashMap<&str, Language> = facts
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.language))
            .collect();
        let mut module_of: HashMap<&str, &Symbol> = HashMap::new();
        let mut any_of: HashMap<&str, &Symbol> = HashMap::new();
        let mut in_file: HashMap<&str, Vec<&Symbol>> = HashMap::new();
        for s in &facts.symbols {
            if s.kind == SymbolKind::Module {
                module_of.entry(s.file.as_str()).or_insert(s);
            }
            any_of.entry(s.file.as_str()).or_insert(s);
            in_file.entry(s.file.as_str()).or_default().push(s);
        }

        let mut projects: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for path in &files {
            if path.ends_with(".csproj") {
                projects.entry(parent_dir(path)).or_default().push(path);
            }
        }
        for found in projects.values_mut() {
            found.sort_unstable();
        }

        let go_modules: HashSet<&str> = files
            .iter()
            .filter(|p| p.rsplit('/').next() == Some("go.mod"))
            .map(|p| parent_dir(p))
            .collect();

        let all_paths: Vec<String> = facts.files.iter().map(|f| f.path.clone()).collect();
        let has_c = facts.files.iter().any(|f| f.language.is_c_family());
        let cmake: Cmake = if has_c {
            read_cmake(&all_paths, read)
        } else {
            Cmake::default()
        };
        let c_modules: HashMap<String, String> = if has_c {
            c_module_map(&all_paths)
        } else {
            HashMap::new()
        };
        Self {
            facts,
            repo_name,
            read,
            symbols,
            files,
            lang_of,
            module_of,
            any_of,
            in_file,
            projects,
            go_modules,
            cmake,
            c_modules,
            py_roots: PythonRoots::read(&all_paths, read),
            js_repo: JsRepo::read(&all_paths, read),
        }
    }

    fn nearest_project(&self, dir: &str) -> Option<String> {
        ancestors(dir)
            .into_iter()
            .find(|d| self.projects.contains_key(d))
            .map(str::to_string)
    }

    /// A build or dependency file of a unit, with its text when it can be read.
    fn manifest(&self, path: String) -> Manifest {
        Manifest {
            text: (self.read)(&path).unwrap_or_default(),
            path,
        }
    }

    /// A CMake target of tests: CTest runs it, or it links a test framework,
    /// or every file it holds is test code.
    fn c_tests_target(&self, group: &Group) -> bool {
        let cmake = &self.cmake;
        let target = group.c_target.as_ref().map(|(n, _)| n.as_str());
        // A program that CTest runs as a smoke test is still a program: only
        // a discovery command (`gtest_discover_tests`) says its tests are
        // tests of other code.
        let registered = target.is_some_and(|n| {
            cmake
                .tests
                .iter()
                .any(|t| t.discovered.is_some() && t.target.as_deref() == Some(n))
        });
        let links = target
            .and_then(|n| cmake.targets.iter().find(|t| t.name == n))
            .is_some_and(|t| links_a_test_framework(&t.links));
        registered
            || links
            || (!group.files.is_empty() && group.files.iter().all(|f| is_test_file(f)))
    }

    /// The units of Cargo packages, which the scanner reads itself.
    fn add_crates(&self, units: &mut Units) {
        for krate in &self.facts.crates {
            let entry = [
                format!("{}::main", krate.name),
                format!("{}::main::main", krate.name),
            ]
            .into_iter()
            .find(|q| {
                self.symbols
                    .get(q.as_str())
                    .is_some_and(|s| s.kind == SymbolKind::Function)
            });
            units.rust.insert(krate.name.clone(), units.list.len());
            units.list.push(Unit {
                name: krate.name.clone(),
                package: krate.package.clone(),
                slug: krate.package.clone(),
                dir: krate.dir.clone(),
                description: krate.description.clone(),
                deps: krate.deps.clone(),
                has_lib: krate.has_lib,
                has_bin: krate.has_bin,
                language: Language::Rust,
                manifests: vec![self.manifest(join(&krate.dir, "Cargo.toml"))],
                root: self
                    .symbols
                    .contains_key(krate.name.as_str())
                    .then(|| krate.name.clone()),
                strip: 1,
                entries: entry
                    .filter(|_| krate.has_bin)
                    .map(|symbol| Entry {
                        symbol,
                        declared: true,
                    })
                    .into_iter()
                    .collect(),
                scripts: Vec::new(),
                tests: false,
                lock: None,
                pm: None,
            });
        }
    }

    /// Put each source file of the other languages in the group that holds
    /// it: the files of one unit, before the unit is made.
    fn group_files(&self) -> BTreeMap<(Family, String), Group<'a>> {
        let mut groups: BTreeMap<(Family, String), Group> = BTreeMap::new();
        for file in &self.facts.files {
            let path = file.path.as_str();
            let Some(family) = Family::of(file.language) else {
                continue;
            };
            if family == Family::C {
                // A file of a vendored tree has no module and no unit.
                let Some(module) = self.c_modules.get(path) else {
                    continue;
                };
                let (key, manifest_dir, target) = match self.cmake.target_of(path) {
                    Some(target) => (
                        format!("cmake:{}:{}", target.dir, target.name),
                        Some(target.dir.clone()),
                        Some((target.name.clone(), target.kind == TargetKind::Library)),
                    ),
                    None => (format!("dir:{}", c_folder_unit(module)), None, None),
                };
                let group = groups.entry((family, key)).or_default();
                group.manifest_dir = manifest_dir;
                group.c_target = target;
                group.files.push(path);
                continue;
            }
            let Some(symbol) = self.module_of.get(path).or_else(|| self.any_of.get(path)) else {
                continue;
            };
            let (key, manifest_dir) = self.group_key(family, path, symbol);
            let group = groups.entry((family, key)).or_default();
            group.manifest_dir = manifest_dir;
            group.files.push(path);
        }
        groups
    }

    /// The key of the group a file of a language outside C belongs to, and the
    /// folder of the manifest that defines it, when one does.
    fn group_key(&self, family: Family, path: &str, symbol: &Symbol) -> (String, Option<String>) {
        let files = &self.files;
        let first = symbol.qualified.split("::").next().unwrap_or("");
        let top_dir = path.split_once('/').map_or("", |(dir, _)| dir);
        match family {
            // A file of a regular package belongs to the package that holds
            // it. The rest (namespace folders, loose scripts) belongs to its
            // Python project, the folder of the nearest build file, and
            // without one to the repository's own unit.
            Family::Python => {
                if PythonRoots::in_package(files, path) {
                    let lone = !symbol.qualified.contains("::") && !path.ends_with("__init__.py");
                    (
                        if lone {
                            String::new()
                        } else {
                            first.to_string()
                        },
                        None,
                    )
                } else {
                    match self.py_roots.project_of(path).filter(|p| !p.is_empty()) {
                        Some(project) => (format!("proj:{project}"), Some(project.to_string())),
                        None => (String::new(), None),
                    }
                }
            }
            Family::Js => match nearest_with(files, parent_dir(path), &["package.json"]) {
                Some(dir) => (format!("dir:{dir}"), Some(dir.to_string())),
                None => (format!("top:{top_dir}"), None),
            },
            Family::Java => match nearest_with(files, parent_dir(path), &JAVA_MANIFESTS) {
                Some(dir) => (format!("dir:{dir}"), Some(dir.to_string())),
                None => (format!("pkg:{first}"), None),
            },
            Family::CSharp => match self.nearest_project(parent_dir(path)) {
                Some(dir) => (format!("dir:{dir}"), Some(dir)),
                None => (format!("pkg:{first}"), None),
            },
            // A module holds every package below its `go.mod`, the `cmd`
            // folders of its programs among them.
            Family::Go => match ancestors(parent_dir(path))
                .into_iter()
                .find(|d| self.go_modules.contains(d))
            {
                Some(dir) => (format!("dir:{dir}"), Some(dir.to_string())),
                None => (format!("pkg:{first}"), None),
            },
            Family::C => unreachable!("C files are grouped above"),
        }
    }

    /// Make a unit of a group, unless it holds only configuration files and
    /// test suites.
    fn add_group(&self, build: &mut Build, family: Family, key: &str, group: &Group<'a>) {
        let members: Vec<&Symbol> = group
            .files
            .iter()
            .filter_map(|f| self.in_file.get(f))
            .flatten()
            .copied()
            .collect();
        // Configuration files and test suites alone do not make a unit. A C#
        // project of tests is a project all the same.
        if !members.iter().any(|s| {
            s.kind != SymbolKind::Module && (family == Family::CSharp || !is_test_file(&s.file))
        }) {
            // The files of tests are test code, though they make no unit.
            if family == Family::C {
                let all = self.c_tests_target(group);
                build.units.tests.extend(
                    group
                        .files
                        .iter()
                        .filter(|f| all || is_test_file(f))
                        .map(|f| f.to_string()),
                );
            }
            return;
        }
        let part = self.part_of(family, key, group, members);
        let own_name = self.own_name(&part);
        let dir_name = part.dir_name();
        let pm = (family == Family::Js && !part.manifests.is_empty())
            .then(|| self.js_repo.manager_of(&part.dir));
        let lock = self.lock_of(&part, pm.as_ref());
        let c_test_project = family == Family::C && self.c_tests_target(group);
        let test_project = c_test_project
            || family == Family::CSharp
                && (is_test_name(&own_name)
                    || is_test_name(dir_name)
                    || part.manifests.iter().any(|m| {
                        m.path.ends_with(".csproj") && references_a_test_framework(&m.text)
                    }));
        let is_repo = own_name.is_empty();
        let package = if is_repo {
            self.repo_name.to_string()
        } else {
            own_name
        };
        // The key of a unit that is the repository itself must survive a
        // rename of the checkout folder.
        let name = unique_name(
            if is_repo {
                format!("root-{}", family.suffix())
            } else {
                slug(&package)
            },
            &build.used,
            family,
        );
        build.used.insert(name.to_lowercase());
        let slug = unique_name(slug(&package), &build.used_slugs, family);
        build.used_slugs.insert(slug.to_lowercase());

        let (entries, declared) = self.entries_of(&part, test_project);
        let language = self.dominant_language(group);
        let index = build.units.list.len();
        self.register_files(build, &part, test_project, index);
        let description = match family {
            Family::CSharp => part
                .manifests
                .iter()
                .filter(|m| m.path.ends_with(".csproj"))
                .find_map(|m| {
                    xml_element(&m.text, "Description")
                        .or_else(|| xml_element(&m.text, "PackageDescription"))
                })
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            _ => part.package_json.description.clone(),
        };
        if family == Family::Go && !part.go_path.is_empty() {
            build.go_unit_paths.push((index, part.go_path.clone()));
        }
        build.units.list.push(Unit {
            name,
            package,
            slug,
            description,
            deps: Vec::new(),
            has_lib: group.c_target.as_ref().is_some_and(|(_, lib)| *lib),
            has_bin: !entries.is_empty() || group.c_target.as_ref().is_some_and(|(_, lib)| !*lib),
            language,
            root: part.root(),
            strip: part.common.len(),
            entries: entries
                .into_iter()
                .enumerate()
                .map(|(i, symbol)| Entry {
                    symbol,
                    declared: i < declared,
                })
                .collect(),
            scripts: part.package_json.scripts,
            tests: test_project,
            lock,
            pm,
            dir: part.dir,
            manifests: part.manifests,
        });
    }

    /// The shape of a group: the modules it holds, the folder it stands in,
    /// the build files that belong to it.
    fn part_of<'g>(
        &self,
        family: Family,
        key: &'g str,
        group: &'g Group<'a>,
        members: Vec<&'a Symbol>,
    ) -> Part<'g, 'a> {
        let modules: Vec<&Symbol> = members
            .iter()
            .copied()
            .filter(|s| s.kind == SymbolKind::Module)
            .collect();
        let mut common: Vec<&str> = modules
            .first()
            .map(|m| m.qualified.split("::").collect())
            .unwrap_or_default();
        for m in &modules {
            let shared = common
                .iter()
                .zip(m.qualified.split("::"))
                .take_while(|(a, b)| **a == *b)
                .count();
            common.truncate(shared);
        }
        let mut shared_dir: Option<&str> = None;
        for file in &group.files {
            let mut dir = parent_dir(file);
            if let Some(current) = shared_dir {
                while !(dir.is_empty() || current == dir || current.starts_with(&format!("{dir}/")))
                {
                    dir = parent_dir(dir);
                }
            }
            shared_dir = Some(dir);
        }
        let dir = group
            .manifest_dir
            .clone()
            .unwrap_or_else(|| shared_dir.unwrap_or("").to_string());
        let manifests: Vec<Manifest> = self
            .manifest_paths(family, group, &dir)
            .into_iter()
            .map(|path| self.manifest(path))
            .collect();
        let package_json = match family {
            Family::Js => manifests
                .first()
                .map(|m| parse_package_json(&m.text))
                .unwrap_or_default(),
            _ => PackageJson::default(),
        };
        let go_path = match family {
            Family::Go => manifests
                .first()
                .map(|m| parse_go_mod(&m.text).module)
                .unwrap_or_default(),
            _ => String::new(),
        };
        Part {
            family,
            key,
            group,
            members,
            modules,
            common,
            dir,
            manifests,
            package_json,
            go_path,
        }
    }

    /// The paths of the build files of a group, the primary one first.
    fn manifest_paths(&self, family: Family, group: &Group, dir: &str) -> Vec<String> {
        let files = &self.files;
        match family {
            Family::Js => group
                .manifest_dir
                .iter()
                .map(|d| join(d, "package.json"))
                .collect(),
            Family::Java => group
                .manifest_dir
                .iter()
                .flat_map(|d| JAVA_MANIFESTS.iter().map(move |name| join(d, name)))
                .filter(|p| files.contains(p.as_str()))
                .collect(),
            Family::CSharp => {
                let mut found: Vec<String> = group
                    .manifest_dir
                    .iter()
                    .flat_map(|d| self.projects.get(d.as_str()).into_iter().flatten())
                    .map(|p| p.to_string())
                    .collect();
                if !found.is_empty() {
                    for shared in CSHARP_SHARED {
                        if let Some(at) = nearest_with(files, dir, &[shared]) {
                            found.push(join(at, shared));
                        }
                    }
                }
                found
            }
            Family::Go => {
                let mut found: Vec<String> = group
                    .manifest_dir
                    .iter()
                    .map(|d| join(d, "go.mod"))
                    .collect();
                // The workspace file that lists the module, nearest above.
                if let Some(at) = nearest_with(files, dir, &["go.work"])
                    && !found.is_empty()
                {
                    let work = join(at, "go.work");
                    let listed = (self.read)(&work).is_some_and(|text| {
                        parse_go_work(&text)
                            .iter()
                            .any(|used| resolve_relative(at, used).as_deref() == Some(dir))
                    });
                    if listed {
                        found.push(work);
                    }
                }
                found
            }
            Family::C => self.c_manifest_paths(group, dir),
            Family::Python => nearest_with(files, dir, &PYTHON_MANIFESTS)
                .map(|d| self.python_manifest_paths(d))
                .unwrap_or_default(),
        }
    }

    fn c_manifest_paths(&self, group: &Group, dir: &str) -> Vec<String> {
        let files = &self.files;
        let mut found: Vec<String> = group
            .c_target
            .as_ref()
            .and_then(|(name, _)| self.cmake.targets.iter().find(|t| &t.name == name))
            .map(|t| vec![t.file.clone()])
            .unwrap_or_default();
        for names in [
            &["CMakePresets.json"][..],
            &["vcpkg.json"][..],
            &["conanfile.txt", "conanfile.py"][..],
        ] {
            if let Some(at) = nearest_with(files, dir, names) {
                for name in names {
                    let path = join(at, name);
                    if files.contains(path.as_str()) && !found.contains(&path) {
                        found.push(path);
                    }
                }
            }
        }
        found
    }

    fn python_manifest_paths(&self, d: &str) -> Vec<String> {
        let mut found: Vec<String> = PYTHON_MANIFESTS
            .iter()
            .map(|name| join(d, name))
            .filter(|p| self.files.contains(p.as_str()))
            .collect();
        let mut extra: Vec<String> = self
            .files
            .iter()
            .filter(|p| {
                parent_dir(p) == d
                    && p.ends_with(".txt")
                    && p.rsplit('/')
                        .next()
                        .is_some_and(|n| n.starts_with("requirements"))
                    && !found.iter().any(|f| f == *p)
            })
            .map(|p| p.to_string())
            .collect();
        extra.sort();
        found.extend(extra);
        found
    }

    /// What a unit is called before it is made unique; empty for the
    /// repository's own unit.
    fn own_name(&self, part: &Part) -> String {
        let prefix = part.prefix();
        let dir_name = part.dir_name();
        let (group, key, manifests) = (part.group, part.key, &part.manifests);
        let project_file = manifests
            .first()
            .filter(|m| m.path.ends_with(".csproj"))
            .map(|m| m.path.rsplit('/').next().unwrap_or(&m.path).to_string());
        match part.family {
            Family::Go if !part.go_path.is_empty() => go_module_name(&part.go_path),
            Family::Go => prefix.replace("::", "."),
            Family::CSharp => match &project_file {
                Some(file) => file.strip_suffix(".csproj").unwrap_or(file).to_string(),
                None => prefix.replace("::", "."),
            },
            Family::C => match &group.c_target {
                Some((name, _)) => name.clone(),
                None => key
                    .strip_prefix("dir:")
                    .unwrap_or("")
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_string(),
            },
            Family::Python => match key.strip_prefix("proj:") {
                // A project is named by its build file, else by its folder.
                Some(_) => manifests
                    .iter()
                    .find(|m| m.path.ends_with("pyproject.toml"))
                    .and_then(|m| python_project_name(&m.text))
                    .unwrap_or_else(|| dir_name.to_string()),
                None => key.to_string(),
            },
            Family::Js if !part.package_json.name.is_empty() => part.package_json.name.clone(),
            Family::Js if group.manifest_dir.is_none() => {
                key.strip_prefix("top:").unwrap_or("").to_string()
            }
            Family::Js => dir_name.to_string(),
            Family::Java if group.manifest_dir.is_some() => dir_name.to_string(),
            Family::Java => prefix.replace("::", "."),
        }
    }

    /// The lock file of a unit's packages, where its language has one.
    fn lock_of(&self, part: &Part, pm: Option<&cw_parse::PmInfo>) -> Option<Manifest> {
        let (group, dir) = (part.group, &part.dir);
        let beside = |lock: &str| {
            group
                .manifest_dir
                .as_deref()
                .map(|d| join(d, lock))
                .filter(|p| self.files.contains(p.as_str()))
                .map(|path| self.manifest(path))
        };
        match part.family {
            Family::Js => pm
                .and_then(|pm| pm.lock.clone())
                .map(|path| self.manifest(path)),
            Family::CSharp => beside(CSHARP_LOCK),
            Family::Go => beside(GO_LOCK),
            Family::C => nearest_with(&self.files, dir, &["conan.lock"])
                .map(|d| join(d, "conan.lock"))
                .map(|path| self.manifest(path)),
            // A Kotlin module takes its libraries from the version catalog
            // more often than not: the nearest `gradle/libs.versions.toml`
            // above it stands where a lock file does for the others. A
            // module of Java alone is left as it was.
            Family::Java
                if group
                    .files
                    .iter()
                    .any(|f| Language::from_path(f) == Language::Kotlin) =>
            {
                nearest_with(&self.files, dir, &[GRADLE_CATALOG])
                    .map(|d| join(d, GRADLE_CATALOG))
                    .map(|path| self.manifest(path))
            }
            _ => None,
        }
    }

    /// Where a unit's code starts running, as qualified names, and how many of
    /// them are the unit's own way in.
    fn entries_of(&self, part: &Part, test_project: bool) -> (Vec<String>, usize) {
        let family = part.family;
        let members = &part.members;
        let mut entries: Vec<String> = Vec::new();
        let mut declared = 0;
        match family {
            Family::Python => {
                let mut scripts: Vec<&Symbol> = part
                    .modules
                    .iter()
                    .copied()
                    .filter(|m| {
                        !is_test_file(&m.file)
                            && (m.name == "__main__"
                                || m.attrs.iter().any(|a| a == MAIN_GUARD_ATTR))
                    })
                    .collect();
                scripts.sort_by_key(|m| (m.name != "__main__", m.qualified.as_str()));
                declared = scripts.iter().filter(|m| m.name == "__main__").count();
                entries.extend(scripts.iter().map(|m| m.qualified.clone()));
            }
            Family::Js => {
                for spec in &part.package_json.entries {
                    if let Some(module) = resolve_js_entry(&self.files, &part.dir, spec)
                        .and_then(|file| self.module_of.get(file.as_str()))
                        && !entries.contains(&module.qualified)
                    {
                        entries.push(module.qualified.clone());
                    }
                }
                declared = entries.len();
            }
            Family::CSharp => {
                entries.extend(
                    members
                        .iter()
                        .filter(|s| is_csharp_entry(s) && !is_test_file(&s.file) && !test_project)
                        .map(|s| s.qualified.clone()),
                );
                entries.sort();
            }
            Family::Go => {
                entries.extend(
                    members
                        .iter()
                        .filter(|s| is_go_entry(s, &self.symbols))
                        .map(|s| s.qualified.clone()),
                );
                entries.sort();
            }
            Family::C => {
                entries.extend(
                    members
                        .iter()
                        .filter(|s| is_c_entry(s) && !test_project)
                        .map(|s| s.qualified.clone()),
                );
                entries.sort();
            }
            Family::Java => {
                entries.extend(
                    members
                        .iter()
                        .filter(|s| {
                            (s.kind == SymbolKind::Method
                                && s.name == "main"
                                && s.signature.contains("static")
                                && s.signature.contains("String")
                                && !is_test_file(&s.file))
                                || is_kotlin_entry(s)
                        })
                        .map(|s| s.qualified.clone()),
                );
                entries.sort();
            }
        }
        // A lone `main` is the module's way in; a lone script is still
        // just a script and keeps its own name.
        if matches!(
            family,
            Family::Java | Family::CSharp | Family::Go | Family::C
        ) && entries.len() == 1
        {
            declared = 1;
        }
        (entries, declared)
    }

    /// The language most of a group's files are written in.
    fn dominant_language(&self, group: &Group) -> Language {
        let mut counts: BTreeMap<&str, (usize, Language)> = BTreeMap::new();
        for file in &group.files {
            // A `.h` is C or C++ as the scan decided.
            let language = self
                .lang_of
                .get(file)
                .copied()
                .unwrap_or_else(|| Language::from_path(file));
            counts.entry(language.as_str()).or_insert((0, language)).0 += 1;
        }
        counts
            .values()
            .max_by_key(|(count, _)| *count)
            .map_or(Language::Other, |(_, language)| *language)
    }

    /// Say which unit each file of a group belongs to, which of them are
    /// test code, and which unit a CMake target made.
    fn register_files(&self, build: &mut Build, part: &Part, test_project: bool, index: usize) {
        let (family, group) = (part.family, part.group);
        for file in &group.files {
            build.units.by_file.insert(file.to_string(), index);
        }
        if family == Family::CSharp {
            let holds_test = |file: &str| {
                test_project
                    || is_test_file(file)
                    || self.in_file.get(file).is_some_and(|symbols| {
                        symbols
                            .iter()
                            .any(|s| s.attrs.iter().any(|a| is_csharp_test_attribute(a)))
                    })
            };
            build.units.tests.extend(
                group
                    .files
                    .iter()
                    .filter(|f| holds_test(f))
                    .map(|f| f.to_string()),
            );
        }
        if family == Family::C {
            build.units.tests.extend(
                group
                    .files
                    .iter()
                    .filter(|f| {
                        test_project
                            || is_test_file(f)
                            || self.in_file.get(*f).is_some_and(|symbols| {
                                symbols
                                    .iter()
                                    .any(|s| s.attrs.iter().any(|a| a == TEST_ATTR))
                            })
                    })
                    .map(|f| f.to_string()),
            );
            if let Some((name, _)) = &group.c_target {
                build.c_unit_of_target.insert(name.clone(), index);
            }
        }
    }
}

impl Part<'_, '_> {
    /// The module path every module of the group nests in.
    fn prefix(&self) -> String {
        self.common.join("::")
    }

    /// Qualified name of the module every other module of the group nests in.
    fn root(&self) -> Option<String> {
        let prefix = self.prefix();
        self.modules
            .iter()
            .find(|m| m.qualified == prefix)
            .map(|m| m.qualified.clone())
    }

    fn dir_name(&self) -> &str {
        self.dir.rsplit('/').next().unwrap_or("")
    }
}

/// `base`, or `base` with the family's suffix and a number when a unit of
/// that name exists already.
fn unique_name(base: String, used: &HashSet<String>, family: Family) -> String {
    let mut candidate = base.clone();
    let mut n = 1;
    while used.contains(&candidate.to_lowercase()) {
        candidate = match n {
            1 => format!("{base}-{}", family.suffix()),
            n => format!("{base}-{}-{n}", family.suffix()),
        };
        n += 1;
    }
    candidate
}
