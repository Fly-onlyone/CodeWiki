//! The stages of [`super::plan`]: each decides one kind of note and adds it to
//! the list, in the order the notes were first made, so that no name a note
//! reserved earlier can change.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use cw_core::{Language, Symbol, SymbolKind, Visibility};
use cw_vault::NoteKind;

use super::{
    MAX_FLOWS_PER_UNIT, MAX_INTEGRATIONS, MAX_MODULE_NOTES, MAX_PATTERNS, MAX_SUITE_SOURCES,
    MAX_TYPES_PER_CRATE, MIN_MODULE_ITEMS, MIN_MODULE_SYMBOLS, Planned, Repo, Subject,
    enclosing_module, files_of, is_dotnet_build_file, module_dir, module_title, startup_messages,
};
use crate::filemap::{self, FileMap};
use crate::suites::{self, Suite};
use crate::units::Unit;
use crate::words::{title_case, title_safe};
use crate::zones::{
    ZONE_ARCHITECTURE, ZONE_CORE, ZONE_INTEGRATIONS, ZONE_OPERATIONS, ZONE_PATTERNS, cut,
};

/// The ids of the notes an agent explained, by the kind of note.
pub(super) struct Pins<'a> {
    pub(super) modules: HashSet<&'a str>,
    pub(super) types: HashSet<&'a str>,
    pub(super) integrations: HashSet<&'a str>,
    pub(super) patterns: HashSet<&'a str>,
}

impl<'a> Pins<'a> {
    pub(super) fn of(pinned: &'a HashSet<String>) -> Self {
        let pinned_as = |prefix: &str| -> HashSet<&'a str> {
            pinned
                .iter()
                .filter_map(|id| id.strip_prefix(prefix))
                .collect()
        };
        Self {
            modules: pinned_as("mod:"),
            types: pinned_as("type:"),
            integrations: pinned_as("integration:"),
            patterns: pinned_as("pattern:"),
        }
    }
}

/// A note for each unit.
pub(super) fn unit_notes(repo: &Repo, notes: &mut Vec<Planned>) {
    for unit in &repo.units.list {
        let mut sources: Vec<String> = unit.manifests.iter().map(|m| m.path.clone()).collect();
        match unit.root.as_deref().and_then(|r| repo.symbols.get(r)) {
            Some(root) => sources.push(root.file.clone()),
            // Without a root module the largest modules stand for the unit.
            None => {
                let mut top = repo.top_modules(unit);
                top.sort_by(|a, b| {
                    repo.subtree_rank(&b.qualified)
                        .total_cmp(&repo.subtree_rank(&a.qualified))
                        .then_with(|| a.qualified.cmp(&b.qualified))
                });
                sources.extend(top.iter().take(5).map(|m| m.file.clone()));
            }
        }
        notes.push(Planned {
            id: format!("crate:{}", unit.name),
            dir: format!("{ZONE_CORE}/{}", unit.slug),
            title: title_safe(&unit.package),
            kind: NoteKind::Concept,
            tags: vec!["core".into(), unit.slug.clone()],
            subject: Subject::Crate(unit.name.clone()),
            sources,
        });
    }
}

/// Modules: everything below a crate root that defines something.
pub(super) fn module_notes(
    repo: &Repo,
    covered: &HashMap<String, String>,
    pins: &Pins,
    notes: &mut Vec<Planned>,
) {
    let facts = repo.facts;
    let mut modules: Vec<&Symbol> = facts
        .symbols
        .iter()
        .filter(|s| {
            let items = repo.children_of(&s.qualified).len();
            s.kind == SymbolKind::Module
                && !repo.is_test(s)
                && !covered.contains_key(&s.file)
                && repo.unit_of(&s.qualified).is_some_and(|unit| {
                    if unit.root.as_deref() == Some(s.qualified.as_str()) {
                        false
                    } else if pins.modules.contains(s.qualified.as_str()) {
                        true
                    } else if items == 0 {
                        false
                    } else if unit.is_rust() {
                        s.qualified.contains("::")
                            // Small private inline modules are implementation detail.
                            && (s.visibility != Visibility::Private || items >= 3)
                    } else {
                        items >= MIN_MODULE_ITEMS
                            || repo.descendants(&s.qualified) >= MIN_MODULE_SYMBOLS
                    }
                })
        })
        .collect();
    modules.sort_by(|a, b| {
        repo.subtree_rank(&b.qualified)
            .total_cmp(&repo.subtree_rank(&a.qualified))
            .then_with(|| a.qualified.cmp(&b.qualified))
    });
    cut(&mut modules, MAX_MODULE_NOTES, |m| {
        pins.modules.contains(m.qualified.as_str())
    });
    modules.sort_by(|a, b| a.qualified.cmp(&b.qualified));
    for m in &modules {
        let unit = repo.unit_of(&m.qualified).expect("filtered above");
        notes.push(Planned {
            id: format!("mod:{}", m.qualified),
            dir: module_dir(unit, &m.qualified),
            title: module_title(m),
            kind: NoteKind::Concept,
            tags: vec!["core".into(), unit.slug.clone(), "module".into()],
            subject: Subject::Module(m.qualified.clone()),
            sources: files_of(m),
        });
    }
}

/// Key types per crate.
pub(super) fn type_notes(
    repo: &Repo,
    covered: &HashMap<String, String>,
    pins: &Pins,
    notes: &mut Vec<Planned>,
) {
    let facts = repo.facts;
    for (index, unit) in repo.units.list.iter().enumerate() {
        let mut types: Vec<&Symbol> = facts
            .symbols
            .iter()
            .filter(|s| {
                s.kind.is_type()
                    && (s.visibility != Visibility::Private
                        || pins.types.contains(s.qualified.as_str()))
                    && repo.units.index_of(s) == Some(index)
                    && !repo.is_test(s)
                    && !covered.contains_key(&s.file)
            })
            .collect();
        types.sort_by(|a, b| {
            repo.subtree_rank(&b.qualified)
                .total_cmp(&repo.subtree_rank(&a.qualified))
                .then_with(|| a.qualified.cmp(&b.qualified))
        });
        let top = types.len().div_ceil(4);
        let mut chosen: Vec<&Symbol> = types
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                *i < top
                    || repo.children_of(&s.qualified).len() >= 3
                    || repo
                        .implementors
                        .get(s.qualified.as_str())
                        .is_some_and(|v| v.len() >= 2)
                    || pins.types.contains(s.qualified.as_str())
            })
            .map(|(_, s)| *s)
            .collect();
        cut(&mut chosen, MAX_TYPES_PER_CRATE, |t| {
            pins.types.contains(t.qualified.as_str())
        });
        chosen.sort_by(|a, b| a.qualified.cmp(&b.qualified));
        for t in chosen {
            let module = enclosing_module(repo, t);
            notes.push(Planned {
                id: format!("type:{}", t.qualified),
                // Types sit beside the note of the module that defines them.
                dir: module_dir(unit, module),
                title: t.name.clone(),
                kind: NoteKind::Concept,
                tags: vec!["core".into(), unit.slug.clone()],
                subject: Subject::Type(t.qualified.clone()),
                sources: files_of(t),
            });
        }
    }
}

/// Ownership: which note documents each symbol.
pub(super) fn owners(
    repo: &Repo,
    covered: &HashMap<String, String>,
    notes: &[Planned],
) -> HashMap<String, String> {
    let facts = repo.facts;
    let planned_ids: HashSet<String> = notes.iter().map(|n| n.id.clone()).collect();
    let roots: HashMap<&str, &Unit> = repo
        .units
        .list
        .iter()
        .filter_map(|u| Some((u.root.as_deref()?, u)))
        .collect();
    let mut owner: HashMap<String, String> = HashMap::new();
    for s in &facts.symbols {
        // Code in a file an adopted note describes belongs to that note.
        if let Some(adopted) = covered.get(&s.file) {
            owner.insert(s.qualified.clone(), adopted.clone());
            continue;
        }
        let mut current = Some(s);
        let mut found = None;
        while let Some(sym) = current {
            let candidate = match (sym.kind, roots.get(sym.qualified.as_str())) {
                (SymbolKind::Module, Some(unit)) => format!("crate:{}", unit.name),
                (SymbolKind::Module, None) => format!("mod:{}", sym.qualified),
                _ => format!("type:{}", sym.qualified),
            };
            if planned_ids.contains(&candidate) {
                found = Some(candidate);
                break;
            }
            current = sym
                .parent
                .as_deref()
                .and_then(|p| repo.symbols.get(p))
                .copied();
        }
        let id = found.or_else(|| {
            let index = repo.units.index_of(s)?;
            Some(format!("crate:{}", repo.units.list[index].name))
        });
        if let Some(id) = id {
            owner.insert(s.qualified.clone(), id);
        }
    }
    owner
}

/// The flow of dependencies between the units.
pub(super) fn crate_flow_note(repo: &Repo, notes: &mut Vec<Planned>) {
    if repo.units.list.len() >= 2 {
        notes.push(Planned {
            id: "flow:crates".into(),
            dir: ZONE_ARCHITECTURE.into(),
            title: if repo.units.all_rust() {
                "Crate Dependency Flow".into()
            } else {
                "Package Dependency Flow".into()
            },
            kind: NoteKind::Flow,
            tags: vec!["architecture".into(), "flow".into()],
            subject: Subject::CrateFlow,
            // Several units can share one manifest; it is cited once.
            sources: repo
                .units
                .list
                .iter()
                .filter_map(|u| Some(u.manifests.first()?.path.clone()))
                .collect::<BTreeSet<String>>()
                .into_iter()
                .collect(),
        });
    }
}

/// The startup flow of each entry point of each unit.
pub(super) fn startup_flow_notes(
    repo: &Repo,
    owner: &HashMap<String, String>,
    pinned: &HashSet<String>,
    notes: &mut Vec<Planned>,
) {
    for unit in &repo.units.list {
        let mut flows = 0;
        for entry in &unit.entries {
            let Some(symbol) = repo.symbols.get(entry.symbol.as_str()) else {
                continue;
            };
            let messages = startup_messages(repo, owner, &entry.symbol);
            if messages.len() < 2 {
                continue;
            }
            // The unit's one obvious entry carries the unit's name; a further
            // script is named after itself.
            let by_unit = format!("flow:startup:{}", unit.name);
            let own = entry.declared && !notes.iter().any(|n| n.id == by_unit);
            let id = if own {
                by_unit
            } else {
                format!("flow:startup:{}", entry.symbol)
            };
            // Past the limit only a flow an agent explained is still drawn.
            if flows >= MAX_FLOWS_PER_UNIT && !pinned.contains(&id) {
                continue;
            }
            let label = match symbol.kind {
                SymbolKind::Module => symbol.name.as_str(),
                _ => {
                    let parent = symbol.parent.as_deref().unwrap_or(&symbol.name);
                    parent.rsplit("::").next().unwrap_or(parent)
                }
            };
            notes.push(Planned {
                id,
                dir: ZONE_ARCHITECTURE.into(),
                title: if own {
                    format!("{} Startup Flow", title_safe(&unit.package))
                } else {
                    format!("{} Startup Flow", title_case(&title_safe(label)))
                },
                kind: NoteKind::Flow,
                tags: vec!["architecture".into(), "flow".into()],
                subject: Subject::StartupFlow {
                    krate: unit.name.clone(),
                    entry: entry.symbol.clone(),
                    messages,
                },
                sources: vec![symbol.file.clone()],
            });
            flows += 1;
        }
    }
}

/// Integrations: external crates used widely enough to matter.
pub(super) fn integration_notes(repo: &Repo, pins: &Pins, notes: &mut Vec<Planned>) {
    let facts = repo.facts;
    let mut usage: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for u in &facts.external_uses {
        usage
            .entry(u.krate.as_str())
            .or_default()
            .insert(u.file.as_str());
    }
    let code_files = facts
        .files
        .iter()
        .filter(|f| f.language.has_symbol_support())
        .count();
    let threshold = if code_files < 30 { 2 } else { 3 };
    let mut integrations: Vec<(&str, &BTreeSet<&str>)> = usage
        .iter()
        .filter(|(krate, files)| files.len() >= threshold || pins.integrations.contains(*krate))
        .map(|(k, f)| (*k, f))
        .collect();
    integrations.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
    cut(&mut integrations, MAX_INTEGRATIONS, |(krate, _)| {
        pins.integrations.contains(krate)
    });
    integrations.sort_by(|a, b| a.0.cmp(b.0));
    for (krate, files) in integrations {
        notes.push(Planned {
            id: format!("integration:{krate}"),
            dir: ZONE_INTEGRATIONS.into(),
            title: krate.to_string(),
            kind: NoteKind::Integration,
            tags: vec!["integration".into()],
            subject: Subject::Integration(krate.to_string()),
            sources: files.iter().take(10).map(|f| f.to_string()).collect(),
        });
    }
}

/// Patterns: traits implemented by several types.
pub(super) fn pattern_notes(repo: &Repo, pins: &Pins, notes: &mut Vec<Planned>) {
    let mut patterns: Vec<(&str, &Vec<&str>)> = repo
        .implementors
        .iter()
        .filter(|(t, impls)| {
            (impls.len() >= 2 || pins.patterns.contains(*t))
                && repo.symbols.get(*t).is_some_and(|s| !repo.is_test(s))
        })
        .map(|(t, i)| (*t, i))
        .collect();
    patterns.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
    cut(&mut patterns, MAX_PATTERNS, |(t, _)| {
        pins.patterns.contains(t)
    });
    patterns.sort_by(|a, b| a.0.cmp(b.0));
    for (tr, _) in patterns {
        let symbol = repo.symbols[tr];
        notes.push(Planned {
            id: format!("pattern:{tr}"),
            dir: ZONE_PATTERNS.into(),
            title: if symbol.kind == SymbolKind::Class {
                format!("Extending {} Pattern", symbol.name)
            } else if symbol.kind == SymbolKind::Struct
                && Language::from_path(&symbol.file) == Language::Go
            {
                format!("Embedding {} Pattern", symbol.name)
            } else {
                format!("Implementing {} Pattern", symbol.name)
            },
            kind: NoteKind::Pattern,
            tags: vec!["pattern".into()],
            subject: Subject::TraitPattern(tr.to_string()),
            sources: vec![symbol.file.clone()],
        });
    }
}

/// How to build and test the repository.
pub(super) fn build_note(repo: &Repo, notes: &mut Vec<Planned>) {
    let facts = repo.facts;
    if !repo.units.list.is_empty() {
        let manifests: HashSet<&str> = repo
            .units
            .list
            .iter()
            .filter(|u| !u.is_rust())
            .flat_map(|u| u.manifests.iter().map(|m| m.path.as_str()))
            .collect();
        let has_c = repo.units.list.iter().any(|u| u.language.is_c_family());
        let mut sources: Vec<String> = facts
            .files
            .iter()
            .map(|f| f.path.as_str())
            .filter(|p| {
                // The files at the top that every C or C++ build starts from.
                (has_c
                    && matches!(
                        *p,
                        "CMakeLists.txt"
                            | "CMakePresets.json"
                            | "vcpkg.json"
                            | "conanfile.txt"
                            | "conanfile.py"
                    ))
                    || *p == "Cargo.toml"
                    || p.starts_with(".github/workflows/")
                    || p.rsplit('/')
                        .next()
                        .is_some_and(|n| n.starts_with("Dockerfile"))
                    || *p == "rust-toolchain.toml"
                    || *p == "deny.toml"
                    || is_dotnet_build_file(p)
                    || manifests.contains(p)
            })
            .map(str::to_string)
            .collect();
        sources.sort();
        notes.push(Planned {
            id: "ops:build".into(),
            dir: ZONE_OPERATIONS.into(),
            title: "Build and Test".into(),
            kind: NoteKind::Operations,
            tags: vec!["operations".into()],
            subject: Subject::Operations,
            sources,
        });
    }
}

/// Source no parser maps: a note for each unit and each folder that holds
/// enough of it. They come last among the content notes, so that no name
/// a note above has reserved can change.
pub(super) fn file_notes(
    repo: &Repo,
    pinned: &HashSet<String>,
    notes: &mut Vec<Planned>,
) -> FileMap {
    let facts = repo.facts;
    let taken: HashSet<String> = repo
        .units
        .list
        .iter()
        .map(|u| u.slug.to_lowercase())
        .collect();
    let files = filemap::build(
        facts,
        &repo.name,
        &taken,
        !repo.units.list.is_empty(),
        pinned,
    );
    for unit in &files.units {
        notes.push(Planned {
            id: format!("unit:{}", unit.name),
            dir: format!("{ZONE_CORE}/{}", unit.slug),
            title: title_safe(&unit.package),
            kind: NoteKind::Concept,
            tags: vec!["core".into(), unit.slug.clone()],
            subject: Subject::FileUnit(unit.name.clone()),
            sources: unit.sources.iter().map(|f| f.path.clone()).collect(),
        });
    }
    for folder in &files.folders {
        notes.push(Planned {
            id: format!("dir:{}", folder.dir),
            dir: folder.vault_dir.clone(),
            title: folder.title.clone(),
            kind: NoteKind::Concept,
            tags: vec![
                "core".into(),
                files.units[folder.unit].slug.clone(),
                "folder".into(),
            ],
            subject: Subject::Folder(folder.dir.clone()),
            sources: folder.sources.iter().map(|f| f.path.clone()).collect(),
        });
    }
    files
}

/// Test suites: a note for each group of test files, beside the notes of
/// its unit. They come after the notes above, so that a repository with
/// tests keeps every name it had before they got notes.
pub(super) fn suite_notes(repo: &Repo, notes: &mut Vec<Planned>) -> Vec<Suite> {
    let paths = repo.facts.files.iter().map(|f| f.path.as_str());
    let suites = suites::suites(&repo.tests, &repo.units, paths);
    for suite in &suites {
        let unit = &repo.units.list[suite.unit];
        notes.push(Planned {
            id: suite.id.clone(),
            dir: format!("{ZONE_CORE}/{}", unit.slug),
            title: suite.title.clone(),
            kind: NoteKind::Suite,
            tags: vec!["core".into(), unit.slug.clone(), "test-suite".into()],
            subject: Subject::Suite(suite.id.clone()),
            sources: suite
                .files
                .iter()
                .take(MAX_SUITE_SOURCES)
                .cloned()
                .collect(),
        });
    }
    suites
}

/// The guide to the tests, for a repository that has some: detected by
/// the test map, or scripts and notes of tests beside them.
pub(super) fn testing_note(repo: &Repo, notes: &mut Vec<Planned>) {
    let facts = repo.facts;
    let paths = || facts.files.iter().map(|f| f.path.as_str());
    let scripted = suites::scripted_tests(paths(), &repo.tests);
    if repo.tests.tests_total > 0 || !scripted.is_empty() {
        let mut sources = scripted;
        sources.extend(suites::runner_configs(paths()));
        notes.push(Planned {
            id: "ops:testing".into(),
            dir: ZONE_OPERATIONS.into(),
            title: "Testing".into(),
            kind: NoteKind::Operations,
            tags: vec!["operations".into()],
            subject: Subject::Testing,
            sources,
        });
    }
}

/// The workflows of continuous integration: a note for each file and a
/// guide from push to release. They come after the notes above, so that a
/// repository without workflow files keeps every note it had.
pub(super) fn workflow_notes(repo: &Repo, notes: &mut Vec<Planned>) {
    let workflows = &repo.workflows;
    for item in &workflows.workflows {
        let mut sources = vec![item.path.to_string()];
        sources.extend(item.actions.iter().cloned());
        notes.push(Planned {
            id: item.id.clone(),
            dir: ZONE_OPERATIONS.into(),
            title: item.title.clone(),
            kind: NoteKind::Workflow,
            tags: vec!["operations".into(), "ci-workflow".into()],
            subject: Subject::Workflow(item.path.to_string()),
            sources,
        });
    }
    if !workflows.is_empty() {
        notes.push(Planned {
            id: "ops:push-to-release".into(),
            dir: ZONE_OPERATIONS.into(),
            title: "From Push to Release".into(),
            kind: NoteKind::Operations,
            tags: vec!["operations".into()],
            subject: Subject::PushToRelease,
            sources: workflows.guide_sources(),
        });
    }
}

/// Map notes: one per folder that holds notes, plus every ancestor folder.
pub(super) fn index_notes(notes: &mut Vec<Planned>) {
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for n in notes.iter() {
        let mut dir = n.dir.as_str();
        loop {
            dirs.insert(dir.to_string());
            match dir.rsplit_once('/') {
                Some((parent, _)) => dir = parent,
                None => break,
            }
        }
    }
    for dir in dirs {
        let zone_tag = match dir.split('/').next().unwrap_or("") {
            ZONE_ARCHITECTURE => "architecture",
            ZONE_CORE => "core",
            ZONE_INTEGRATIONS => "integration",
            ZONE_PATTERNS => "pattern",
            ZONE_OPERATIONS => "operations",
            _ => "notes",
        };
        let mut tags = vec!["moc".to_string(), zone_tag.to_string()];
        if let Some(last) = dir.rsplit('/').next().filter(|_| dir.contains('/')) {
            tags.push(last.to_string());
        }
        notes.push(Planned {
            id: format!("index:{dir}"),
            dir: dir.clone(),
            title: "_index".into(),
            kind: NoteKind::Index,
            tags,
            subject: Subject::Index(dir),
            sources: Vec::new(),
        });
    }
}

/// The home note.
pub(super) fn home_note(notes: &mut Vec<Planned>) {
    notes.push(Planned {
        id: "home".into(),
        dir: String::new(),
        title: "_HOME".into(),
        kind: NoteKind::Home,
        tags: vec!["moc".into(), "home".into()],
        subject: Subject::Home,
        sources: Vec::new(),
    });
}
