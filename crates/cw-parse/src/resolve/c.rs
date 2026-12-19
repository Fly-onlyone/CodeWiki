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
        let graph = &mut self.c_includes;
        for (_, parsed) in files {
            for u in &parsed.uses {
                if u.glob && self.c_modules.contains(&u.scope) {
                    let included = u.path.join("::");
                    if included != u.scope && self.c_modules.contains(&included) {
                        let from = graph.id(&u.scope);
                        let to = graph.id(&included);
                        graph.includes[from as usize].push(to);
                        graph.included_by[to as usize].push(from);
                    }
                }
            }
        }
        for list in graph.includes.iter_mut().chain(&mut graph.included_by) {
            list.sort_unstable();
            list.dedup();
        }
    }

    /// How far `module` sees the module `home`: 0 for itself, 1 for one it
    /// includes, 2 for one reached through more headers (eight includes at
    /// most, as the walk of the preprocessor is cut off), and `None` for one
    /// it does not see.
    ///
    /// The walk from `module` goes one level of includes further only when a
    /// question needs it, and is kept for the next questions. Behind an
    /// umbrella header every module sees every other: listing all it sees
    /// for each module cost the square of the repository in time and memory,
    /// where asking for the few headers that declare a name costs a level or
    /// two.
    pub(super) fn c_depth(&self, module: &str, home: &str) -> Option<u8> {
        if home == module {
            return Some(0);
        }
        let graph = &self.c_includes;
        let (&from, &to) = (graph.ids.get(module)?, graph.ids.get(home)?);
        self.c_depth_of(from, to)
    }

    /// [`Self::c_depth`] by the numbers of two different modules.
    fn c_depth_of(&self, from: u32, to: u32) -> Option<u8> {
        let graph = &self.c_includes;
        let parents = &graph.included_by[to as usize];
        // Nothing includes it: only the module itself sees it.
        if parents.is_empty() {
            return None;
        }
        let mut walks = self.c_seen.borrow_mut();
        loop {
            let walk = walks.of(from);
            if let Some(&depth) = walk.level.get(&to) {
                return Some(depth.min(2));
            }
            if walk.frontier.is_empty() || walk.depth >= C_INCLUDE_DEPTH {
                return None;
            }
            // One include past the frontier, through whichever side is
            // fewer: what includes `home`, or the frontier.
            let next = walk.depth + 1;
            #[cfg(test)]
            self.c_steps
                .set(self.c_steps.get() + parents.len().min(walk.frontier.len()));
            let near = if parents.len() <= walk.frontier.len() {
                parents
                    .iter()
                    .any(|p| walk.level.get(p) == Some(&walk.depth))
            } else {
                walk.frontier
                    .iter()
                    .any(|&m| graph.includes[m as usize].binary_search(&to).is_ok())
            };
            if near {
                return Some(next.min(2));
            }
            let mut frontier = Vec::new();
            for &current in &walk.frontier {
                for &included in &graph.includes[current as usize] {
                    #[cfg(test)]
                    self.c_steps.set(self.c_steps.get() + 1);
                    if let std::collections::hash_map::Entry::Vacant(e) = walk.level.entry(included)
                    {
                        e.insert(next);
                        frontier.push(included);
                    }
                }
            }
            let met = frontier.len();
            walk.frontier = frontier;
            walk.depth = next;
            walks.held += met;
            walks.shed(from, walk_room());
        }
    }

    /// Call `visit` with each of `homes` that the module `from` sees, itself
    /// left out, until `visit` answers true. `homes` are numbers of modules
    /// that something includes, ascending.
    ///
    /// A module the walk does not reach takes the walk to its end, and from
    /// then on the modules the walk met are tried when they are fewer than
    /// the homes left: a question costs the smaller of the two.
    fn c_seen_of(&self, from: Option<u32>, homes: &[u32], mut visit: impl FnMut(u32) -> bool) {
        let Some(from) = from else {
            return;
        };
        for (at, &home) in homes.iter().enumerate() {
            let rest = &homes[at..];
            {
                let walks = self.c_seen.borrow();
                if let Some(walk) = walks.ended(from)
                    && walk.level.len() < rest.len()
                {
                    for &met in walk.level.keys() {
                        #[cfg(test)]
                        self.bare_scanned.set(self.bare_scanned.get() + 1);
                        if met != from && rest.binary_search(&met).is_ok() {
                            #[cfg(test)]
                            self.c_bare_by_walk.set(self.c_bare_by_walk.get() + 1);
                            if visit(met) {
                                return;
                            }
                        }
                    }
                    return;
                }
            }
            #[cfg(test)]
            self.bare_scanned.set(self.bare_scanned.get() + 1);
            if home != from && self.c_depth_of(from, home).is_some() && visit(home) {
                return;
            }
        }
    }

    /// [`Self::scan_bare_name`] for a caller in C or C++, from the symbols
    /// of the name grouped once. A method name that every class declares
    /// (`init`, `total`) would otherwise cost every symbol of it at every
    /// call, each with a walk through the includes: the square of the
    /// repository. A call costs the symbols of its own module and, of the
    /// headers that declare the name and the modules the caller sees, the
    /// fewer; it stops as soon as two symbols of the caller's folder are
    /// seen, since the name then means nothing.
    pub(super) fn c_bare_name(
        &self,
        name: &str,
        module: &str,
        language: Language,
        accept: impl Fn(&Symbol) -> bool,
        private_here: bool,
    ) -> Option<(&'a Symbol, Confidence)> {
        // Only a Rust caller is given a private method of its own module.
        if private_here {
            return None;
        }
        let krate = module.split("::").next().unwrap_or("");
        // As for Rust: the groups by the text before the first `::` cannot
        // answer for such a folder.
        if krate.ends_with(':') {
            return self.scan_bare_name(name, module, language, accept, private_here);
        }
        let cached = self.c_bare.borrow().get(name).cloned();
        let index = match cached {
            Some(index) => index,
            None => {
                let named = self.by_name.get(name)?;
                #[cfg(test)]
                self.bare_scanned.set(self.bare_scanned.get() + named.len());
                let index = Rc::new(self.c_bare_index(named, accept));
                self.c_bare
                    .borrow_mut()
                    .insert(name.to_string(), Rc::clone(&index));
                index
            }
        };
        let from = self.c_includes.ids.get(module).copied();
        let own = index.by_home.get(module).map_or(&[][..], Vec::as_slice);
        #[cfg(test)]
        self.bare_scanned.set(self.bare_scanned.get() + own.len());
        let prefix = format!("{krate}::");
        // The symbols of the caller's own folder that it sees.
        let mut same = Met::default();
        for &s in own {
            if s.qualified.starts_with(&prefix) {
                same.add(s);
            }
        }
        if same.count < 2
            && let Some(homes) = index.crate_homes.get(krate)
        {
            self.c_seen_of(from, homes, |home| {
                for &s in &index.shared[&home] {
                    if s.qualified.starts_with(&prefix) {
                        same.add(s);
                    }
                }
                same.count >= 2
            });
        }
        if same.count >= 2 {
            return None;
        }
        // Every symbol it sees: one alone is the answer.
        let mut all = Met::default();
        for &s in own {
            all.add(s);
        }
        if all.count < 2 {
            self.c_seen_of(from, &index.homes, |home| {
                for &s in &index.shared[&home] {
                    all.add(s);
                }
                all.count >= 2
            });
        }
        match (all.count, same.count) {
            (1, _) => all.first.map(|s| (s, Confidence::Medium)),
            (_, 1) => same.first.map(|s| (s, Confidence::Low)),
            _ => None,
        }
    }

    /// The C and C++ symbols of one name that `accept` takes, grouped for
    /// [`Self::c_bare_name`].
    fn c_bare_index(
        &self,
        named: &[&'a Symbol],
        accept: impl Fn(&Symbol) -> bool,
    ) -> CBareIndex<'a> {
        let graph = &self.c_includes;
        let mut index = CBareIndex::default();
        for &s in named {
            if !accept(s) || !Language::from_path(&s.file).is_c_family() {
                continue;
            }
            let Some(home) = self.c_home(s) else {
                continue;
            };
            index.by_home.entry(home).or_default().push(s);
            if s.visibility != Visibility::Public {
                continue;
            }
            let Some(&id) = graph.ids.get(home) else {
                continue;
            };
            if graph.included_by[id as usize].is_empty() {
                continue;
            }
            index.shared.entry(id).or_default().push(s);
            if let Some(end) = s.qualified.find("::") {
                index
                    .crate_homes
                    .entry(&s.qualified[..end])
                    .or_default()
                    .push(id);
            }
        }
        index.homes = index.shared.keys().copied().collect();
        index.homes.sort_unstable();
        for homes in index.crate_homes.values_mut() {
            homes.sort_unstable();
            homes.dedup();
        }
        index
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
        symbol.visibility == Visibility::Public && self.c_depth(module, home).is_some()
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
            let Some(depth) = self.c_depth(module, home) else {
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

/// The C and C++ symbols one bare name may mean, grouped as
/// [`Resolver::scan_bare_name`] narrows them for a caller.
#[derive(Default)]
pub(super) struct CBareIndex<'a> {
    /// The symbols by the module that declares them: a module sees its own.
    by_home: HashMap<&'a str, Vec<&'a Symbol>>,
    /// The public ones in a module that another includes, by the number of
    /// that module: the only ones another module can see.
    shared: HashMap<u32, Vec<&'a Symbol>>,
    /// The numbers of those modules, ascending.
    homes: Vec<u32>,
    /// The text before the first `::` of a shared symbol's name -> the
    /// numbers of the modules that declare such a symbol, ascending.
    crate_homes: HashMap<&'a str, Vec<u32>>,
}

/// How many symbols were met, and the first of them.
#[derive(Default)]
struct Met<'a> {
    count: usize,
    first: Option<&'a Symbol>,
}

impl<'a> Met<'a> {
    fn add(&mut self, symbol: &'a Symbol) {
        if self.count == 0 {
            self.first = Some(symbol);
        }
        self.count += 1;
    }
}

/// How many includes deep a module sees: the walk stops there.
const C_INCLUDE_DEPTH: u8 = 8;

/// The walks the kept walks may hold together, in modules met. Past it the
/// oldest are dropped: the questions of one file all come from one module.
const C_WALK_ROOM: usize = 1 << 20;

#[cfg(test)]
thread_local! {
    /// Tests: the room to give the walks in place of [`C_WALK_ROOM`].
    pub(super) static WALK_ROOM: Cell<Option<usize>> = const { Cell::new(None) };
}

fn walk_room() -> usize {
    #[cfg(test)]
    if let Some(room) = WALK_ROOM.with(|r| r.get()) {
        return room;
    }
    C_WALK_ROOM
}

/// The modules of C and C++ code by number, and what each includes.
#[derive(Default)]
pub(super) struct Includes {
    pub(super) ids: HashMap<String, u32>,
    /// Module -> the modules it includes, ascending.
    pub(super) includes: Vec<Vec<u32>>,
    /// Module -> the modules that include it, ascending.
    pub(super) included_by: Vec<Vec<u32>>,
}

impl Includes {
    fn id(&mut self, module: &str) -> u32 {
        if let Some(&id) = self.ids.get(module) {
            return id;
        }
        let id = self.includes.len() as u32;
        self.ids.insert(module.to_string(), id);
        self.includes.push(Vec::new());
        self.included_by.push(Vec::new());
        id
    }
}

/// A walk through includes from one module, as far as questions took it.
pub(super) struct Walk {
    /// Module -> how many includes away it is, for every module met.
    level: HashMap<u32, u8>,
    /// The modules met last, `depth` includes away.
    frontier: Vec<u32>,
    depth: u8,
}

/// The walks kept, oldest first.
#[derive(Default)]
pub(super) struct Walks {
    walks: HashMap<u32, Walk>,
    order: std::collections::VecDeque<u32>,
    /// The modules the kept walks have met, together.
    pub(super) held: usize,
}

impl Walks {
    /// The walk from `from`, begun when there is none.
    fn of(&mut self, from: u32) -> &mut Walk {
        if !self.walks.contains_key(&from) {
            self.order.push_back(from);
            self.held += 1;
        }
        self.walks.entry(from).or_insert_with(|| Walk {
            level: HashMap::from([(from, 0)]),
            frontier: vec![from],
            depth: 0,
        })
    }

    /// The walk from `from` when it is kept and at its end: it met every
    /// module `from` sees.
    fn ended(&self, from: u32) -> Option<&Walk> {
        self.walks
            .get(&from)
            .filter(|walk| walk.frontier.is_empty() || walk.depth >= C_INCLUDE_DEPTH)
    }

    /// Drop the oldest walks but `keep` while they hold more than `room`.
    pub(super) fn shed(&mut self, keep: u32, room: usize) {
        let mut rest = self.order.len();
        while self.held > room && rest > 0 {
            rest -= 1;
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if oldest == keep {
                self.order.push_back(oldest);
                continue;
            }
            if let Some(walk) = self.walks.remove(&oldest) {
                self.held -= walk.level.len();
            }
        }
    }
}
