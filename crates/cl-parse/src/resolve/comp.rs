//! The components of the graph of glob targets, and the index of a barrel.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::MAX_REEXPORT_DEPTH;

/// The segments that follow each prefix of the paths the resolver knows, and
/// the paths whose text cannot be told from other paths (a colon at an end
/// of a segment).
pub(super) struct Follows {
    pub(super) next: HashMap<String, HashSet<String>>,
    pub(super) ambiguous: Vec<String>,
}

/// A name is searched for this many globs away from a target at most: a
/// search goes no deeper than [`MAX_REEXPORT_DEPTH`].
const GLOB_HOPS: usize = MAX_REEXPORT_DEPTH;

/// A strongly connected component of the graph of glob targets (a target
/// leads to the targets its module globs). What a component provides is its
/// own first segments and what the components it leads to provide, up to
/// [`GLOB_HOPS`] away. A component with one link holds that link and no copy
/// of its names, so a chain of targets costs a little for each; one with
/// several links holds the union, which is then shared by every target that
/// leads to it.
pub(super) struct Comp {
    /// The first segments that follow the targets of the component.
    pub(super) own: HashSet<String>,
    /// A target of the component, or one close to it, may provide any name.
    pub(super) open: bool,
    /// The components it leads to.
    pub(super) links: Vec<Rc<Comp>>,
    /// Everything provided within [`GLOB_HOPS`], for a component that has
    /// several links.
    pub(super) all: Option<HashSet<String>>,
}

impl Drop for Comp {
    /// A long chain of components is dropped one by one, not by recursion.
    fn drop(&mut self) {
        let mut pending = std::mem::take(&mut self.links);
        while let Some(link) = pending.pop() {
            if let Ok(mut comp) = Rc::try_unwrap(link) {
                pending.append(&mut comp.links);
            }
        }
    }
}

impl Comp {
    pub(super) fn names(&self) -> &HashSet<String> {
        self.all.as_ref().unwrap_or(&self.own)
    }

    /// Visit this component and those it leads to, nearest first, until
    /// `visit` says stop; whether it did.
    pub(super) fn walk(&self, mut visit: impl FnMut(&Comp) -> bool) -> bool {
        let mut seen: HashSet<*const Comp> = HashSet::new();
        seen.insert(self);
        let mut level: Vec<&Comp> = vec![self];
        for _ in 0..=GLOB_HOPS {
            let mut next: Vec<&Comp> = Vec::new();
            for comp in level {
                if visit(comp) {
                    return true;
                }
                if comp.all.is_none() {
                    for link in &comp.links {
                        if seen.insert(Rc::as_ptr(link)) {
                            next.push(link);
                        }
                    }
                }
            }
            level = next;
        }
        false
    }

    /// Whether the component may provide a name that starts with `first`.
    /// A recorded component leads to one component at most unless it holds
    /// the union, so this follows a single line of links.
    pub(super) fn provides(&self, first: &str) -> bool {
        let mut comp = self;
        for _ in 0..=GLOB_HOPS {
            if comp.open || comp.names().contains(first) {
                return true;
            }
            debug_assert!(comp.all.is_some() || comp.links.len() <= 1);
            match comp.links.first() {
                Some(next) if comp.all.is_none() => comp = next,
                _ => return false,
            }
        }
        false
    }

    /// Everything the component provides, when that is at most `room` names.
    pub(super) fn closure(&self, room: usize) -> Closure {
        let mut names: HashSet<String> = HashSet::new();
        let mut open = false;
        let stopped = self.walk(|c| {
            open = c.open;
            if !open {
                names.extend(c.names().iter().cloned());
            }
            open || names.len() > room
        });
        match (stopped, open) {
            (false, _) => Closure::Names(names),
            (true, true) => Closure::Open,
            (true, false) => Closure::TooMany,
        }
    }
}

/// What [`Comp::closure`] found.
pub(super) enum Closure {
    Names(HashSet<String>),
    /// The component may provide any name.
    Open,
    /// More names than there was room for.
    TooMany,
}

/// The glob targets of one module that can provide a name, by position in
/// its list of globs (see [`Resolver::glob_positions`]).
pub(super) enum GlobIndex {
    /// The component of each target, in order.
    Few(Vec<Rc<Comp>>),
    /// A barrel. The targets with the same component are a group.
    Many {
        /// The first segment of a name -> the groups that can provide it.
        by_name: HashMap<String, Vec<usize>>,
        /// The positions of the targets of each group, ascending.
        groups: Vec<Vec<usize>>,
        /// The positions of the targets that may provide any name, ascending.
        open: Vec<usize>,
    },
}
