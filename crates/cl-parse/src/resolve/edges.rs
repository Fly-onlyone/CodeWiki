//! Every edge of the repository: what each fact of a file points at.

use super::*;

/// The edges and the outside uses found so far.
#[derive(Default)]
struct Found {
    /// Each edge once, with the place of the first call it stands for.
    edges: BTreeMap<(String, String, EdgeKind, Confidence), u32>,
    external: BTreeMap<(String, String), BTreeSet<String>>,
}

impl Found {
    /// `at` is where a call stands in its file, and 0 for what is no call.
    fn add(&mut self, src: String, dst: String, kind: EdgeKind, conf: Confidence, at: u32) {
        if src != dst {
            self.edges
                .entry((src, dst, kind, conf))
                .and_modify(|first| *first = (*first).min(at))
                .or_insert(at);
        }
    }
}

fn callable(k: SymbolKind) -> bool {
    matches!(k, SymbolKind::Function | SymbolKind::Method)
}

impl<'a> Resolver<'a> {
    /// Build every edge for the repository.
    pub fn resolve(&self, files: &[(String, ParsedFile)]) -> Resolved {
        let mut found = Found::default();
        for (file, parsed) in files {
            self.resolve_uses(file, parsed, &mut found);
            self.resolve_mods(parsed, &mut found);
            self.resolve_impls(parsed, &mut found);
            self.resolve_calls(file, parsed, &mut found);
            self.resolve_value_refs(parsed, &mut found);
            self.resolve_type_refs(parsed, &mut found);
        }

        Resolved {
            edges: found
                .edges
                .into_iter()
                .map(|((src, dst, kind, confidence), site)| Edge {
                    src,
                    dst,
                    kind,
                    confidence,
                    site,
                })
                .collect(),
            external_uses: found
                .external
                .into_iter()
                .map(|((file, krate), names)| ExternalUse {
                    file,
                    krate,
                    names: leaves(names),
                })
                .collect(),
        }
    }

    /// An import is an edge between files; one that names no symbol of the
    /// repository is a use of what is outside it.
    fn resolve_uses(&self, file: &str, parsed: &ParsedFile, found: &mut Found) {
        let language = Language::from_path(file);
        for u in &parsed.uses {
            match self.lookup(&u.path, &u.scope, None) {
                Some(target) => found.add(
                    file_node(file),
                    file_node(&target.file),
                    EdgeKind::Imports,
                    Confidence::High,
                    0,
                ),
                None => {
                    let first = u.path[0].as_str();
                    let relative = !matches!(first, "crate" | "self" | "super");
                    let local_module = self
                        .symbols
                        .contains_key(format!("{}::{first}", u.scope).as_str());
                    if relative
                        && !local_module
                        && !self.crate_names.contains(first)
                        && !TOOLCHAIN_CRATES.contains(&first)
                    {
                        let taken = if language == Language::Rust {
                            let mut taken = u.path[1..].join("::");
                            if u.glob {
                                if !taken.is_empty() {
                                    taken.push_str("::");
                                }
                                taken.push('*');
                            }
                            taken
                        } else {
                            u.external.clone()
                        };
                        let names = found
                            .external
                            .entry((file.to_string(), first.to_string()))
                            .or_default();
                        if !taken.is_empty() {
                            names.insert(taken);
                        }
                    }
                }
            }
        }
    }

    /// A module declares the modules it holds.
    fn resolve_mods(&self, parsed: &ParsedFile, found: &mut Found) {
        for m in &parsed.mods {
            let child = format!("{}::{}", m.parent, m.name);
            if self.symbols.contains_key(child.as_str()) {
                found.add(
                    m.parent.clone(),
                    child,
                    EdgeKind::Declares,
                    Confidence::High,
                    0,
                );
            }
        }
    }

    /// A type implements the trait of an `impl`.
    fn resolve_impls(&self, parsed: &ParsedFile, found: &mut Found) {
        for i in &parsed.impls {
            let Some(trait_path) = &i.trait_path else {
                continue;
            };
            let (ty, tr) = if self.c_modules.contains(&i.module) {
                (
                    self.lookup_c(&i.type_path, &i.module, None, Want::Type),
                    self.lookup_c(trait_path, &i.module, None, Want::Type),
                )
            } else {
                (
                    self.lookup(&i.type_path, &i.module, None),
                    self.lookup(trait_path, &i.module, None),
                )
            };
            if let (Some(ty), Some(tr)) = (ty, tr) {
                found.add(
                    ty.qualified.clone(),
                    tr.qualified.clone(),
                    EdgeKind::Implements,
                    Confidence::High,
                    0,
                );
            }
        }
    }

    fn resolve_calls(&self, file: &str, parsed: &ParsedFile, found: &mut Found) {
        let language = Language::from_path(file);
        for c in &parsed.calls {
            let self_type = c.self_type.as_deref();
            let name = c.path.last().map(String::as_str).unwrap_or("");
            let hit = if c.method {
                self_type
                    .and_then(|t| self.symbols.get(format!("{t}::{name}").as_str()))
                    .map(|s| (*s, Confidence::Medium))
                    .or_else(|| {
                        // On a receiver of unknown type, a common name
                        // nearly always means a standard library method.
                        let common = COMMON_METHODS.contains(&name)
                            || COMMON_CSHARP_METHODS.contains(&name)
                            || COMMON_GO_METHODS.contains(&name)
                            || COMMON_KOTLIN_METHODS.contains(&name)
                            || (language.is_c_family() && COMMON_C_METHODS.contains(&name));
                        self.by_bare_name(
                            name,
                            &c.module,
                            language,
                            |s| {
                                s.kind == SymbolKind::Method
                                    || (s.kind == SymbolKind::Function
                                        && s.attrs.iter().any(|a| a == EXTENSION_ATTR))
                            },
                            common,
                        )
                        .map(|(s, _)| (s, Confidence::Low))
                    })
            } else {
                // A path that does not resolve names something outside the
                // repository (std, a dependency, a closure); never guess.
                if self.c_modules.contains(&c.module) {
                    self.lookup_c(&c.path, &c.module, Some(&c.caller), Want::Call)
                        .and_then(|s| self.c_callee(s))
                        .map(|s| (s, Confidence::High))
                } else {
                    self.lookup_from(&c.path, &c.module, self_type, &c.caller)
                        .filter(|s| callable(s.kind))
                        .map(|s| (s, Confidence::High))
                }
            };
            if let Some((target, conf)) = hit {
                found.add(
                    c.caller.clone(),
                    target.qualified.clone(),
                    EdgeKind::Calls,
                    conf,
                    c.at,
                );
            }
        }
    }

    /// A name used as a value: a macro, a function passed on, a constant.
    fn resolve_value_refs(&self, parsed: &ParsedFile, found: &mut Found) {
        for v in &parsed.value_refs {
            let Some(target) =
                self.lookup_from(&v.path, &v.module, v.self_type.as_deref(), &v.from)
            else {
                continue;
            };
            let kind = match target.kind {
                // A function-like macro named in code is a call of it.
                SymbolKind::Macro if Language::from_path(&target.file).is_c_family() => {
                    if v.call {
                        EdgeKind::Calls
                    } else {
                        EdgeKind::References
                    }
                }
                k if callable(k) && v.call => EdgeKind::Calls,
                // A function named without being called is passed as a
                // value; a constant or static is read.
                k if callable(k) => EdgeKind::References,
                SymbolKind::Const | SymbolKind::Static => EdgeKind::References,
                k if k.is_type() => EdgeKind::References,
                _ => continue,
            };
            let at = if kind == EdgeKind::Calls { v.at } else { 0 };
            found.add(
                v.from.clone(),
                target.qualified.clone(),
                kind,
                Confidence::High,
                at,
            );
        }
    }

    /// A name used as a type.
    fn resolve_type_refs(&self, parsed: &ParsedFile, found: &mut Found) {
        for r in &parsed.type_refs {
            let hit = if self.c_modules.contains(&r.module) {
                self.lookup_c(&r.path, &r.module, Some(&r.from), Want::Type)
            } else {
                self.lookup_from(&r.path, &r.module, None, &r.from)
            }
            .filter(|s| s.kind.is_type() || s.kind == SymbolKind::TypeAlias)
            .map(|s| (s, Confidence::High));
            if let Some((target, conf)) = hit {
                found.add(
                    r.from.clone(),
                    target.qualified.clone(),
                    EdgeKind::References,
                    conf,
                    0,
                );
            }
        }
    }
}
