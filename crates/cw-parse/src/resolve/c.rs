//! How C and C++ code is resolved: modules, includes and the names a file sees.

use super::*;

impl<'a> Resolver<'a> {
    /// Find the modules of C and C++ code, what each includes, and the
    /// namespaces that were declared.
    pub(super) fn see_c_modules(&mut self, symbols: &[Symbol], files: &[(String, ParsedFile)]) {
        for s in symbols {
            if Language::from_path(&s.file).is_c_family() {
                if s.kind == SymbolKind::Module {
                    self.c_modules.insert(s.qualified.clone());
                }
                for attr in &s.attrs {
                    if let Some(namespace) = attr.strip_prefix(crate::c::NAMESPACE_ATTR) {
                        self.c_namespaces
                            .extend(namespace.split("::").map(str::to_string));
                    }
                }
            }
        }
        if self.c_modules.is_empty() {
            return;
        }
        for (_, parsed) in files {
            for u in &parsed.uses {
                if u.glob && self.c_modules.contains(&u.scope) {
                    let included = u.path.join("::");
                    if included != u.scope && self.c_modules.contains(&included) {
                        let list = self.c_includes.entry(u.scope.clone()).or_default();
                        if !list.contains(&included) {
                            list.push(included);
                        }
                    }
                }
            }
        }
    }

    /// The modules `module` sees, nearest first: itself, what its files
    /// include, and what those include. Transitive, as the preprocessor is.
    pub(super) fn c_seen(&self, module: &str) -> Rc<HashMap<String, u8>> {
        if let Some(found) = self.c_seen.borrow().get(module) {
            return Rc::clone(found);
        }
        let mut seen: HashMap<String, u8> = HashMap::new();
        seen.insert(module.to_string(), 0);
        let mut frontier = vec![module.to_string()];
        let mut depth = 0u8;
        while !frontier.is_empty() && depth < 8 {
            depth = depth.saturating_add(1);
            let mut next = Vec::new();
            for current in frontier {
                for included in self.c_includes.get(&current).into_iter().flatten() {
                    if !seen.contains_key(included) {
                        seen.insert(included.clone(), depth.min(2));
                        next.push(included.clone());
                    }
                }
            }
            frontier = next;
        }
        let seen = Rc::new(seen);
        self.c_seen
            .borrow_mut()
            .insert(module.to_string(), Rc::clone(&seen));
        seen
    }

    /// The module a C or C++ symbol is declared in.
    pub(super) fn c_home<'s>(&self, symbol: &'s Symbol) -> Option<&'s str> {
        let mut end = symbol.qualified.len();
        loop {
            let prefix = &symbol.qualified[..end];
            if self.c_modules.contains(prefix) {
                return Some(prefix);
            }
            end = prefix.rfind("::")?;
        }
    }

    /// Whether code in `module` can name `symbol`: it is in the module or in
    /// a header the module includes, and not private to another file.
    pub(super) fn c_sees(&self, module: &str, symbol: &Symbol) -> bool {
        let Some(home) = self.c_home(symbol) else {
            return false;
        };
        if home == module {
            return true;
        }
        symbol.visibility == Visibility::Public && self.c_seen(module).contains_key(home)
    }

    /// Resolve a name written in a C or C++ module. The enclosing scopes of
    /// `from` come first (the class, then the module), then whatever the
    /// module sees, the nearest header first. A name that two headers at the
    /// same distance both declare names nothing.
    pub(super) fn lookup_c(
        &self,
        path: &[String],
        module: &str,
        from: Option<&str>,
        want: Want,
    ) -> Option<&'a Symbol> {
        if want == Want::Module {
            return self
                .symbols
                .get(path.join("::").as_str())
                .filter(|s| s.kind == SymbolKind::Module)
                .copied();
        }
        let mut path = path;
        // `ns::f` names `f`: namespaces are no part of a symbol's name, but
        // `std::` is nobody's here.
        while path.len() > 1 && self.c_namespaces.contains(&path[0]) {
            path = &path[1..];
        }
        let name = path.last()?;
        let accepts = |s: &Symbol| match want {
            Want::Type => s.kind.is_type() || s.kind == SymbolKind::TypeAlias,
            Want::Call => {
                matches!(
                    s.kind,
                    SymbolKind::Function | SymbolKind::Method | SymbolKind::Macro
                ) || s.kind.is_type()
            }
            Want::Value => !matches!(s.kind, SymbolKind::Module),
            Want::Module => false,
        };
        let tail = path.join("::");
        if let Some(from) = from {
            let floor = module.split("::").count();
            let mut scope: Vec<&str> = from.split("::").collect();
            scope.pop();
            while scope.len() >= floor {
                let candidate = format!("{}::{tail}", scope.join("::"));
                if let Some(found) = self.symbols.get(candidate.as_str())
                    && accepts(found)
                {
                    return Some(found);
                }
                scope.pop();
            }
        }
        let suffix = format!("::{tail}");
        let seen = self.c_seen(module);
        let mut best: Option<(u8, &'a Symbol)> = None;
        let mut tie = false;
        for symbol in self.by_name.get(name.as_str())? {
            if !Language::from_path(&symbol.file).is_c_family()
                || !accepts(symbol)
                || !symbol.qualified.ends_with(&suffix)
            {
                continue;
            }
            // A bare name is a method only inside its own class.
            if path.len() == 1 && symbol.kind == SymbolKind::Method {
                continue;
            }
            let Some(home) = self.c_home(symbol) else {
                continue;
            };
            let Some(&depth) = seen.get(home) else {
                continue;
            };
            if home != module && symbol.visibility != Visibility::Public {
                continue;
            }
            match best {
                Some((d, b)) if d < depth || (d == depth && b.qualified == symbol.qualified) => {}
                Some((d, _)) if d == depth => tie = true,
                _ => {
                    best = Some((depth, symbol));
                    tie = false;
                }
            }
        }
        best.filter(|_| !tie).map(|(_, s)| s)
    }

    /// The function a call of `symbol` runs: a constructor for a type, the
    /// function or macro itself.
    pub(super) fn c_callee(&self, symbol: &'a Symbol) -> Option<&'a Symbol> {
        if symbol.kind.is_type() {
            return self
                .symbols
                .get(format!("{}::{}", symbol.qualified, symbol.name).as_str())
                .copied()
                .filter(|s| s.kind == SymbolKind::Method);
        }
        Some(symbol)
    }
}
