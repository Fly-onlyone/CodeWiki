//! Resolving a path written at a use site, and a name that has no path.

use super::*;

impl<'a> Resolver<'a> {
    /// Resolve a path as written at a use site inside `module`.
    pub fn lookup(
        &self,
        path: &[String],
        module: &str,
        self_type: Option<&str>,
    ) -> Option<&'a Symbol> {
        if self.c_modules.contains(module) {
            return self
                .lookup_c(path, module, None, Want::Module)
                .or_else(|| self.lookup_c(path, module, None, Want::Value));
        }
        let abs = self.absolutize(path, module, self_type)?;
        let explicit = matches!(path[0].as_str(), "crate" | "self" | "super" | "Self");
        if explicit {
            return self.resolve_abs(&abs, 0);
        }
        if self.csharp_modules.contains(module) {
            return self.lookup_csharp(path, module);
        }
        let mut candidates: Vec<Vec<String>> = Vec::new();
        if let Some(target) = self.imports.get(module).and_then(|m| m.get(&path[0])) {
            let mut c = target.clone();
            c.extend(path[1..].iter().cloned());
            candidates.push(c);
        }
        let mut local: Vec<String> = module.split("::").map(str::to_string).collect();
        local.extend(path.iter().cloned());
        candidates.push(local);
        if self.crate_names.contains(path[0].as_str()) {
            candidates.push(path.to_vec());
        }
        if let Some(found) = candidates.iter().find_map(|c| self.resolve_abs(c, 0)) {
            return Some(found);
        }
        let globs = self.globs.get(module)?;
        for p in self.glob_positions(module, &path[0], globs) {
            #[cfg(test)]
            self.glob_steps.set(self.glob_steps.get() + 1);
            let mut c = globs[p].clone();
            c.extend(path.iter().cloned());
            if let Some(found) = self.resolve_abs(&c, 0) {
                return Some(found);
            }
        }
        None
    }

    /// [`Self::lookup`] for code in a C# namespace. A name there is a symbol
    /// at the place its alias, its namespace, a namespace around it or a
    /// `using` gives, so each candidate is one direct lookup.
    pub(super) fn lookup_csharp(&self, path: &[String], module: &str) -> Option<&'a Symbol> {
        let tail = path.join("::");
        let direct = |prefix: &str| {
            let name = if prefix.is_empty() {
                tail.clone()
            } else {
                format!("{prefix}::{tail}")
            };
            self.symbols.get(name.as_str()).copied()
        };
        if let Some(target) = self.imports.get(module).and_then(|m| m.get(&path[0])) {
            let mut c = target.clone();
            c.extend(path[1..].iter().cloned());
            if let Some(found) = self.symbols.get(c.join("::").as_str()) {
                return Some(found);
            }
        }
        direct(module)
            .or_else(|| {
                self.crate_names
                    .contains(path[0].as_str())
                    .then(|| direct(""))
                    .flatten()
            })
            .or_else(|| {
                // Only the targets that can have the name: a namespace holds
                // the `using`s of all its files, and each name tried them all.
                let globs = self.globs.get(module)?;
                self.glob_positions(module, &path[0], globs)
                    .into_iter()
                    .find_map(|p| {
                        #[cfg(test)]
                        self.glob_steps.set(self.glob_steps.get() + 1);
                        direct(&globs[p].join("::"))
                    })
            })
    }

    /// [`Self::lookup`], then the scopes enclosing `from`: an item declared
    /// inside a function is visible to the code around it.
    pub fn lookup_from(
        &self,
        path: &[String],
        module: &str,
        self_type: Option<&str>,
        from: &str,
    ) -> Option<&'a Symbol> {
        if self.c_modules.contains(module) {
            return self.lookup_c(path, module, Some(from), Want::Value);
        }
        if let Some(found) = self.lookup(path, module, self_type) {
            return Some(found);
        }
        if matches!(path[0].as_str(), "crate" | "self" | "super" | "Self") {
            return None;
        }
        let mut scope: Vec<&str> = from.split("::").collect();
        let floor = module.split("::").count();
        while scope.len() > floor {
            // A class body is not a scope for the code inside its methods:
            // a bare name there never means a sibling member. In C# it does
            // for the parts of a partial type, which the parser of one file
            // cannot see, but never for a constructor, which is named like
            // its class.
            let class = self.symbols.get(scope.join("::").as_str()).filter(|s| {
                matches!(s.kind, SymbolKind::Class | SymbolKind::Interface)
                    // A Go type is no scope either: a bare name in a method is
                    // a function of the package, never a sibling method.
                    || (s.kind.is_type() && Language::from_path(&s.file) == Language::Go)
            });
            let csharp = class.is_some_and(|s| Language::from_path(&s.file) == Language::CSharp);
            if class.is_some() && !csharp {
                scope.pop();
                continue;
            }
            let mut candidate: Vec<String> = scope.iter().map(|s| s.to_string()).collect();
            candidate.extend(path.iter().cloned());
            let class_name = scope.last().copied();
            if let Some(found) = self.resolve_abs(&candidate, 0)
                && !(csharp
                    && found.kind == SymbolKind::Method
                    && Some(found.name.as_str()) == class_name)
            {
                return Some(found);
            }
            scope.pop();
        }
        None
    }

    /// Whether code in `module` can reach the crate `symbol` is declared in:
    /// its own crate, or one its manifest depends on. A crate no manifest
    /// describes reaches every crate.
    pub(super) fn reaches(&self, module: &str, symbol: &Symbol) -> bool {
        let from = module.split("::").next().unwrap_or("");
        let to = symbol.qualified.split("::").next().unwrap_or("");
        from == to
            || self
                .crate_deps
                .get(from)
                .is_none_or(|deps| deps.contains(to))
    }

    /// Fall back to matching by bare name when path resolution fails.
    ///
    /// A name that only one method has is taken to mean it, unless the caller
    /// cannot see that method: a call such as `request.header(..)` on a type
    /// from a dependency must not bind to a private `header` elsewhere, and
    /// gpui's `div().size(..)` must not bind to a `size` in a crate the
    /// caller's crate does not depend on. When
    /// several methods share the name, a Rust caller gets the one declared in
    /// its own module, if there is just one. With `private_here`, the name is
    /// common enough that only a private method of the caller's own module is
    /// taken.
    ///
    /// Outside Rust and the C family nothing here depends on the caller's
    /// module but its crate, and `accept` is the same for every call, so one
    /// answer serves each name, language and crate. A Rust answer depends on
    /// the caller's module too, so the symbols of each name are grouped once
    /// by crate and by module (see [`Self::rust_bare_name`]). A C or C++
    /// answer depends on what the caller's module includes: its symbols are
    /// grouped once by the module that declares them (see
    /// [`Self::c_bare_name`]).
    pub(super) fn by_bare_name(
        &self,
        name: &str,
        module: &str,
        language: Language,
        accept: impl Fn(&Symbol) -> bool,
        private_here: bool,
    ) -> Option<(&'a Symbol, Confidence)> {
        if language == Language::Rust {
            return self.rust_bare_name(name, module, accept, private_here);
        }
        if language.is_c_family() {
            return self.c_bare_name(name, module, language, accept, private_here);
        }
        let krate = module.split("::").next().unwrap_or("");
        let key = (name.to_string(), language, krate.to_string(), private_here);
        if let Some(found) = self.bare_names.borrow().get(&key) {
            return *found;
        }
        let found = self.scan_bare_name(name, module, language, accept, private_here);
        self.bare_names.borrow_mut().insert(key, found);
        found
    }

    pub(super) fn scan_bare_name(
        &self,
        name: &str,
        module: &str,
        language: Language,
        accept: impl Fn(&Symbol) -> bool,
        private_here: bool,
    ) -> Option<(&'a Symbol, Confidence)> {
        let rust = language == Language::Rust;
        let visible = |s: &Symbol| !rust || (visible_from(s, module) && self.reaches(module, s));
        let only = |found: Vec<&'a Symbol>| (found.len() == 1).then(|| found[0]);
        // A name never matches a symbol written in another language, Java
        // and Kotlin included: a receiver of unknown type calls `readLine`
        // or `add` of the platform far more often than a method of the other
        // language. Paths and imports do cross between the two.
        let named = self.by_name.get(name)?;
        #[cfg(test)]
        self.bare_scanned.set(self.bare_scanned.get() + named.len());
        let all: Vec<&Symbol> = named
            .iter()
            .copied()
            .filter(|s| {
                accept(s)
                    && same_language(Language::from_path(&s.file), language)
                    && (!language.is_c_family() || self.c_sees(module, s))
            })
            .collect();
        let here = |found: &[&'a Symbol], private: bool| {
            only(
                found
                    .iter()
                    .copied()
                    .filter(|s| rust && home_module(s) == module && visible(s))
                    .filter(|s| !private || s.visibility == Visibility::Private)
                    .collect(),
            )
        };
        if private_here {
            return here(&all, true).map(|s| (s, Confidence::Low));
        }
        if all.len() == 1 {
            return visible(all[0]).then(|| (all[0], Confidence::Medium));
        }
        let krate = module.split("::").next().unwrap_or("");
        let prefix = format!("{krate}::");
        let same: Vec<&Symbol> = all
            .into_iter()
            .filter(|s| s.qualified.starts_with(&prefix))
            .collect();
        if same.len() == 1 {
            return visible(same[0]).then(|| (same[0], Confidence::Low));
        }
        // `page.id()` in `doc_view` means `doc_view::Page::id` sooner than a
        // `tray::Command::id`.
        here(&same, false).map(|s| (s, Confidence::Low))
    }

    /// [`Self::scan_bare_name`] for a Rust caller, from the symbols of the
    /// name grouped once. A method name that every module declares (`new`,
    /// `total`) would otherwise cost every symbol of it at every call: the
    /// square of the repository. A call costs the symbols of its own module.
    fn rust_bare_name(
        &self,
        name: &str,
        module: &str,
        accept: impl Fn(&Symbol) -> bool,
        private_here: bool,
    ) -> Option<(&'a Symbol, Confidence)> {
        let krate = module.split("::").next().unwrap_or("");
        // `a:` and `a:::x` would put the symbol under `a`: the groups by the
        // text before the first `::` cannot answer for such a crate.
        if krate.ends_with(':') {
            return self.scan_bare_name(name, module, Language::Rust, accept, private_here);
        }
        let cached = self.rust_bare.borrow().get(name).cloned();
        let index = match cached {
            Some(index) => index,
            None => {
                let named = self.by_name.get(name)?;
                #[cfg(test)]
                self.bare_scanned.set(self.bare_scanned.get() + named.len());
                let index = Rc::new(BareIndex::new(named, accept));
                self.rust_bare
                    .borrow_mut()
                    .insert(name.to_string(), Rc::clone(&index));
                index
            }
        };
        let visible = |s: &Symbol| visible_from(s, module) && self.reaches(module, s);
        let only = |found: Vec<&'a Symbol>| (found.len() == 1).then(|| found[0]);
        let mine = index.by_home.get(module).map_or(&[][..], Vec::as_slice);
        #[cfg(test)]
        self.bare_scanned.set(self.bare_scanned.get() + mine.len());
        if private_here {
            return only(
                mine.iter()
                    .copied()
                    .filter(|s| visible(s) && s.visibility == Visibility::Private)
                    .collect(),
            )
            .map(|s| (s, Confidence::Low));
        }
        if let [one] = index.all[..] {
            return visible(one).then_some((one, Confidence::Medium));
        }
        let same = index.by_crate.get(krate).map_or(&[][..], Vec::as_slice);
        if let [one] = same[..] {
            return visible(one).then_some((one, Confidence::Low));
        }
        let prefix = format!("{krate}::");
        only(
            mine.iter()
                .copied()
                .filter(|s| s.qualified.starts_with(&prefix) && visible(s))
                .collect(),
        )
        .map(|s| (s, Confidence::Low))
    }
}

/// The Rust symbols one bare name may mean, grouped as
/// [`Resolver::scan_bare_name`] narrows them for a caller.
pub(super) struct BareIndex<'a> {
    /// The symbols `accept` takes, written in Rust.
    all: Vec<&'a Symbol>,
    /// The same by the text before the first `::` of their qualified name:
    /// for a crate `c`, the symbols whose name starts with `c::`.
    by_crate: HashMap<&'a str, Vec<&'a Symbol>>,
    /// The same by the module that declares them ([`home_module`]).
    by_home: HashMap<&'a str, Vec<&'a Symbol>>,
}

impl<'a> BareIndex<'a> {
    fn new(named: &[&'a Symbol], accept: impl Fn(&Symbol) -> bool) -> Self {
        let mut index = Self {
            all: Vec::new(),
            by_crate: HashMap::new(),
            by_home: HashMap::new(),
        };
        for &s in named {
            if !accept(s) || !same_language(Language::from_path(&s.file), Language::Rust) {
                continue;
            }
            index.all.push(s);
            if let Some(end) = s.qualified.find("::") {
                index
                    .by_crate
                    .entry(&s.qualified[..end])
                    .or_default()
                    .push(s);
            }
            index.by_home.entry(home_module(s)).or_default().push(s);
        }
        index
    }
}
