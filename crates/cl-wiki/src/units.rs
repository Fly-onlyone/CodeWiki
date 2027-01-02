//! Units: the top-level parts of a repository, each with its own folder under
//! `01-Core`.
//!
//! A Cargo package is a unit. Code in other languages has no manifest the
//! scanner understands, so its units are derived here from the layout: a
//! Python top-level package, a JavaScript or TypeScript package directory, a
//! Java build module, a C# project, a Go module. Every unit has the same shape, so
//! planning and rendering treat them alike.

use std::collections::{HashMap, HashSet};

use cl_core::{Language, Symbol};
use cl_parse::PmInfo;

use crate::backstage::is_backstage_path;

mod detect;
mod discover;
mod package_json;
#[cfg(test)]
mod tests;
mod xml;

pub use detect::is_test_file;
pub(crate) use detect::{
    is_csharp_test_attribute, is_jvm_test_file, is_kotlin_entry, links_a_test_framework,
    references_a_test_framework,
};
pub use discover::discover;
pub(crate) use xml::{xml_attribute, xml_element, xml_elements};

/// A build or dependency file that belongs to a unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Repo-relative path.
    pub path: String,
    /// Contents, empty when the file was not read.
    pub text: String,
}

/// A symbol where execution starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Qualified name of the function or module that runs first.
    pub symbol: String,
    /// True when the entry is the unit's one obvious way in: a Rust `main`,
    /// `__main__.py`, an entry named in `package.json`, or the only Java
    /// `main` method.
    pub declared: bool,
}

/// One top-level part of the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// Stable key, unique in the repository; note ids are built from it.
    pub name: String,
    /// Name shown to readers.
    pub package: String,
    /// Folder under `01-Core` and tag; safe in a path and in frontmatter.
    pub slug: String,
    /// Repo-relative directory, empty for the repository root.
    pub dir: String,
    pub description: String,
    /// Names of the units and outside packages this unit depends on.
    pub deps: Vec<String>,
    pub has_lib: bool,
    pub has_bin: bool,
    pub language: Language,
    /// Build files, the primary one first.
    pub manifests: Vec<Manifest>,
    /// Qualified name of the module every other module of the unit nests in.
    pub root: Option<String>,
    /// Leading segments of a qualified name that say nothing inside the unit.
    pub strip: usize,
    pub entries: Vec<Entry>,
    /// Script names from `package.json`.
    pub scripts: Vec<String>,
    /// True when the unit is a project of tests, which has no notes about
    /// its code.
    pub tests: bool,
    /// The lock file of the unit's packages, kept out of `manifests` so that
    /// a lock does not count among the files a note describes. For a Gradle
    /// module with Kotlin files it is the version catalog.
    pub lock: Option<Manifest>,
    /// The package manager of a JavaScript or TypeScript unit, and where it
    /// installs from; `None` for every other language and for a folder with
    /// no `package.json`.
    pub pm: Option<PmInfo>,
}

impl Unit {
    pub fn is_rust(&self) -> bool {
        self.language == Language::Rust
    }

    /// True when a build file of the unit mentions `package` as a whole word.
    pub fn declares(&self, package: &str) -> Vec<&str> {
        let needle = package.to_lowercase();
        let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
        self.manifests
            .iter()
            .filter(|m| {
                let text = m.text.to_lowercase();
                text.match_indices(&needle).any(|(at, _)| {
                    !text[..at].chars().next_back().is_some_and(part)
                        && !text[at + needle.len()..].chars().next().is_some_and(part)
                })
            })
            .map(|m| m.path.as_str())
            .collect()
    }
}

/// Every unit of a repository and the lookup from code to unit.
#[derive(Debug, Default)]
pub struct Units {
    pub list: Vec<Unit>,
    /// Crate name as used in paths -> unit.
    rust: HashMap<String, usize>,
    /// Source file of another language -> unit.
    by_file: HashMap<String, usize>,
    /// Files outside Rust whose code is test code, by their contents and
    /// their project, not by their name alone.
    tests: HashSet<String>,
    /// True when the repository's C or C++ code has tests: test files, or
    /// tests registered with CTest.
    c_tests: bool,
}

impl Units {
    /// True when the repository has tests written in C or C++.
    pub fn c_tests(&self) -> bool {
        self.c_tests
    }

    /// Index of the unit that holds `symbol`.
    pub fn index_of(&self, symbol: &Symbol) -> Option<usize> {
        if Language::from_path(&symbol.file) == Language::Rust {
            self.rust_index(&symbol.qualified)
        } else {
            self.by_file.get(&symbol.file).copied()
        }
    }

    /// Index of the crate a Rust path starts in.
    pub fn rust_index(&self, qualified: &str) -> Option<usize> {
        self.rust
            .get(qualified.split("::").next().unwrap_or(""))
            .copied()
    }

    /// True for a source file the units found to be test code: one that
    /// holds a test, or sits in a project of tests.
    pub fn is_test(&self, file: &str) -> bool {
        self.tests.contains(file)
    }

    /// Unit of a source file outside Rust.
    pub fn of_file(&self, file: &str) -> Option<&Unit> {
        self.by_file.get(file).map(|i| &self.list[*i])
    }

    /// Index in [`Units::list`] of the unit of a source file outside Rust.
    pub fn index_of_file(&self, file: &str) -> Option<usize> {
        self.by_file.get(file).copied()
    }

    pub fn by_name(&self, name: &str) -> Option<&Unit> {
        self.list.iter().find(|u| u.name == name)
    }

    pub fn all_rust(&self) -> bool {
        // No unit at all is no Rust either.
        !self.list.is_empty() && self.list.iter().all(Unit::is_rust)
    }
}

/// What a program with a window of its own, or a page in a browser, is built
/// on, in the languages mapped here; `-` and `_` read the same.
const WINDOW_TOOLKITS: [&str; 30] = [
    "gpui",
    "gpui_kit",
    "tauri",
    "winit",
    "eframe",
    "iced",
    "slint",
    "dioxus",
    "gtk4",
    "bevy",
    "leptos",
    "yew",
    "electron",
    "react_dom",
    "react_native",
    "expo",
    "next",
    "nuxt",
    "vue",
    "svelte",
    "@angular/core",
    "solid_js",
    "pyqt5",
    "pyqt6",
    "pyside6",
    "kivy",
    "textual",
    "streamlit",
    "avalonia",
    "fyne.io/fyne/v2",
];

/// The program a newcomer means by "the app": of those with a window, if
/// there are any, the one built from the most parts of the repository. Tests,
/// benchmarks and tools are never it. `None` when nothing here is a program.
pub(crate) fn main_program(units: &Units) -> Option<&Unit> {
    let same = |name: &str| name.replace('-', "_").to_lowercase();
    let by_name: HashMap<String, usize> = units
        .list
        .iter()
        .enumerate()
        .flat_map(|(index, unit)| [(same(&unit.name), index), (same(&unit.package), index)])
        .collect();
    let reached = |start: usize| {
        let mut seen = HashSet::from([start]);
        let mut next = vec![start];
        while let Some(unit) = next.pop() {
            for dep in &units.list[unit].deps {
                if let Some(&dep) = by_name.get(&same(dep))
                    && seen.insert(dep)
                {
                    next.push(dep);
                }
            }
        }
        seen
    };
    // An app may reach the toolkit through a part of its own.
    let windowed = |parts: &HashSet<usize>| {
        parts
            .iter()
            .flat_map(|part| &units.list[*part].deps)
            .any(|dep| WINDOW_TOOLKITS.contains(&same(dep).as_str()))
    };
    units
        .list
        .iter()
        .enumerate()
        .filter(|(_, unit)| {
            let program = unit.has_bin || !unit.entries.is_empty();
            // A file in its folder stands for the unit.
            program && !unit.tests && !is_backstage_path(&join(&unit.dir, "main"))
        })
        .max_by_key(|(index, unit)| {
            let parts = reached(*index);
            (
                windowed(&parts),
                parts.len(),
                std::cmp::Reverse(unit.name.as_str()),
            )
        })
        .map(|(_, unit)| unit)
}

/// Language family: one unit never mixes two of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Family {
    Python,
    Js,
    Java,
    CSharp,
    Go,
    /// C and C++ together: they share headers, and one CMake target holds both.
    C,
}

impl Family {
    fn of(language: Language) -> Option<Self> {
        match language {
            Language::Python => Some(Self::Python),
            Language::TypeScript | Language::JavaScript => Some(Self::Js),
            // A Gradle or Maven module holds both languages side by side.
            Language::Java | Language::Kotlin => Some(Self::Java),
            Language::CSharp => Some(Self::CSharp),
            Language::Go => Some(Self::Go),
            Language::C | Language::Cpp => Some(Self::C),
            _ => None,
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::Js => "js",
            Self::Java => "java",
            Self::CSharp => "csharp",
            Self::Go => "go",
            Self::C => "c",
        }
    }
}

/// The folder unit a module belongs to when no CMake target says: the project
/// folder under a container (`libs/net`), else its first name (`net` for
/// `net::socket`), else the root.
fn c_folder_unit(module: &str) -> String {
    let segments: Vec<&str> = module.split("::").collect();
    if segments.len() >= 3
        && [
            "libs", "apps", "packages", "projects", "modules", "services", "plugins", "tests",
            "test", "samples", "examples",
        ]
        .contains(&segments[0].to_ascii_lowercase().as_str())
    {
        format!("{}/{}", segments[0], segments[1])
    } else if segments.len() >= 2 {
        segments[0].to_string()
    } else {
        String::new()
    }
}

/// The repo-relative path that the relative `target` names from `dir`, with
/// its `..` and `.` segments resolved and either slash accepted; `None`
/// when it climbs out of the repository.
pub(crate) fn resolve_relative(dir: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for segment in target.split(['/', '\\']) {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Lowercase name safe as a folder and as a tag.
pub(crate) fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() || c == '_' {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "code".to_string()
    } else {
        out
    }
}

/// What a Go module is called: the last element of its path, leaving out a
/// major-version element (`github.com/acme/app/v2` is `app`).
fn go_module_name(path: &str) -> String {
    let mut segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if segments.len() > 1
        && segments.last().is_some_and(|last| {
            last.strip_prefix('v')
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
    {
        segments.pop();
    }
    segments.last().copied().unwrap_or("").to_string()
}

fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn join(dir: &str, file: &str) -> String {
    if dir.is_empty() {
        file.to_string()
    } else {
        format!("{dir}/{file}")
    }
}

/// `dir` and each of its ancestors, nearest first, ending at the root (`""`).
fn ancestors(dir: &str) -> Vec<&str> {
    let mut out = vec![dir];
    let mut current = dir;
    while let Some((parent, _)) = current.rsplit_once('/') {
        out.push(parent);
        current = parent;
    }
    if !dir.is_empty() {
        out.push("");
    }
    out
}

/// Nearest directory at or above `dir` that holds one of `names`.
fn nearest_with<'a>(files: &HashSet<&str>, dir: &'a str, names: &[&str]) -> Option<&'a str> {
    ancestors(dir).into_iter().find(|d| {
        names
            .iter()
            .any(|name| files.contains(join(d, name).as_str()))
    })
}
