//! The one-sentence summary each kind of note opens with.

use super::*;

impl RenderCtx<'_> {
    pub(super) fn summary(&self, note: &Planned) -> String {
        let repo = self.repo;
        match &note.subject {
            Subject::Crate(name) => self.summary_crate(note, name),
            Subject::Module(q) | Subject::Type(q) => self.summary_symbol(q),
            Subject::CrateFlow if repo.units.all_rust() => format!(
                "How the {} workspace crates depend on each other, from entry points down to shared foundations.",
                repo.units.list.len()
            ),
            Subject::CrateFlow => format!(
                "How the {} packages of the repository depend on each other, from entry points down to shared foundations.",
                repo.units.list.len()
            ),
            Subject::StartupFlow {
                krate,
                entry,
                messages,
            } => {
                let package = repo
                    .units
                    .by_name(krate)
                    .map(|c| c.package.as_str())
                    .unwrap_or(krate);
                let parts: BTreeSet<&str> = messages
                    .iter()
                    .flat_map(|m| [m.from.as_str(), m.to.as_str()])
                    .collect();
                let program = match self.entry_label(entry) {
                    // The one a program of its package's name starts at.
                    main if main == "main" => path_span(package),
                    entry => format!("`{entry}` of {}", path_span(package)),
                };
                format!(
                    "What happens when {program} starts, step by step, through {} parts of the code.",
                    parts.len()
                )
            }
            Subject::Integration(krate) => {
                let files: BTreeSet<&str> = repo
                    .facts
                    .external_uses
                    .iter()
                    .filter(|u| &u.krate == krate)
                    .map(|u| u.file.as_str())
                    .collect();
                format!(
                    "External {} `{krate}`, imported by {} source files.",
                    external_noun(&files),
                    files.len()
                )
            }
            Subject::TraitPattern(q) => {
                let symbol = repo.symbols[q.as_str()];
                let count = repo.implementors.get(q.as_str()).map(Vec::len).unwrap_or(0);
                let how = match symbol.kind {
                    SymbolKind::Class => "extending the class",
                    SymbolKind::Interface => "implementing the interface",
                    SymbolKind::Struct if Language::from_path(&symbol.file) == Language::Go => {
                        "embedding the struct"
                    }
                    _ => "implementing the trait",
                };
                format!(
                    "Add a new `{}` by {how}; {count} types already follow this shape.",
                    symbol.name
                )
            }
            Subject::Operations => {
                "Commands and automation that build, check and test the repository.".into()
            }
            Subject::FileUnit(name) => self
                .plan
                .files
                .unit(name)
                .map(filemap::unit_summary)
                .unwrap_or_default(),
            Subject::Folder(dir) => self
                .plan
                .files
                .folder(dir)
                .map(|f| filemap::folder_summary(&self.plan.files, f))
                .unwrap_or_default(),
            Subject::Suite(id) => self.suite_summary(id),
            Subject::Testing => {
                "How the tests of the repository run, and the code they leave out.".into()
            }
            Subject::Workflow(path) => self.workflow_summary(path),
            Subject::PushToRelease => {
                "How a push becomes a checked, built and released version: the workflows and what starts each."
                    .into()
            }
            Subject::Index(dir) => self.summary_index(dir),
            Subject::Home => self.summary_home(),
            Subject::Feature(feature) => crate::features::clean(&feature.says),
        }
    }

    fn summary_crate(&self, note: &Planned, name: &str) -> String {
        let repo = self.repo;
        let unit = repo.units.by_name(name);
        let doc = unit
            .and_then(|u| u.root.as_deref())
            .and_then(|r| repo.symbols.get(r))
            .map(|s| first_sentence(&s.doc));
        unit.map(|u| u.description.trim().to_string())
            .filter(|d| !d.is_empty())
            .map(|d| ensure_period(&clean_inline(&d)))
            .or(doc.filter(|d| !d.is_empty()))
            .unwrap_or_else(|| match unit.filter(|u| !u.is_rust()) {
                Some(unit) => format!(
                    "{} {}{} {} with {}.",
                    self.unit_language(unit),
                    if unit.tests { "test " } else { "" },
                    unit_noun(unit.language),
                    path_span(&note.title),
                    count(
                        repo.module_count(unit),
                        // A Go package is a folder, not a file's module.
                        if unit.language == Language::Go {
                            "package"
                        } else {
                            "module"
                        }
                    )
                ),
                None => {
                    let modules = repo
                        .children_of(name)
                        .iter()
                        .filter(|s| s.kind == SymbolKind::Module)
                        .count();
                    format!(
                        "Rust crate {} with {modules} top-level modules.",
                        path_span(&note.title)
                    )
                }
            })
    }

    fn summary_symbol(&self, q: &str) -> String {
        let repo = self.repo;
        let symbol = repo.symbols[q];
        let doc = first_sentence(&symbol.doc);
        if !doc.is_empty() {
            return doc;
        }
        let children = repo.children_of(q);
        match symbol.kind {
            SymbolKind::Module => {
                let names: Vec<String> = top_children(repo, q, 3)
                    .iter()
                    .map(|s| format!("`{}`", s.name))
                    .collect();
                format!(
                    "Module `{q}` defining {} items, including {}.",
                    children.len(),
                    join_and(&names)
                )
            }
            kind => {
                let module = symbol.parent.as_deref().unwrap_or("");
                if children.is_empty() {
                    format!("`{}` {} defined in `{module}`.", symbol.name, kind.as_str())
                } else {
                    format!(
                        "`{}` {} defined in `{module}` with {} methods.",
                        symbol.name,
                        kind.as_str(),
                        children.len()
                    )
                }
            }
        }
    }

    fn summary_index(&self, dir: &str) -> String {
        let repo = self.repo;
        let count = self
            .dirs
            .in_dir(dir)
            .iter()
            .filter(|n| n.kind != NoteKind::Index)
            .count();
        match dir {
            ZONE_ARCHITECTURE => {
                "End-to-end flows that show how the parts of the system work together."
                    .into()
            }
            ZONE_CORE if repo.units.all_rust() => {
                "Crates, modules and key types that make up the codebase.".into()
            }
            ZONE_CORE if repo.units.list.is_empty() && !self.plan.files.is_empty() => {
                "Projects and folders of source files that make up the codebase, mapped at file level."
                    .into()
            }
            ZONE_CORE => {
                "Packages, modules and key types that make up the codebase.".into()
            }
            ZONE_INTEGRATIONS if repo.units.all_rust() => {
                "External crates and services the codebase depends on.".into()
            }
            ZONE_INTEGRATIONS => {
                "External packages and services the codebase depends on.".into()
            }
            ZONE_PATTERNS => "Conventions to follow when adding code.".into(),
            ZONE_OPERATIONS => "How to build, test and run the project.".into(),
            _ => format!(
                "Notes for `{}`: {count} concepts.",
                dir.rsplit('/').next().unwrap_or(dir)
            ),
        }
    }

    fn summary_home(&self) -> String {
        let repo = self.repo;
        let listed = repo.facts.files.len();
        let tail = "The notes say what each part is for and how the parts fit together.";
        if repo.units.list.is_empty() {
            if !self.plan.files.is_empty() {
                return self.plan.files.home_summary(self.repo_name, tail);
            }
            return format!(
                "**{}** is a repository of {listed} files with no code in a language CodeLore maps. {tail}",
                self.repo_name
            );
        }
        let (languages, parts) = self.composition();
        // Manifests, workflows and the like are listed too, and are no source.
        let source = repo
            .facts
            .files
            .iter()
            .filter(|f| f.language.has_symbol_support())
            .count();
        // Source no parser maps is told apart from the rest.
        let unmapped = if self.plan.files.is_empty() {
            String::new()
        } else {
            format!(" {}", self.plan.files.mixed_sentence())
        };
        format!(
            "**{}** is a {} codebase of {} and {source} source {}.{unmapped} {tail}",
            self.repo_name,
            join_and(&languages),
            parts.join(", "),
            if source == 1 { "file" } else { "files" }
        )
    }
}
