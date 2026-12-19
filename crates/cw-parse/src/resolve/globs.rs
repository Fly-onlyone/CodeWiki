//! The glob targets of a module: which of them can provide a name.

use super::*;

impl<'a> Resolver<'a> {
    /// The segments that follow each prefix of the paths the resolver knows.
    pub(super) fn follows(&self) -> &Follows {
        self.follows.get_or_init(|| {
            let mut map: HashMap<String, HashSet<String>> = HashMap::new();
            let paths = self
                .symbols
                .keys()
                .copied()
                .chain(self.imports.keys().map(String::as_str))
                .chain(self.globs.keys().map(String::as_str));
            let mut ambiguous = Vec::new();
            for path in paths {
                if is_ambiguous(path) {
                    ambiguous.push(path.to_string());
                }
                for (end, _) in path.match_indices("::") {
                    let rest = &path[end + 2..];
                    let next = rest.split("::").next().unwrap_or("");
                    map.entry(path[..end].to_string())
                        .or_default()
                        .insert(next.to_string());
                }
            }
            for (module, aliases) in &self.imports {
                let next = map.entry(module.clone()).or_default();
                next.extend(aliases.keys().cloned());
            }
            Follows {
                next: map,
                ambiguous,
            }
        })
    }

    /// Whether the glob target `g` may provide a name that no symbol, import
    /// or glob below it shows: some module on the way to it imports or
    /// globs there, so `g` can lead anywhere.
    ///
    /// A glob of a module on the way is not searched for the next segment
    /// when that segment is an item of the module ([`Self::resolve_abs`]):
    /// a Python package globs its own subpackages (`from .sub import *` in
    /// `scale/__init__.py`), and taking that glob for a way out made every
    /// subpackage and module below it open, so that each name imported from
    /// the top tried every target before its own.
    pub(super) fn leads_anywhere(&self, g: &[String]) -> bool {
        let mut prefix = String::new();
        for (j, segment) in g.iter().enumerate() {
            if j > 0 && !self.is_opaque(&prefix) {
                if self.globs.contains_key(&prefix)
                    && !self
                        .symbols
                        .contains_key(format!("{prefix}::{segment}").as_str())
                {
                    return true;
                }
                if self
                    .imports
                    .get(&prefix)
                    .is_some_and(|aliases| aliases.contains_key(segment))
                {
                    return true;
                }
            }
            if j > 0 {
                prefix.push_str("::");
            }
            prefix.push_str(segment);
        }
        false
    }

    /// Index the glob targets of `module`: which first segments each can
    /// provide, itself and through the globs it has in turn. A target that
    /// cannot be told is `open`.
    pub(super) fn build_glob_index(&self, globs: &[Vec<String>]) -> GlobIndex {
        let comps: Vec<Rc<Comp>> = globs.iter().map(|g| self.provided(g)).collect();
        if comps.len() <= FEW_GLOBS {
            return GlobIndex::Few(comps);
        }
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        // The group of each component; none for a component that may provide
        // any name.
        let mut group_of: HashMap<*const Comp, Option<usize>> = HashMap::new();
        let mut open = Vec::new();
        let room = self.index_room.get();
        let mut stored = 0;
        for (position, comp) in comps.iter().enumerate() {
            if let Some(found) = group_of.get(&Rc::as_ptr(comp)) {
                match found {
                    Some(group) => groups[*group].push(position),
                    None => open.push(position),
                }
                continue;
            }
            let names = match comp.closure(room - stored) {
                Closure::Names(names) => names,
                Closure::Open => {
                    group_of.insert(Rc::as_ptr(comp), None);
                    open.push(position);
                    continue;
                }
                Closure::TooMany => return GlobIndex::Few(comps),
            };
            let group = groups.len();
            group_of.insert(Rc::as_ptr(comp), Some(group));
            groups.push(vec![position]);
            stored += names.len();
            for name in names {
                by_name.entry(name).or_default().push(group);
            }
        }
        self.index_room.set(room - stored);
        #[cfg(test)]
        self.index_entries.set(self.index_entries.get() + stored);
        GlobIndex::Many {
            by_name,
            groups,
            open,
        }
    }

    /// The globs of the module a glob target names, with each target once.
    pub(super) fn glob_successors(&self, target: &[String]) -> &[Vec<String>] {
        let key = target.join("::");
        if self.is_opaque(&key) {
            return &[];
        }
        self.globs.get(&key).map_or(&[][..], Vec::as_slice)
    }

    /// Whether nothing can be said about what the glob target `target`
    /// provides: it is no real path, its own text or the text of a path
    /// below it is ambiguous, or a module on the way to it imports or globs.
    pub(super) fn is_unknown(&self, target: &[String]) -> bool {
        let key = target.join("::");
        target.is_empty()
            || is_ambiguous(&key)
            || self
                .follows()
                .ambiguous
                .iter()
                .any(|path| path.starts_with(&key))
            || self.leads_anywhere(target)
    }

    /// The component of globs that the target `target` is in. The graph
    /// below the target is split into components once (Tarjan's algorithm,
    /// iterative), and each component is kept for every target in it.
    pub(super) fn provided(&self, target: &[String]) -> Rc<Comp> {
        if let Some(found) = self.provided.borrow().get(target) {
            return Rc::clone(found);
        }
        struct Node {
            path: Vec<String>,
            next: usize,
            index: usize,
            low: usize,
            on_stack: bool,
        }
        #[derive(Default)]
        struct Walk {
            nodes: Vec<Node>,
            ids: HashMap<Vec<String>, usize>,
            stack: Vec<usize>,
            calls: Vec<usize>,
        }
        impl Walk {
            fn enter(&mut self, path: &[String]) {
                let id = self.nodes.len();
                self.nodes.push(Node {
                    path: path.to_vec(),
                    next: 0,
                    index: id,
                    low: id,
                    on_stack: true,
                });
                self.ids.insert(path.to_vec(), id);
                self.stack.push(id);
                self.calls.push(id);
            }
        }
        let mut walk = Walk::default();
        walk.enter(target);
        while let Some(&v) = walk.calls.last() {
            let successors = self.glob_successors(&walk.nodes[v].path);
            if let Some(w_path) = successors.get(walk.nodes[v].next) {
                walk.nodes[v].next += 1;
                if self.provided.borrow().contains_key(w_path.as_slice()) {
                    continue;
                }
                match walk.ids.get(w_path.as_slice()).copied() {
                    Some(w) if walk.nodes[w].on_stack => {
                        walk.nodes[v].low = walk.nodes[v].low.min(walk.nodes[w].index);
                    }
                    Some(_) => {}
                    None => walk.enter(w_path),
                }
                continue;
            }
            walk.calls.pop();
            if let Some(&parent) = walk.calls.last() {
                walk.nodes[parent].low = walk.nodes[parent].low.min(walk.nodes[v].low);
            }
            if walk.nodes[v].low != walk.nodes[v].index {
                continue;
            }
            let mut members: Vec<usize> = Vec::new();
            while let Some(m) = walk.stack.pop() {
                walk.nodes[m].on_stack = false;
                members.push(m);
                if m == v {
                    break;
                }
            }
            let paths: HashSet<&[String]> = members
                .iter()
                .map(|&m| walk.nodes[m].path.as_slice())
                .collect();
            self.finish_component(&paths);
        }
        Rc::clone(&self.provided.borrow()[target])
    }

    /// Record the component of globs that is made of the targets `members`,
    /// which lead to components that are recorded already.
    pub(super) fn finish_component(&self, members: &HashSet<&[String]>) {
        let follows = self.follows();
        let mut own: HashSet<String> = HashSet::new();
        let mut open = false;
        let mut links: Vec<Rc<Comp>> = Vec::new();
        let mut linked: HashSet<*const Comp> = HashSet::new();
        for path in members {
            if let Some(next) = follows.next.get(&path.join("::")) {
                own.extend(next.iter().cloned());
            }
            open |= self.is_unknown(path);
            for successor in self.glob_successors(path) {
                if members.contains(successor.as_slice()) {
                    continue;
                }
                let comp = Rc::clone(&self.provided.borrow()[successor.as_slice()]);
                if linked.insert(Rc::as_ptr(&comp)) {
                    links.push(comp);
                }
            }
        }
        let mut comp = Comp {
            own,
            open,
            links,
            all: None,
        };
        if !comp.open && comp.links.len() > 1 {
            // The union holds the component's own names too, and nothing
            // follows the links of a component that holds it.
            match comp.closure(self.index_room.get()) {
                Closure::Names(all) => {
                    self.index_room.set(self.index_room.get() - all.len());
                    comp.all = Some(all);
                }
                Closure::Open | Closure::TooMany => comp.open = true,
            }
            comp.own.clear();
            comp.links.clear();
        } else if comp.open {
            comp.own.clear();
            comp.links.clear();
        }
        #[cfg(test)]
        self.index_entries.set(
            self.index_entries.get() + comp.own.len() + comp.all.as_ref().map_or(0, |a| a.len()),
        );
        let comp = Rc::new(comp);
        let mut memo = self.provided.borrow_mut();
        for path in members {
            memo.insert(path.to_vec(), Rc::clone(&comp));
        }
    }

    /// The positions, ascending, of the glob targets of `module` that can
    /// resolve a path that starts with `first`: every other target gives
    /// nothing, so the search skips it.
    pub(super) fn glob_positions(
        &self,
        module: &str,
        first: &str,
        globs: &[Vec<String>],
    ) -> Vec<usize> {
        #[cfg(test)]
        if self.all_globs.get() {
            return (0..globs.len()).collect();
        }
        let cached = self.glob_index.borrow().get(module).cloned();
        let index = cached.unwrap_or_else(|| {
            let built = Rc::new(self.build_glob_index(globs));
            self.glob_index
                .borrow_mut()
                .insert(module.to_string(), Rc::clone(&built));
            built
        });
        // A name with a colon in it cannot be told from a path.
        if first.contains(':') {
            return (0..globs.len()).collect();
        }
        let (by_name, groups, open) = match &*index {
            GlobIndex::Few(comps) => {
                return comps
                    .iter()
                    .enumerate()
                    .filter(|(_, comp)| comp.provides(first))
                    .map(|(position, _)| position)
                    .collect();
            }
            GlobIndex::Many {
                by_name,
                groups,
                open,
            } => (by_name, groups, open),
        };
        let mut positions: Vec<usize> = open.clone();
        for &group in by_name.get(first).map_or(&[][..], Vec::as_slice) {
            positions.extend(&groups[group]);
        }
        positions.sort_unstable();
        positions
    }
}
