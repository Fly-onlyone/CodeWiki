//! Graph metrics for a scanned repository.

use std::collections::{HashMap, HashSet};

use cl_core::{Confidence, Edge, EdgeKind, Language, Symbol, SymbolKind};
use cl_graph::{
    Graph, LayoutOptions, betweenness, force_layout, louvain, pagerank,
    strongly_connected_components,
};
use cl_index::NodeMetrics;
use cl_parse::RepoFacts;

/// Edge kinds that express "depends on" between symbols.
pub const DEPENDENCY_KINDS: [EdgeKind; 3] =
    [EdgeKind::Calls, EdgeKind::References, EdgeKind::Implements];

/// Which edges are more than an equal method name.
///
/// A call on a receiver of unknown type is matched to the method of its name
/// ([`Confidence::Low`]). In a large repository half of those matches are
/// wrong when nothing else joins the two places: `flag.load(..)` of an
/// `AtomicBool` is not the `load` of a store. A note must not name such a
/// user, so it takes a match only when the caller's file has a surer edge to
/// the file of the method (it imports, names or calls something there), or
/// when both are methods of one type, whose `impl` blocks are in two files.
pub(crate) struct Joined<'a> {
    symbols: &'a HashMap<&'a str, &'a Symbol>,
    /// Pairs of places ([`place`]) with an edge surer than a bare name.
    places: HashSet<(&'a str, &'a str)>,
}

impl<'a> Joined<'a> {
    pub(crate) fn of(symbols: &'a HashMap<&'a str, &'a Symbol>, edges: &'a [Edge]) -> Self {
        let mut joined = Self {
            symbols,
            places: HashSet::new(),
        };
        for edge in edges.iter().filter(|e| e.confidence > Confidence::Low) {
            if let (Some(from), Some(to)) = (joined.place_of(&edge.src), joined.place_of(&edge.dst))
                && from != to
            {
                joined.places.insert((from, to));
            }
        }
        joined
    }

    /// Whether `edge` says more than that two names are equal.
    pub(crate) fn holds(&self, edge: &'a Edge) -> bool {
        if edge.confidence > Confidence::Low {
            return true;
        }
        let (Some(from), Some(to)) = (self.place_of(&edge.src), self.place_of(&edge.dst)) else {
            return false;
        };
        from == to
            // C and C++ match a name only among what the caller includes.
            || Language::from_path(from).is_c_family()
            || self.places.contains(&(from, to))
            || self
                .type_of(&edge.src)
                .is_some_and(|own| self.type_of(&edge.dst) == Some(own))
    }

    /// The place an edge's end is in: its file, and for Go its package, whose
    /// files name each other's items without an import.
    fn place_of(&self, end: &'a str) -> Option<&'a str> {
        let file = match end.strip_prefix("file:") {
            Some(file) => file,
            None => self.symbols.get(end)?.file.as_str(),
        };
        Some(match file.rsplit_once('/') {
            Some((package, _)) if Language::from_path(file) == Language::Go => package,
            _ => file,
        })
    }

    /// The crate and the name of the type `method` belongs to.
    fn type_of(&self, method: &str) -> Option<(&'a str, &'a str)> {
        let symbol = self.symbols.get(method)?;
        if symbol.kind != SymbolKind::Method {
            return None;
        }
        let (owner, _) = symbol.qualified.rsplit_once("::")?;
        let (krate, _) = owner.split_once("::")?;
        Some((krate, owner.rsplit("::").next()?))
    }
}

/// Sources sampled for betweenness on large graphs.
const BETWEENNESS_PIVOTS: usize = 256;

/// Build the symbol dependency graph.
pub fn dependency_graph(facts: &RepoFacts) -> Graph {
    Graph::from_edges(
        facts.symbols.iter().map(|s| s.qualified.clone()),
        &facts.edges,
        &DEPENDENCY_KINDS,
    )
}

/// Compute every per-node metric and a layout, sorted by node name.
pub fn analyze(facts: &RepoFacts) -> Vec<(String, NodeMetrics)> {
    let graph = dependency_graph(facts);
    let rank = pagerank(&graph, 0.85, 100, 1e-9);
    let between = betweenness(&graph, BETWEENNESS_PIVOTS);
    let scc = strongly_connected_components(&graph);
    let undirected = graph.undirected();
    let community = louvain(&undirected);
    let positions = force_layout(&undirected, LayoutOptions::default());
    graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, name)| {
            (
                name.clone(),
                NodeMetrics {
                    pagerank: rank[i],
                    betweenness: between[i],
                    scc: scc[i],
                    community: community[i],
                    x: positions[i][0],
                    y: positions[i][1],
                },
            )
        })
        .collect()
}

pub fn metrics_map(metrics: &[(String, NodeMetrics)]) -> HashMap<&str, &NodeMetrics> {
    metrics.iter().map(|(k, v)| (k.as_str(), v)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cl_core::Visibility;

    fn symbol(qualified: &str, kind: SymbolKind, file: &str) -> Symbol {
        Symbol {
            qualified: qualified.into(),
            name: qualified.rsplit("::").next().unwrap().into(),
            kind,
            visibility: Visibility::Public,
            file: file.into(),
            start_line: 1,
            end_line: 1,
            signature: String::new(),
            doc: String::new(),
            parent: None,
            attrs: Vec::new(),
        }
    }

    fn edge(src: &str, dst: &str, kind: EdgeKind, confidence: Confidence) -> Edge {
        Edge {
            src: src.into(),
            dst: dst.into(),
            kind,
            confidence,
            site: 0,
        }
    }

    #[test]
    fn an_equal_name_joins_two_places_only_with_a_surer_edge() {
        let method = SymbolKind::Method;
        let symbols = [
            symbol("ui::list::List::load", method, "ui/src/list.rs"),
            symbol("ui::list::Row::load", method, "ui/src/list.rs"),
            symbol("ui::keys::List::up", method, "ui/src/keys.rs"),
            symbol("app::home::Home::open", method, "app/src/home.rs"),
            symbol("app::flag::Flag::check", method, "app/src/flag.rs"),
            symbol("app::flag::List::check", method, "app/src/flag.rs"),
            symbol("srv::run", SymbolKind::Function, "srv/run.go"),
            symbol("srv::db::Store::Load", method, "srv/db/store.go"),
            symbol("net::send", SymbolKind::Function, "net/send.cpp"),
            symbol("net::Socket::pump", method, "net/socket.cpp"),
        ];
        let by_name: HashMap<&str, &Symbol> =
            symbols.iter().map(|s| (s.qualified.as_str(), s)).collect();
        let low = |src: &str, dst: &str| edge(src, dst, EdgeKind::Calls, Confidence::Low);
        let edges = [
            edge(
                "file:app/src/home.rs",
                "file:ui/src/list.rs",
                EdgeKind::Imports,
                Confidence::High,
            ),
            // The import of a Go package leads to one of its files.
            edge(
                "file:srv/run.go",
                "file:srv/db/open.go",
                EdgeKind::Imports,
                Confidence::High,
            ),
            low("app::flag::Flag::check", "ui::list::List::load"),
        ];
        let joined = Joined::of(&by_name, &edges);
        for (src, dst, holds) in [
            // The file imports something of the other.
            ("app::home::Home::open", "ui::list::List::load", true),
            // Nothing but the name, which is no proof of itself.
            ("app::flag::Flag::check", "ui::list::List::load", false),
            // Two `impl` blocks of one type; a namesake in another crate is
            // another type.
            ("ui::keys::List::up", "ui::list::List::load", true),
            ("app::flag::List::check", "ui::list::List::load", false),
            ("ui::keys::List::up", "ui::list::Row::load", false),
            // One file.
            ("ui::list::Row::load", "ui::list::List::load", true),
            ("srv::run", "srv::db::Store::Load", true),
            ("net::send", "net::Socket::pump", true),
        ] {
            assert_eq!(joined.holds(&low(src, dst)), holds, "{src} -> {dst}");
        }
        let sure = edge(
            "app::flag::Flag::check",
            "ui::list::List::load",
            EdgeKind::Calls,
            Confidence::Medium,
        );
        assert!(joined.holds(&sure));
    }
}
