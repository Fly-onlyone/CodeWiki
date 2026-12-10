//! The notes of a crate, a module and a type.

use super::*;

impl RenderCtx<'_> {
    pub(super) fn render_crate(&self, doc: &mut Doc, note: &Planned, name: &str) {
        let repo = self.repo;
        let krate = repo.units.by_name(name);
        let rust = krate.is_none_or(Unit::is_rust);
        let root = krate
            .and_then(|k| k.root.as_deref())
            .and_then(|r| repo.symbols.get(r));
        let mut sources = Vec::new();
        for (i, path) in note.sources.iter().enumerate() {
            let role = if rust {
                if i == 0 {
                    "package manifest"
                } else {
                    "crate root"
                }
            } else if krate.is_some_and(|k| k.manifests.iter().any(|m| &m.path == path)) {
                build_role(path)
            } else if root.is_some_and(|r| &r.file == path) {
                "package root"
            } else {
                "source module"
            };
            sources.push(format!("- {} — {role}", path_span(path)));
        }
        if let Some(root) = root {
            // The summary is the manifest's description when there is one,
            // and the comment's first sentence otherwise.
            // A comment often opens with the description in other words;
            // the reader has just read that.
            let opening = first_sentence(&root.doc).to_lowercase();
            let summary = self.summaries[&note.id].to_lowercase();
            let repeated = summary.starts_with(opening.trim_end_matches('.'));
            let described = krate.is_some_and(|k| !k.description.trim().is_empty());
            let language = Language::from_path(&root.file);
            doc.section(
                "What it does",
                doc_body(&root.doc, language, !described || repeated),
            );
        }
        doc.section("Source", sources.join("\n"));

        let mut body = Vec::new();
        let mut modules: Vec<&Symbol> = krate.map(|k| repo.top_modules(k)).unwrap_or_default();
        match krate {
            Some(k) if rust => {
                let shape = match (k.has_lib, k.has_bin) {
                    (true, true) => "Builds a library and a binary.",
                    (false, true) => "Builds a binary.",
                    _ => "Builds a library.",
                };
                body.push(shape.to_string());
            }
            Some(k) => {
                let place = if k.dir.is_empty() {
                    "at the repository root".to_string()
                } else {
                    format!("under {}", path_span(&k.dir))
                };
                // A Go package is a folder of files, not a module of one.
                let noun = if k.language == Language::Go {
                    "package"
                } else {
                    "module"
                };
                let mut shape = format!("Holds {} {place}.", count(repo.module_count(k), noun));
                let entries: Vec<String> = k
                    .entries
                    .iter()
                    .take(MAX_NAMES)
                    .map(|e| format!("`{}`", self.entry_label(&e.symbol)))
                    .collect();
                if !entries.is_empty() {
                    shape.push_str(&format!(" Runs from {}.", join_and(&entries)));
                }
                body.push(shape);
                // A unit can hold hundreds of files: the weightiest lead.
                modules.sort_by(|a, b| {
                    repo.subtree_rank(&b.qualified)
                        .total_cmp(&repo.subtree_rank(&a.qualified))
                        .then_with(|| a.qualified.cmp(&b.qualified))
                });
            }
            None => {}
        }
        let modules: Vec<String> = modules
            .iter()
            .filter_map(|m| {
                let link = self.link(&format!("mod:{}", m.qualified))?;
                let summary = first_sentence(&m.doc);
                Some(if summary.is_empty() {
                    format!("- {link}")
                } else {
                    format!("- {link} — {}", lower_first(&summary))
                })
            })
            .take(if rust { usize::MAX } else { MAX_UNIT_MODULES })
            .collect();
        let place = if rust { "crate" } else { "package" };
        let walk = explain::walk(self, &note.id);
        let subject = root.map_or("", |r| r.qualified.as_str());
        let steps = walk.text(self, &note.id, subject, place);
        if !steps.is_empty() {
            body.push(steps);
        }
        doc.section("How it works", body.join("\n\n"));
        let mut listed = Vec::new();
        if !modules.is_empty() {
            listed.push(format!("Modules:\n\n{}", modules.join("\n")));
        }
        let items = root
            .map(|r| explain::items(self, &r.qualified, &walk))
            .unwrap_or_default();
        if !items.is_empty() {
            listed.push(format!("Defined at the {place} root:\n\n{items}"));
        }
        doc.section("Items", listed.join("\n\n"));
        doc.section(
            "Depends on",
            self.dep_bullets(&self.depends_on, &note.id, "uses"),
        );
        doc.section("Used by", self.dep_bullets(&self.used_by, &note.id, "from"));
        doc.section(TESTED_BY_SECTION, self.tested_by(&note.id));
        doc.section("See also", self.see_also(&[self.link("flow:crates")]));
    }

    pub(super) fn render_module(&self, doc: &mut Doc, note: &Planned, q: &str) {
        let symbol = self.repo.symbols[q];
        let language = Language::from_path(&symbol.file);
        // The summary is the comment's first sentence; the rest is here.
        doc.section("What it does", doc_body(&symbol.doc, language, true));
        let mut source = format!("- {} — module `{q}`", path_span(&symbol.file));
        for file in implementation_files(symbol) {
            source.push_str(&format!(
                "\n- {} — implementation of module `{q}`",
                path_span(file)
            ));
        }
        doc.section("Source", source);
        let walk = explain::walk(self, &note.id);
        doc.section("How it works", walk.text(self, &note.id, q, "module"));
        let mut body = Vec::new();
        let items = explain::items(self, q, &walk);
        if !items.is_empty() {
            body.push(items);
        }
        let submodules: Vec<String> = self
            .repo
            .children_of(q)
            .iter()
            .filter(|s| s.kind == SymbolKind::Module)
            .filter_map(|m| self.link(&format!("mod:{}", m.qualified)))
            .collect();
        if !submodules.is_empty() {
            body.push(format!("Submodules: {}.", submodules.join(", ")));
        }
        doc.section("Items", body.join("\n\n"));
        doc.section(
            "Depends on",
            self.dep_bullets(&self.depends_on, &note.id, "uses"),
        );
        doc.section("Used by", self.dep_bullets(&self.used_by, &note.id, "from"));
        doc.section(TESTED_BY_SECTION, self.tested_by(&note.id));
        let krate = self
            .repo
            .unit_of(q)
            .map_or(q.split("::").next().unwrap_or(""), |u| u.name.as_str());
        doc.section(
            "See also",
            self.see_also(&[self.link(&format!("crate:{krate}"))]),
        );
    }

    pub(super) fn render_type(&self, doc: &mut Doc, note: &Planned, q: &str) {
        let repo = self.repo;
        let symbol = repo.symbols[q];
        let language = Language::from_path(&symbol.file);
        doc.section("What it does", doc_body(&symbol.doc, language, true));
        let mut source = format!(
            "- {} — definition of `{}`",
            path_span(&symbol.file),
            symbol.name
        );
        for file in implementation_files(symbol) {
            source.push_str(&format!(
                "\n- {} — implementation of `{}`",
                path_span(file),
                symbol.name
            ));
        }
        doc.section("Source", source);
        let walk = explain::walk(self, &note.id);
        doc.section("How it works", walk.text(self, &note.id, q, "type"));
        let mut body = vec![format!("Declared as `{}`.", symbol.signature)];
        let members = explain::items(self, q, &walk);
        if !members.is_empty() {
            let label = if matches!(symbol.kind, SymbolKind::Trait | SymbolKind::Interface) {
                "Required and provided methods"
            } else {
                "Members"
            };
            body.push(format!("{label}:\n\n{members}"));
        }
        if let Some(impls) = repo.implementors.get(q) {
            let names: Vec<String> = impls
                .iter()
                .take(MAX_LISTED)
                .map(|t| {
                    self.link(&format!("type:{t}"))
                        .unwrap_or_else(|| format!("`{}`", t.rsplit("::").next().unwrap_or(t)))
                })
                .collect();
            let verb = if symbol.kind == SymbolKind::Class {
                "Extended"
            } else {
                "Implemented"
            };
            body.push(format!("{verb} by {}.", join_and(&names)));
        }
        doc.section("Items", body.join("\n\n"));
        doc.section(
            "Depends on",
            self.dep_bullets(&self.depends_on, &note.id, "uses"),
        );
        doc.section("Used by", self.dep_bullets(&self.used_by, &note.id, "from"));
        doc.section(TESTED_BY_SECTION, self.tested_by(&note.id));
        let unit = repo.unit_of(q);
        let module_note = symbol.parent.as_deref().map(|p| match unit {
            Some(u) if u.root.as_deref() == Some(p) => format!("crate:{}", u.name),
            Some(u) if !u.is_rust() => format!("mod:{p}"),
            _ if p.contains("::") => format!("mod:{p}"),
            _ => format!("crate:{p}"),
        });
        // A small module has no note of its own; its unit stands in.
        let fallback = unit
            .filter(|u| !u.is_rust())
            .and_then(|u| self.link(&format!("crate:{}", u.name)));
        doc.section(
            "See also",
            self.see_also(&[
                module_note.and_then(|id| self.link(&id)).or(fallback),
                self.link(&format!("pattern:{q}")),
            ]),
        );
    }
}
