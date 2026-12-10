//! The notes of the external packages the code uses and of the traits it follows as patterns.

use super::*;

impl RenderCtx<'_> {
    pub(super) fn render_integration(&self, doc: &mut Doc, _note: &Planned, krate: &str) {
        let repo = self.repo;
        if let Some(what) = repo.packages.descriptions.get(krate) {
            doc.section("What it does", ensure_period(&clean_inline(what)));
        }
        let uses: Vec<&cw_parse::ExternalUse> = repo
            .facts
            .external_uses
            .iter()
            .filter(|u| u.krate == krate)
            .collect();
        let files: BTreeSet<&str> = uses.iter().map(|u| u.file.as_str()).collect();
        // Each note whose code imports the package: in how many files, and
        // which names.
        let mut users: BTreeMap<String, (usize, BTreeSet<&str>)> = BTreeMap::new();
        for used in &uses {
            let owner = repo
                .facts
                .symbols
                .iter()
                .find(|s| s.kind == SymbolKind::Module && s.file == used.file)
                .and_then(|s| self.plan.owner.get(&s.qualified));
            if let Some(link) = owner.and_then(|id| self.link(id)) {
                let user = users.entry(link).or_default();
                user.0 += 1;
                user.1.extend(used.names.iter().map(String::as_str));
            }
        }
        let mut rows: Vec<(&String, &(usize, BTreeSet<&str>))> = users.iter().collect();
        rows.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
        let used_for = rows
            .iter()
            .take(MAX_LISTED)
            .map(|(link, (_, names))| {
                // A name in backticks must not read as a link or a line.
                let fit: Vec<&&str> = names.iter().filter(|n| !n.contains('`')).collect();
                if fit.is_empty() {
                    return format!("- {link}");
                }
                let listed: Vec<String> = fit
                    .iter()
                    .take(MAX_NAMES)
                    .map(|n| format!("`{n}`"))
                    .collect();
                let more = fit.len().saturating_sub(MAX_NAMES);
                if more > 0 {
                    format!("- {link} — imports {} and {more} more", listed.join(", "))
                } else {
                    format!("- {link} — imports {}", listed.join(", "))
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        doc.section(
            "Used for",
            if used_for.is_empty() {
                format!("Imported by {} source files.", files.len())
            } else {
                format!(
                    "Imported by {} source files. Main users:\n\n{used_for}",
                    files.len()
                )
            },
        );
        // What each build file asks for, as far as it was read. A workspace
        // names one dependency in many manifests, mostly in the same words:
        // those share a line.
        let mut asking: Vec<(String, Vec<String>)> = Vec::new();
        for d in manifests::declared(&repo.units, &repo.packages, krate) {
            let code =
                |text: &str| (!text.is_empty() && !text.contains('`')).then(|| format!("`{text}`"));
            let mut asked: Vec<String> = Vec::new();
            if let Some(version) = code(&d.requirement) {
                asked.push(format!("version {version}"));
            }
            if let Some(locked) = code(&d.locked) {
                asked.push(format!("locked {locked}"));
            }
            let features: Vec<String> = d.features.iter().filter_map(|f| code(f)).collect();
            if !features.is_empty() {
                asked.push(format!("features {}", features.join(", ")));
            }
            if !d.default_features {
                asked.push("without its default features".to_string());
            }
            let asked = asked.join(", ");
            match asking.iter_mut().find(|(known, _)| *known == asked) {
                Some((_, manifests)) => manifests.push(d.manifest),
                None => asking.push((asked, vec![d.manifest])),
            }
        }
        let declaring: Vec<String> = asking
            .iter()
            .map(|(asked, manifests)| {
                let mut files: Vec<String> = manifests
                    .iter()
                    .take(MAX_MANIFESTS)
                    .map(|m| format!("`{m}`"))
                    .collect();
                if manifests.len() > MAX_MANIFESTS {
                    files.push(format!("and {} more", manifests.len() - MAX_MANIFESTS));
                }
                let verb = if manifests.len() == 1 {
                    "declares"
                } else {
                    "declare"
                };
                let mut line = format!("- {} — {verb} the dependency", files.join(", "));
                if !asked.is_empty() {
                    line.push_str(&format!(": {asked}"));
                }
                line
            })
            .collect();
        doc.section("Configuration", declaring.join("\n"));
        doc.section("See also", self.see_also(&[]));
    }

    pub(super) fn render_pattern(&self, doc: &mut Doc, _note: &Planned, q: &str) {
        let repo = self.repo;
        let symbol = repo.symbols[q];
        let impls: Vec<String> = repo
            .implementors
            .get(q)
            .map(|v| {
                v.iter()
                    .take(MAX_LISTED)
                    .map(|t| {
                        self.link(&format!("type:{t}"))
                            .unwrap_or_else(|| format!("`{}`", t.rsplit("::").next().unwrap_or(t)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        doc.section(
            "When to apply",
            format!(
                "When adding a type that must act as a `{}`. Existing implementations: {}.",
                symbol.name,
                join_and(&impls)
            ),
        );
        let methods: Vec<&&Symbol> = repo
            .children_of(q)
            .iter()
            .filter(|m| m.kind == SymbolKind::Method)
            .collect();
        let language = Language::from_path(&symbol.file);
        let (fence, code) = pattern_skeleton(symbol, &methods);
        doc.section("The pattern", format!("```{fence}\n{code}\n```"));
        // The whole comment: a reason is seldom in its first sentence.
        doc.section("Why", doc_body(&symbol.doc, language, false));
        doc.section(
            "See also",
            self.see_also(&[
                self.link(&format!("type:{q}")),
                self.plan.owner.get(q).and_then(|id| self.link(id)),
            ]),
        );
    }
}

/// The code a new type writes to take on a trait pattern, and the language it is in.
fn pattern_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> (&'static str, String) {
    let language = Language::from_path(&symbol.file);
    let keyword = if symbol.kind == SymbolKind::Class {
        "extends"
    } else {
        "implements"
    };
    match language {
        Language::Python => {
            let mut code = format!("class NewType({}):\n", symbol.name);
            let public: Vec<&&&Symbol> = methods
                .iter()
                .filter(|m| m.visibility != Visibility::Private && m.name != "__init__")
                .take(MAX_LISTED)
                .collect();
            for m in &public {
                code.push_str(&format!("    {}:\n        ...\n", m.signature));
            }
            if public.is_empty() {
                code.push_str("    ...\n");
            }
            ("python", code.trim_end().to_string())
        }
        Language::Java => {
            let mut code = format!("class NewType {keyword} {} {{\n", symbol.name);
            for m in methods
                .iter()
                .filter(|m| m.visibility != Visibility::Private && m.name != symbol.name)
                .take(MAX_LISTED)
            {
                code.push_str(&format!(
                    "    {} {{\n        throw new UnsupportedOperationException();\n    }}\n",
                    m.signature
                ));
            }
            code.push('}');
            ("java", code)
        }
        Language::Kotlin => ("kotlin", kotlin_skeleton(symbol, methods)),
        Language::Go if symbol.kind == SymbolKind::Interface => {
            let mut code = "type NewType struct{}".to_string();
            for m in methods.iter().take(MAX_LISTED) {
                code.push_str(&format!(
                    "\n\nfunc (t *NewType) {} {{\n\tpanic(\"not implemented\")\n}}",
                    m.signature
                ));
            }
            ("go", code)
        }
        // A struct is taken on by embedding it.
        Language::Go => (
            "go",
            format!("type NewType struct {{\n\t{}\n}}", symbol.name),
        ),
        Language::CSharp => ("csharp", csharp_skeleton(symbol, methods)),
        Language::C | Language::Cpp => ("cpp", cpp_skeleton(symbol, methods)),
        Language::TypeScript | Language::JavaScript => {
            let mut code = format!("class NewType {keyword} {} {{\n", symbol.name);
            for m in methods
                .iter()
                .filter(|m| m.visibility != Visibility::Private && m.name != "constructor")
                .take(MAX_LISTED)
            {
                code.push_str(&format!(
                    "  {} {{\n    throw new Error(\"not implemented\");\n  }}\n",
                    m.signature
                ));
            }
            code.push('}');
            (
                if language == Language::TypeScript {
                    "ts"
                } else {
                    "js"
                },
                code,
            )
        }
        _ => {
            let mut code = format!("impl {} for NewType {{\n", symbol.name);
            for m in methods {
                code.push_str(&format!(
                    "    {} {{\n        todo!()\n    }}\n",
                    m.signature
                ));
            }
            code.push('}');
            ("rust", code)
        }
    }
}

/// The skeleton for Kotlin: an interface is implemented, a class is extended through what it lets be overridden.
fn kotlin_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String {
    // An interface is implemented; a class is extended through
    // what it lets be overridden.
    let parameters = kotlin_type_parameters(&symbol.signature, &symbol.name);
    let generic = if parameters.is_empty() {
        String::new()
    } else {
        format!("<{}>", parameters.join(", "))
    };
    let supertype = if symbol.kind == SymbolKind::Class {
        format!("{}{generic}()", symbol.name)
    } else {
        format!("{}{generic}", symbol.name)
    };
    let mut code = format!("class NewType{generic} : {supertype} {{\n");
    for m in methods
        .iter()
        .filter(|m| m.visibility != Visibility::Private && m.name != symbol.name)
        .filter(|m| {
            symbol.kind != SymbolKind::Class
                || m.signature
                    .split_whitespace()
                    .any(|w| matches!(w, "abstract" | "open" | "override"))
        })
        .take(MAX_LISTED)
    {
        code.push_str(&format!(
            "    {} {{\n        TODO()\n    }}\n",
            kotlin_override(&m.signature)
        ));
    }
    code.push('}');
    code
}

/// The skeleton for C#: a class is extended through what it lets be overridden.
fn csharp_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String {
    let mut code = format!("class NewType : {} {{\n", symbol.name);
    for m in methods
        .iter()
        .filter(|m| m.visibility != Visibility::Private && m.name != symbol.name)
        // A class is extended through what it lets be overridden.
        .filter(|m| {
            symbol.kind != SymbolKind::Class
                || m.signature
                    .split_whitespace()
                    .any(|w| matches!(w, "abstract" | "virtual"))
        })
        .take(MAX_LISTED)
    {
        code.push_str(&format!(
            "    {} {{\n        throw new NotImplementedException();\n    }}\n",
            csharp_override(&m.signature)
        ));
    }
    code.push('}');
    code
}

/// The skeleton for C++: a class is extended through its virtual methods.
fn cpp_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String {
    let mut code = format!("class NewType : public {} {{\npublic:\n", symbol.name);
    for m in methods
        .iter()
        .filter(|m| m.visibility == Visibility::Public)
        .filter(|m| {
            !m.attrs
                .iter()
                .any(|a| matches!(a.as_str(), "destructor" | "special"))
                && m.name != symbol.name
        })
        // A class is extended through what it lets be overridden.
        .filter(|m| symbol.kind != SymbolKind::Class || m.attrs.iter().any(|a| a == "virtual"))
        .take(MAX_LISTED)
    {
        code.push_str(&format!(
            "    {} {{\n        throw std::logic_error(\"not implemented\");\n    }}\n",
            cpp_override(&m.signature)
        ));
    }
    code.push_str("};");
    code
}
