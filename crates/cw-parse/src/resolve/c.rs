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
