//! Rendering of planned notes into Markdown in the vault's house style.
//!
//! This is the keyless path: every sentence is derived from structural facts
//! and doc comments. An LLM writer may later replace the prose, but the
//! structure produced here is the contract the linter enforces.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use cl_core::{Language, Symbol, SymbolKind, Visibility};
use cl_vault::{NoteKind, Registry, TESTED_BY_SECTION};

use crate::MAX_LISTED;
use crate::analyze::{DEPENDENCY_KINDS, Joined};
use crate::commands;
use crate::doctext::{clean_inline, doc_body, ensure_period, first_sentence};
use crate::filemap;
use crate::manifests;
use crate::plan::{Plan, Planned, Repo, Subject};
use crate::units::Unit;
use crate::words::{count, join_and, path_span, title_safe};
use crate::zones::{
    ZONE_ARCHITECTURE, ZONE_CORE, ZONE_INTEGRATIONS, ZONE_OPERATIONS, ZONE_PATTERNS,
};

// The walk-through of a note's calls, which only rendering uses.
mod ci;
mod crate_note;
mod explain;
mod flows;
mod index;
mod integration;
mod summary;
mod test_notes;

const MAX_NAMES: usize = 4;
/// Build files named on one line of an integration note.
const MAX_MANIFESTS: usize = 3;
/// Modules listed in the note of a unit that has no root module.
const MAX_UNIT_MODULES: usize = 12;
/// Notes the home note names of a folder of hand-written notes that has
/// no map note of its own.
const MAX_HAND_NOTES: usize = 8;

/// Note-level dependency edges: note id -> other note id -> symbol names.
type NoteDeps = HashMap<String, BTreeMap<String, BTreeSet<String>>>;

/// A top folder of the vault that holds notes their owner wrote by hand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HandZone {
    /// Whether the folder has a map note of its owner's, `_index.md`.
    pub index: bool,
    /// Names of its notes, without the map note.
    pub notes: Vec<String>,
}

pub struct RenderCtx<'a> {
    pub repo: &'a Repo<'a>,
    pub plan: &'a Plan,
    pub registry: &'a Registry,
    pub repo_name: &'a str,
    pub summaries: HashMap<String, String>,
    /// The folders of the notes written by hand, by folder name. The home
    /// note links each one that none of its other sections reaches, so
    /// that a note of its owner is never cut off from the map.
    pub hand_zones: BTreeMap<String, HandZone>,
    /// The features the home note goes on naming while their list cannot be
    /// read, as it has them.
    pub(crate) kept_features: Option<String>,
    /// Ids of the flows behind the scenes, which the home note leaves out.
    pub(crate) behind: std::collections::HashSet<String>,
    /// Ids of the notes this run will write or keep.
    planned: std::collections::HashSet<String>,
    depends_on: NoteDeps,
    used_by: NoteDeps,
    /// What tests reach the code of each module, type and crate note, by id.
    tested: HashMap<String, test_notes::Tested>,
    /// The ids of the notes that cover each source file, the most specific
    /// first; built when a workflow note first links a file.
    file_notes: std::cell::OnceCell<HashMap<String, Vec<String>>>,
    /// The planned notes by folder, for the map notes.
    dirs: index::Dirs<'a>,
    /// The functions and methods outside test code that each note
    /// documents, by note id, in the order of the facts; built when the
    /// walk of a note first asks. A pass over every symbol for each note
    /// grows with notes times symbols.
    functions: std::cell::OnceCell<HashMap<&'a str, Vec<&'a Symbol>>>,
    /// The symbols programs start at, of every unit.
    entry_points: std::cell::OnceCell<std::collections::HashSet<&'a str>>,
    /// The name of the unit that is the app, if one is
    /// (`units::main_program`).
    main_program: std::cell::OnceCell<Option<String>>,
}

impl<'a> RenderCtx<'a> {
    pub fn new(
        repo: &'a Repo<'a>,
        plan: &'a Plan,
        registry: &'a Registry,
        repo_name: &'a str,
    ) -> Self {
        let mut depends_on: NoteDeps = HashMap::new();
        let mut used_by: NoteDeps = HashMap::new();
        let joined = Joined::of(&repo.symbols, &repo.facts.edges);
        for e in repo
            .facts
            .edges
            .iter()
            .filter(|e| DEPENDENCY_KINDS.contains(&e.kind) && joined.holds(e))
        {
            let (Some(from), Some(to)) = (plan.owner.get(&e.src), plan.owner.get(&e.dst)) else {
                continue;
            };
            if from == to {
                continue;
            }
            // A test is no user of the code it tests. The note of its module or
            // unit owns it, so that note would be named as a user for its tests
            // alone; "Tested by" says what tests the code.
            if repo.symbols.get(&*e.src).is_some_and(|s| repo.is_test(s)) {
                continue;
            }
            let name = |q: &str| q.rsplit("::").next().unwrap_or(q).to_string();
            depends_on
                .entry(from.clone())
                .or_default()
                .entry(to.clone())
                .or_default()
                .insert(name(&e.dst));
            used_by
                .entry(to.clone())
                .or_default()
                .entry(from.clone())
                .or_default()
                .insert(name(&e.src));
        }
        let mut ctx = Self {
            repo,
            plan,
            registry,
            repo_name,
            summaries: HashMap::new(),
            hand_zones: BTreeMap::new(),
            kept_features: None,
            behind: Default::default(),
            planned: plan.notes.iter().map(|n| n.id.clone()).collect(),
            depends_on,
            used_by,
            tested: test_notes::tested(repo, plan),
            file_notes: std::cell::OnceCell::new(),
            dirs: index::Dirs::new(plan),
            functions: std::cell::OnceCell::new(),
            entry_points: std::cell::OnceCell::new(),
            main_program: std::cell::OnceCell::new(),
        };
        ctx.summaries = plan
            .notes
            .iter()
            .map(|n| (n.id.clone(), ctx.summary(n)))
            .collect();
        ctx
    }

    /// The functions and methods outside test code that the note `id`
    /// documents, in the order of the facts.
    pub(crate) fn functions_of(&self, id: &str) -> &[&'a Symbol] {
        self.functions
            .get_or_init(|| {
                let mut out: HashMap<&'a str, Vec<&'a Symbol>> = HashMap::new();
                for s in self
                    .repo
                    .facts
                    .symbols
                    .iter()
                    .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
                {
                    if let Some(owner) = self.plan.owner.get(&s.qualified)
                        && !self.repo.is_test(s)
                    {
                        out.entry(owner.as_str()).or_default().push(s);
                    }
                }
                out
            })
            .get(id)
            .map_or(&[], Vec::as_slice)
    }

    /// The symbols programs start at, of every unit.
    pub(crate) fn entry_points(&self) -> &std::collections::HashSet<&'a str> {
        self.entry_points.get_or_init(|| {
            self.repo
                .units
                .list
                .iter()
                .flat_map(|u| u.entries.iter().map(|e| e.symbol.as_str()))
                .collect()
        })
    }

    /// Wikilink to the note with `id`, or `None` when it is not in the vault.
    pub fn link(&self, id: &str) -> Option<String> {
        // The registry also holds notes from earlier runs that this run is
        // about to delete. Only link to notes that will exist afterwards:
        // those planned now, and adopted notes.
        if !self.planned.contains(id) && !id.starts_with("adopted:") {
            return None;
        }
        let entry = self.registry.by_id(id)?;
        let stem = entry.path.strip_suffix(".md").unwrap_or(&entry.path);
        Some(match entry.kind {
            NoteKind::Home => "[[_HOME]]".to_string(),
            NoteKind::Index => {
                let dir = stem.strip_suffix("/_index").unwrap_or(stem);
                let label = dir.rsplit('/').next().unwrap_or(dir);
                format!("[[{stem}|{}]]", zone_label(label))
            }
            _ => format!("[[{}]]", stem.rsplit('/').next().unwrap_or(stem)),
        })
    }

    fn name(&self, id: &str) -> String {
        self.registry
            .by_id(id)
            .map(|e| {
                let stem = e.path.strip_suffix(".md").unwrap_or(&e.path);
                stem.rsplit('/').next().unwrap_or(stem).to_string()
            })
            .unwrap_or_else(|| id.to_string())
    }

    /// The language a unit is called after: the one with more files. A
    /// Gradle or Maven module that holds both Java and Kotlin is named for
    /// both, the larger first (`Kotlin and Java`, and Kotlin on a tie).
    fn unit_language(&self, unit: &Unit) -> String {
        if matches!(unit.language, Language::Java | Language::Kotlin) {
            let files = |language: Language| {
                self.repo
                    .facts
                    .files
                    .iter()
                    .filter(|f| f.language == language)
                    .filter(|f| {
                        self.repo
                            .units
                            .of_file(&f.path)
                            .is_some_and(|u| u.name == unit.name)
                    })
                    .count()
            };
            let (other, name) = if unit.language == Language::Kotlin {
                (Language::Java, "Kotlin and Java")
            } else {
                (Language::Kotlin, "Java and Kotlin")
            };
            if files(other) > 0 {
                return name.to_string();
            }
        }
        language_name(unit.language).to_string()
    }

    /// The languages of the repository and how many units each has, the
    /// language with the most source files first.
    fn composition(&self) -> (Vec<String>, Vec<String>) {
        let mut counts: Vec<(Language, usize)> = Vec::new();
        for unit in &self.repo.units.list {
            match counts.iter_mut().find(|(l, _)| *l == unit.language) {
                Some((_, n)) => *n += 1,
                None => counts.push((unit.language, 1)),
            }
        }
        let files = |language: Language| {
            self.repo
                .facts
                .files
                .iter()
                .filter(|f| f.language == language)
                .count()
        };
        counts.sort_by(|a, b| {
            files(b.0)
                .cmp(&files(a.0))
                .then((b.0 == Language::Rust).cmp(&(a.0 == Language::Rust)))
                .then(a.0.as_str().cmp(b.0.as_str()))
        });
        let mixed = counts.len() > 1;
        let parts = counts
            .iter()
            .map(|(language, n)| {
                let what = count(*n, unit_noun(*language));
                if mixed && *language != Language::Rust {
                    let (number, noun) = what.split_once(' ').unwrap_or(("", &what));
                    format!("{number} {} {noun}", language_name(*language))
                } else {
                    what
                }
            })
            .collect();
        (
            counts
                .iter()
                .map(|(l, _)| language_name(*l).to_string())
                .collect(),
            parts,
        )
    }

    /// How a reader names the entry point `entry`: `main` in Rust, the file
    /// for a script or for the top-level statements of a C# file,
    /// `Class.main` in Java.
    fn entry_label(&self, entry: &str) -> String {
        let Some(symbol) = self.repo.symbols.get(entry) else {
            return "main".into();
        };
        if Language::from_path(&symbol.file) == Language::Rust {
            return "main".into();
        }
        if Language::from_path(&symbol.file) == Language::Go {
            // The folder of the program, relative to its module: what
            // `go run` is given.
            let unit_dir = self
                .repo
                .units
                .of_file(&symbol.file)
                .map_or("", |u| u.dir.as_str());
            let folder = symbol.file.rsplit_once('/').map_or("", |(dir, _)| dir);
            let relative = folder
                .strip_prefix(unit_dir)
                .unwrap_or(folder)
                .trim_start_matches('/');
            return if relative.is_empty() {
                symbol
                    .file
                    .rsplit('/')
                    .next()
                    .unwrap_or(&symbol.file)
                    .to_string()
            } else {
                relative.to_string()
            };
        }
        // A function at the top of a C# or Kotlin file stands in no type: it
        // is known by its file.
        let top_level = symbol.kind == SymbolKind::Function
            && matches!(
                Language::from_path(&symbol.file),
                Language::CSharp | Language::Kotlin | Language::C | Language::Cpp
            );
        match symbol.kind {
            SymbolKind::Module => symbol
                .file
                .rsplit('/')
                .next()
                .unwrap_or(&symbol.file)
                .to_string(),
            _ if top_level => symbol
                .file
                .rsplit('/')
                .next()
                .unwrap_or(&symbol.file)
                .to_string(),
            _ => {
                let parent = symbol.parent.as_deref().unwrap_or("");
                format!(
                    "{}.{}",
                    parent.rsplit("::").next().unwrap_or(parent),
                    symbol.name
                )
            }
        }
    }

    /// Bullets for a note-level dependency map.
    fn dep_bullets(&self, map: &NoteDeps, id: &str, verb: &str) -> String {
        let Some(targets) = map.get(id) else {
            return String::new();
        };
        let mut rows: Vec<(&String, &BTreeSet<String>)> = targets.iter().collect();
        rows.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
        rows.iter()
            .filter_map(|(target, names)| {
                let link = self.link(target)?;
                let listed: Vec<String> = names
                    .iter()
                    .take(MAX_NAMES)
                    .map(|n| format!("`{n}`"))
                    .collect();
                Some(format!("- {link} — {verb} {}", listed.join(", ")))
            })
            .take(MAX_LISTED)
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn render(&self, note: &Planned) -> String {
        let mut doc = Doc::new(note, &self.summaries[&note.id]);
        match &note.subject {
            Subject::Crate(name) => self.render_crate(&mut doc, note, name),
            Subject::Module(q) => self.render_module(&mut doc, note, q),
            Subject::Type(q) => self.render_type(&mut doc, note, q),
            Subject::CrateFlow => self.render_crate_flow(&mut doc, note),
            Subject::StartupFlow {
                entry, messages, ..
            } => self.render_startup_flow(&mut doc, note, entry, messages),
            Subject::Integration(krate) => self.render_integration(&mut doc, note, krate),
            Subject::TraitPattern(q) => self.render_pattern(&mut doc, note, q),
            Subject::Operations => self.render_operations(&mut doc, note),
            Subject::FileUnit(name) => {
                if let Some(unit) = self.plan.files.unit(name) {
                    let link = |id: &str| self.link(id);
                    for (heading, body) in filemap::unit_sections(&self.plan.files, unit, &link) {
                        doc.section(heading, body);
                    }
                }
            }
            Subject::Folder(dir) => {
                if let Some(folder) = self.plan.files.folder(dir) {
                    let link = |id: &str| self.link(id);
                    for (heading, body) in filemap::folder_sections(&self.plan.files, folder, &link)
                    {
                        doc.section(heading, body);
                    }
                }
            }
            Subject::Suite(id) => self.render_suite(&mut doc, note, id),
            Subject::Testing => self.render_testing(&mut doc, note),
            Subject::Workflow(path) => self.render_workflow(&mut doc, note, path),
            Subject::PushToRelease => self.render_push_to_release(&mut doc, note),
            Subject::Index(dir) => return self.render_index(note, dir),
            Subject::Home => return self.render_home(note),
            Subject::Feature(feature) => {
                let known = |id: &str| self.planned.contains(id) || id.starts_with("adopted:");
                return crate::features::render(note, feature, self.registry, &known);
            }
        }
        doc.finish()
    }

    fn see_also(&self, extra: &[Option<String>]) -> String {
        let mut lines = vec!["- [[_index]]".to_string()];
        for link in extra.iter().flatten() {
            let line = format!("- {link}");
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        lines.join("\n")
    }
}

/// Accumulates a note's sections; empty ones are dropped.
struct Doc {
    head: String,
    sections: Vec<cl_vault::Section>,
}

impl Doc {
    fn new(note: &Planned, summary: &str) -> Self {
        let mut head = front(&note.tags);
        head.push_str(&format!("# {}\n\n> {summary}\n", note.title));
        Self {
            head,
            sections: Vec::new(),
        }
    }

    fn section(&mut self, heading: &str, body: String) {
        self.sections.push(cl_vault::Section {
            heading: heading.to_string(),
            body,
        });
    }

    /// The note. Its layout is the vault's, which also puts an agent's
    /// sections into a note: the two cannot drift apart.
    fn finish(self) -> String {
        cl_vault::note::join(&self.head, &self.sections)
    }
}

pub(crate) fn front(tags: &[String]) -> String {
    format!("---\ntags: [{}]\n---\n\n", tags.join(", "))
}

/// `01-Core` -> `Core`; other folder names are kept.
fn zone_label(segment: &str) -> &str {
    match segment.split_once('-') {
        Some((number, rest)) if number.len() == 2 && number.chars().all(|c| c.is_ascii_digit()) => {
            rest
        }
        _ => segment,
    }
}

fn top_children<'a>(repo: &Repo<'a>, parent: &str, limit: usize) -> Vec<&'a Symbol> {
    let mut items: Vec<&Symbol> = repo
        .children_of(parent)
        .iter()
        .copied()
        .filter(|s| s.kind != SymbolKind::Module)
        .collect();
    items.sort_by(|a, b| {
        (b.visibility == Visibility::Public)
            .cmp(&(a.visibility == Visibility::Public))
            .then(
                repo.subtree_rank(&b.qualified)
                    .total_cmp(&repo.subtree_rank(&a.qualified)),
            )
            .then(a.name.cmp(&b.name))
    });
    items.truncate(limit);
    items
}

fn language_name(language: Language) -> &'static str {
    match language {
        Language::Rust => "Rust",
        Language::Python => "Python",
        Language::TypeScript => "TypeScript",
        Language::JavaScript => "JavaScript",
        Language::Java => "Java",
        Language::Kotlin => "Kotlin",
        Language::CSharp => "C#",
        Language::Go => "Go",
        Language::C => "C",
        Language::Cpp => "C++",
        _ => "source",
    }
}

/// What one unit of a language is called.
fn unit_noun(language: Language) -> &'static str {
    match language {
        Language::Rust => "crate",
        Language::Java | Language::Kotlin => "module",
        Language::CSharp => "project",
        Language::Go => "module",
        Language::C | Language::Cpp => "project",
        _ => "package",
    }
}

/// `crate` when only Rust files import the dependency, else `package`.
fn external_noun(files: &BTreeSet<&str>) -> &'static str {
    if files
        .iter()
        .all(|f| Language::from_path(f) == Language::Rust)
    {
        "crate"
    } else {
        "package"
    }
}

/// The files, besides the header a symbol stands in, that define what the
/// header declares (C and C++).
fn implementation_files(symbol: &Symbol) -> Vec<&str> {
    symbol
        .attrs
        .iter()
        .filter_map(|a| a.strip_prefix(cl_parse::IMPL_ATTR))
        .collect()
}

/// A member of a C++ interface as the override a class that takes it on
/// writes: `virtual` goes, `override` comes, and a pure virtual's `= 0` goes.
fn cpp_override(signature: &str) -> String {
    let mut text = signature.trim().trim_end_matches(';').trim().to_string();
    if let Some(rest) = text.strip_prefix("virtual ") {
        text = rest.to_string();
    }
    for tail in ["= 0", "= default", "= delete"] {
        if let Some(rest) = text.strip_suffix(tail) {
            text = rest.trim_end().to_string();
        }
    }
    if text.split_whitespace().any(|w| w == "override") {
        text
    } else {
        format!("{text} override")
    }
}

/// A C# member as a stub in a type that extends or implements it: an
/// interface member has no modifier and becomes public, an abstract or
/// virtual one is overridden.
fn csharp_override(signature: &str) -> String {
    let words: Vec<&str> = signature.split_whitespace().collect();
    let has = |w: &str| words.contains(&w);
    if has("abstract") || has("virtual") {
        return words
            .iter()
            .map(|w| {
                if matches!(*w, "abstract" | "virtual") {
                    "override"
                } else {
                    w
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
    }
    if has("public") || has("protected") || has("internal") {
        signature.to_string()
    } else {
        format!("public {signature}")
    }
}

/// The names of the type parameters a Kotlin declaration lists after its
/// name: `T` and `R` for `interface Mapper<in T, out R : Any> : Base<T>`.
fn kotlin_type_parameters(signature: &str, name: &str) -> Vec<String> {
    let Some(at) = signature.find(&format!(" {name}<")) else {
        return Vec::new();
    };
    let rest = &signature[at + name.len() + 2..];
    let mut depth = 1usize;
    let mut parts: Vec<String> = vec![String::new()];
    for c in rest.chars() {
        match c {
            '<' | '(' => depth += 1,
            '>' | ')' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            ',' if depth == 1 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    parts
        .iter()
        .filter_map(|part| {
            part.split_whitespace()
                .find(|w| !matches!(*w, "in" | "out" | "reified"))
                .map(str::to_string)
        })
        .collect()
}

/// A Kotlin member as a stub in a type that extends or implements it: what
/// let it be overridden is replaced by `override`.
fn kotlin_override(signature: &str) -> String {
    let words: Vec<&str> = signature
        .split_whitespace()
        .filter(|w| {
            !matches!(
                *w,
                "abstract" | "open" | "override" | "final" | "public" | "protected"
            )
        })
        .collect();
    format!("override {}", words.join(" "))
}

/// What a build file outside Cargo is for.
fn build_role(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name {
        "pyproject.toml" => "Python project manifest",
        "setup.py" | "setup.cfg" => "Python packaging configuration",
        "Pipfile" => "Python dependencies",
        "package.json" => "package manifest",
        "pom.xml" => "Maven build",
        "build.gradle" | "build.gradle.kts" => "Gradle build",
        "CMakeLists.txt" => "CMake build",
        "CMakePresets.json" => "CMake presets",
        "vcpkg.json" => "vcpkg dependencies",
        "conanfile.txt" | "conanfile.py" => "Conan dependencies",
        "conan.lock" => "Conan lock file",
        "go.mod" => "Go module",
        "go.work" => "Go workspace",
        "go.sum" => "Go module checksums",
        "Directory.Packages.props" => "central NuGet package versions",
        "Directory.Build.props" | "Directory.Build.targets" => "shared MSBuild properties",
        "global.json" => ".NET SDK version",
        "nuget.config" | "NuGet.Config" => "NuGet sources",
        _ if name.ends_with(".csproj") => "C# project",
        _ if name.ends_with(".sln") || name.ends_with(".slnx") => "solution",
        _ if name.starts_with("requirements") => "Python dependencies",
        _ => "build file",
    }
}

/// Lowercase the first letter unless the text starts with code or an acronym.
pub(crate) fn lower_first(text: &str) -> String {
    let word = text.split([' ', ',', ':', '.']).next().unwrap_or("");
    let mut chars = word.chars();
    // Only a plain capitalized word is lowered: code, acronyms, CamelCase
    // identifiers, one-letter words and proper nouns keep their capital.
    let plain = chars.next().is_some_and(char::is_uppercase)
        && chars.clone().next().is_some()
        && chars.all(char::is_lowercase)
        && !PROPER_NOUNS.contains(&word)
        && !starts_with_language_unit(text);
    if plain {
        let first = text.chars().next().unwrap_or_default();
        first.to_lowercase().collect::<String>() + &text[first.len_utf8()..]
    } else {
        text.to_string()
    }
}

/// True for the sentence of a unit that starts with the name of its
/// language and that name is an ordinary word: `Go module `app` with 3
/// packages.` keeps its capital, a sentence that starts with "Go to" does
/// not. (`C`, `C++` and `C#` are never lowered, whatever follows.)
fn starts_with_language_unit(text: &str) -> bool {
    text.strip_prefix("Go ").is_some_and(|rest| {
        let rest = rest.strip_prefix("test ").unwrap_or(rest);
        rest.starts_with("module `")
    })
}

/// Product and technology names that keep their capital at the start of a
/// list item.
const PROPER_NOUNS: [&str; 18] = [
    "Obsidian", "Rust", "Markdown", "Mermaid", "Windows", "Docker", "Git", "Cargo", "Claude",
    "Codex", "Unicode", "Louvain", "Tarjan", "Brandes", "Python", "Linux", "Java", "Kotlin",
];

#[cfg(test)]
mod tests;
