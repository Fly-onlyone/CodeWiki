use super::*;
use crate::rust::UseImport;
use std::path::Path;

mod growth;

fn symbol(qualified: &str, kind: SymbolKind, file: &str) -> Symbol {
    Symbol {
        qualified: qualified.to_string(),
        name: qualified.rsplit("::").next().unwrap().to_string(),
        kind,
        visibility: Visibility::Public,
        file: file.to_string(),
        start_line: 1,
        end_line: 1,
        signature: String::new(),
        doc: String::new(),
        parent: None,
        attrs: Vec::new(),
    }
}

fn path(text: &str) -> Vec<String> {
    text.split("::").map(str::to_string).collect()
}

/// Symbols and `use` lines to build a resolver from.
#[derive(Default)]
struct World {
    symbols: Vec<Symbol>,
    uses: Vec<UseImport>,
}

impl World {
    /// A module with a function for each of `names`.
    fn module(&mut self, qualified: &str, names: &[&str]) {
        self.symbols
            .push(symbol(qualified, SymbolKind::Module, "lib/x.ts"));
        for name in names {
            self.symbols.push(symbol(
                &format!("{qualified}::{name}"),
                SymbolKind::Function,
                "lib/x.ts",
            ));
        }
    }

    fn use_line(&mut self, scope: &str, target: &str, alias: &str, glob: bool) {
        self.uses.push(UseImport {
            scope: scope.to_string(),
            path: path(target),
            alias: alias.to_string(),
            glob,
            public: true,
            external: String::new(),
        });
    }

    fn glob(&mut self, scope: &str, target: &str) {
        self.use_line(scope, target, "", true);
    }

    fn import(&mut self, scope: &str, alias: &str, target: &str) {
        self.use_line(scope, target, alias, false);
    }

    fn resolver(&self) -> Resolver<'_> {
        let files = vec![(
            "lib/x.ts".to_string(),
            ParsedFile {
                uses: self.uses.clone(),
                ..ParsedFile::default()
            },
        )];
        Resolver::new(&self.symbols, &files, ["lib"])
    }
}

/// What `lookup`, `lookup_from` and `resolve_abs` answer with every glob
/// target visited and with the index, for each name written in each
/// module; the answers must be the same. Returns how many lookups found
/// a symbol.
fn assert_same_answers(world: &World, extra: &[&str]) -> usize {
    let r = world.resolver();
    let mut modules: BTreeSet<String> = world.uses.iter().map(|u| u.scope.clone()).collect();
    // An extra with `::` is a path to try; any other is a name.
    let mut names: BTreeSet<String> = extra
        .iter()
        .filter(|s| !s.contains("::"))
        .map(|s| s.to_string())
        .collect();
    names.insert("nothing_is_named_this".to_string());
    for s in &world.symbols {
        names.insert(s.name.clone());
        if let Some((module, _)) = s.qualified.rsplit_once("::") {
            modules.insert(module.to_string());
        }
    }
    let both = |ask: &dyn Fn(&Resolver<'_>) -> Option<String>| {
        r.all_globs.set(true);
        let all = ask(&r);
        r.all_globs.set(false);
        let indexed = ask(&r);
        (all, indexed)
    };
    let mut found = 0;
    let mut paths: Vec<Vec<String>> = names.iter().map(|n| vec![n.clone()]).collect();
    paths.extend(world.symbols.iter().map(|s| path(&s.qualified)));
    paths.extend(world.uses.iter().map(|u| u.path.clone()));
    paths.extend(extra.iter().filter(|s| s.contains("::")).map(|s| path(s)));
    for module in &modules {
        for p in &paths {
            let (all, indexed) = both(&|r| r.lookup(p, module, None).map(|s| s.qualified.clone()));
            assert_eq!(all, indexed, "lookup of {p:?} in {module}");
            found += usize::from(all.is_some());
            let (all, indexed) = both(&|r| {
                r.lookup_from(p, module, None, &format!("{module}::inner"))
                    .map(|s| s.qualified.clone())
            });
            assert_eq!(all, indexed, "lookup_from of {p:?} in {module}");
        }
        for name in &names {
            let mut segs = path(module);
            segs.push(name.clone());
            let (all, indexed) = both(&|r| r.resolve_abs(&segs, 0).map(|s| s.qualified.clone()));
            assert_eq!(all, indexed, "resolve_abs of {segs:?}");
        }
    }
    found
}

fn found(world: &World, module: &str, name: &str) -> Option<String> {
    let r = world.resolver();
    r.lookup(&[name.to_string()], module, None)
        .map(|s| s.qualified.clone())
}

#[test]
fn one_barrel_gives_the_same_answers() {
    let mut w = World::default();
    w.module("lib::index", &[]);
    for m in ["a", "b", "c"] {
        w.module(&format!("lib::{m}"), &[&format!("f{m}"), "shared"]);
        w.glob("lib::index", &format!("lib::{m}"));
    }
    w.module("lib::app", &[]);
    w.import("lib::app", "fb", "lib::index::fb");
    w.import("lib::app", "shared", "lib::index::shared");
    assert!(assert_same_answers(&w, &[]) > 10);
    assert_eq!(found(&w, "lib::app", "fb").as_deref(), Some("lib::b::fb"));
    // The first target by position that defines the name wins.
    assert_eq!(
        found(&w, "lib::app", "shared").as_deref(),
        Some("lib::a::shared")
    );
}

#[test]
fn a_barrel_of_barrels_gives_the_same_answers() {
    let mut w = World::default();
    w.module("lib::index", &[]);
    for d in 0..3 {
        w.module(&format!("lib::d{d}::index"), &[]);
        w.glob("lib::index", &format!("lib::d{d}::index"));
        for m in 0..3 {
            let module = format!("lib::d{d}::m{m}");
            w.module(&module, &[&format!("f{d}{m}")]);
            w.glob(&format!("lib::d{d}::index"), &module);
        }
    }
    w.module("lib::app", &[]);
    w.import("lib::app", "f21", "lib::index::f21");
    w.import("lib::app", "f00", "lib::index::f00");
    assert!(assert_same_answers(&w, &[]) > 10);
    assert_eq!(
        found(&w, "lib::app", "f21").as_deref(),
        Some("lib::d2::m1::f21")
    );
}

#[test]
fn a_target_that_only_imports_the_name_provides_it() {
    let mut w = World::default();
    w.module("lib::index", &[]);
    w.module("lib::z", &["other"]);
    w.module("lib::a", &[]);
    w.module("lib::c", &["shared"]);
    w.import("lib::a", "shared", "lib::c::shared");
    w.glob("lib::index", "lib::z");
    w.glob("lib::index", "lib::a");
    w.module("lib::app", &[]);
    w.import("lib::app", "shared", "lib::index::shared");
    assert!(assert_same_answers(&w, &[]) > 5);
    assert_eq!(
        found(&w, "lib::app", "shared").as_deref(),
        Some("lib::c::shared")
    );
}

#[test]
fn barrels_in_a_cycle_give_the_same_answers() {
    let mut w = World::default();
    w.module("lib::p", &[]);
    w.module("lib::q", &["fq"]);
    w.module("lib::r", &["deep"]);
    w.glob("lib::p", "lib::q");
    w.glob("lib::q", "lib::p");
    w.glob("lib::q", "lib::r");
    w.module("lib::app", &[]);
    w.import("lib::app", "deep", "lib::p::deep");
    w.import("lib::app", "missing", "lib::p::missing");
    assert!(assert_same_answers(&w, &["missing"]) > 5);
    assert_eq!(
        found(&w, "lib::app", "deep").as_deref(),
        Some("lib::r::deep")
    );
    assert_eq!(found(&w, "lib::app", "missing"), None);
}

/// A chain of barrels, each a glob of the next, ending in a module that
/// defines `deep`.
fn chain(barrels: usize) -> World {
    let mut w = World::default();
    for i in 0..barrels {
        w.module(&format!("lib::b{i}"), &[]);
        let next = if i + 1 < barrels {
            format!("lib::b{}", i + 1)
        } else {
            "lib::end".to_string()
        };
        w.glob(&format!("lib::b{i}"), &next);
    }
    w.module("lib::end", &["deep"]);
    w.module("lib::app", &[]);
    w.import("lib::app", "deep", "lib::b0::deep");
    w
}

#[test]
fn a_chain_of_barrels_stops_at_the_depth_limit() {
    let near = chain(MAX_REEXPORT_DEPTH - 1);
    assert!(assert_same_answers(&near, &[]) > 5);
    assert_eq!(
        found(&near, "lib::app", "deep").as_deref(),
        Some("lib::end::deep")
    );
    let far = chain(MAX_REEXPORT_DEPTH + 3);
    assert_same_answers(&far, &[]);
    assert_eq!(found(&far, "lib::app", "deep"), None);
}

#[test]
fn rust_glob_imports_and_re_exports_give_the_same_answers() {
    let mut w = World::default();
    w.module("lib::a", &["f", "g"]);
    w.module("lib::b", &["h"]);
    w.module("lib::m", &["local"]);
    w.module("lib::api", &[]);
    w.glob("lib::m", "lib::a");
    w.glob("lib::m", "lib::b");
    w.glob("lib::api", "lib::m");
    w.module("lib::user", &[]);
    w.glob("lib::user", "lib::api");
    assert!(assert_same_answers(&w, &[]) > 10);
    assert_eq!(found(&w, "lib::user", "h").as_deref(), Some("lib::b::h"));
    assert_eq!(found(&w, "lib::m", "g").as_deref(), Some("lib::a::g"));
    assert_eq!(
        found(&w, "lib::m", "local").as_deref(),
        Some("lib::m::local")
    );
}

#[test]
fn a_name_the_module_defines_beats_its_globs() {
    let mut w = World::default();
    w.module("lib::a", &["f"]);
    w.module("lib::m", &["f"]);
    w.glob("lib::m", "lib::a");
    assert!(assert_same_answers(&w, &[]) > 2);
    assert_eq!(found(&w, "lib::m", "f").as_deref(), Some("lib::m::f"));
}

#[test]
fn a_target_behind_an_import_of_a_parent_gives_the_same_answers() {
    let mut w = World::default();
    w.module("lib::real::inner", &["x"]);
    w.module("lib::index", &[]);
    // `lib::pkg` names `lib::real`, so the target is `lib::real::inner`.
    w.import("lib", "pkg", "lib::real");
    w.glob("lib::index", "lib::pkg::inner");
    w.module("lib::other", &["y"]);
    w.glob("lib::index", "lib::other");
    assert!(assert_same_answers(&w, &[]) > 3);
    assert_eq!(
        found(&w, "lib::index", "x").as_deref(),
        Some("lib::real::inner::x")
    );
}

#[test]
fn a_target_behind_a_glob_of_a_parent_gives_the_same_answers() {
    let mut w = World::default();
    w.module("lib::real::inner", &["x"]);
    w.module("lib::index", &[]);
    w.glob("lib", "lib::real");
    w.glob("lib::index", "lib::inner");
    assert!(assert_same_answers(&w, &[]) > 2);
    assert_eq!(
        found(&w, "lib::index", "x").as_deref(),
        Some("lib::real::inner::x")
    );
}

#[test]
fn a_name_reached_through_a_submodule_of_a_target_gives_the_same_answers() {
    let mut w = World::default();
    w.module("lib::index", &[]);
    w.module("lib::real", &["x"]);
    w.module("lib::real2", &["y"]);
    w.module("lib::t::sub", &[]);
    w.module("lib::t::sub2", &[]);
    // An import and a glob inside a submodule of the target `lib::t`.
    w.import("lib::t::sub", "x", "lib::real::x");
    w.glob("lib::t::sub2", "lib::real2");
    w.glob("lib::index", "lib::other");
    w.glob("lib::index", "lib::t");
    w.module("lib::other", &["z"]);
    let extra = ["sub::x", "sub2::y", "sub", "sub2"];
    assert!(assert_same_answers(&w, &extra) > 3);
    let r = w.resolver();
    let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let hit = r.lookup(&path(&["sub", "x"]), "lib::index", None);
    assert_eq!(hit.map(|s| s.qualified.as_str()), Some("lib::real::x"));
    let hit = r.lookup(&path(&["sub2", "y"]), "lib::index", None);
    assert_eq!(hit.map(|s| s.qualified.as_str()), Some("lib::real2::y"));
}

#[test]
fn an_opaque_go_or_kotlin_target_gives_the_same_answers() {
    for file in ["lib/x.go", "lib/x.kt"] {
        let mut w = World::default();
        w.module("lib::index", &[]);
        w.symbols.push(symbol("lib::pkg", SymbolKind::Module, file));
        w.symbols
            .push(symbol("lib::pkg::own", SymbolKind::Function, file));
        w.module("lib::real", &["x", "y"]);
        // Nothing is followed through the package.
        w.import("lib::pkg", "x", "lib::real::x");
        w.glob("lib::pkg", "lib::real");
        w.glob("lib::index", "lib::pkg");
        w.glob("lib::index", "lib::real");
        assert!(assert_same_answers(&w, &[]) > 3);
        let r = w.resolver();
        let at = |name: &str| {
            r.lookup(&[name.to_string()], "lib::index", None)
                .map(|s| s.qualified.clone())
        };
        assert_eq!(at("own").as_deref(), Some("lib::pkg::own"));
        assert_eq!(at("y").as_deref(), Some("lib::real::y"));
    }
}

#[test]
fn a_module_with_many_targets_gives_the_same_answers() {
    let mut w = World::default();
    w.module("lib::index", &[]);
    w.module("lib::app", &[]);
    for i in 0..FEW_GLOBS + 6 {
        let m = format!("lib::m{i}");
        w.module(&m, &[&format!("f{i}"), "shared"]);
        w.glob("lib::index", &m);
        w.import("lib::app", &format!("f{i}"), &format!("lib::index::f{i}"));
    }
    // A target that only imports, one behind an alias of a parent, one
    // that globs back (a cycle), and one that leads to a folder barrel.
    w.module("lib::imp", &[]);
    w.import("lib::imp", "viaimp", "lib::m3::f3");
    w.glob("lib::index", "lib::imp");
    w.import("lib", "pkg", "lib::real");
    w.module("lib::real::inner", &["deep"]);
    w.glob("lib::index", "lib::pkg::inner");
    w.glob("lib::m5", "lib::index");
    w.module("lib::folder", &[]);
    w.module("lib::folder::leaf", &["leafy"]);
    w.glob("lib::folder", "lib::folder::leaf");
    w.glob("lib::index", "lib::folder");
    w.import("lib::app", "shared", "lib::index::shared");
    w.import("lib::app", "viaimp", "lib::index::viaimp");
    w.import("lib::app", "deep", "lib::index::deep");
    w.import("lib::app", "leafy", "lib::index::leafy");
    assert!(assert_same_answers(&w, &["missing"]) > 20);
    for (name, wanted) in [
        ("shared", "lib::m0::shared"),
        ("viaimp", "lib::m3::f3"),
        ("deep", "lib::real::inner::deep"),
        ("leafy", "lib::folder::leaf::leafy"),
    ] {
        assert_eq!(found(&w, "lib::app", name).as_deref(), Some(wanted));
    }
    assert!(index_is_many(&w, "lib::index", "shared"));
}

/// Whether the index of `module`'s glob targets is the one by name, once
/// `name` was looked up in it.
fn index_is_many(world: &World, module: &str, name: &str) -> bool {
    let r = world.resolver();
    r.lookup(&[name.to_string()], module, None);
    matches!(
        r.glob_index.borrow().get(module).map(|index| &**index),
        Some(GlobIndex::Many { .. })
    )
}

/// Run `f` with room for `room` names in each resolver it makes.
fn with_index_room<T>(room: usize, f: impl FnOnce() -> T) -> T {
    INDEX_ROOM.with(|r| r.set(Some(room)));
    let out = f();
    INDEX_ROOM.with(|r| r.set(None));
    out
}

/// A barrel of more than a few modules, two names each, and a module
/// that imports one name of each through it.
fn plain_barrel() -> World {
    let mut w = World::default();
    w.module("lib::index", &[]);
    w.module("lib::app", &[]);
    for i in 0..FEW_GLOBS + 6 {
        let m = format!("lib::m{i}");
        w.module(&m, &[&format!("f{i}"), &format!("g{i}")]);
        w.glob("lib::index", &m);
        w.import("lib::app", &format!("f{i}"), &format!("lib::index::f{i}"));
    }
    w
}

#[test]
fn a_barrel_with_no_room_for_its_names_tests_each_target_and_answers_the_same() {
    let w = plain_barrel();
    assert!(index_is_many(&w, "lib::index", "f1"));
    with_index_room(FEW_GLOBS, || {
        assert!(!index_is_many(&w, "lib::index", "f1"));
        assert!(assert_same_answers(&w, &["missing"]) > FEW_GLOBS);
        let r = w.resolver();
        r.glob_steps.set(0);
        assert!(r.lookup(&["g3".to_string()], "lib::index", None).is_some());
        assert_eq!(r.glob_steps.get(), 1, "only the target that has the name");
        assert_eq!(r.index_room.get(), FEW_GLOBS, "nothing was stored");
    });
}

#[test]
fn a_union_with_no_room_for_its_names_may_provide_any_name_and_answers_the_same() {
    let mut w = World::default();
    add_chain(&mut w, "c", 9);
    w.module("lib::top", &["topn"]);
    w.module("lib::left", &["leftn"]);
    w.module("lib::right", &["rightn"]);
    w.glob("lib::top", "lib::left");
    w.glob("lib::top", "lib::right");
    w.glob("lib::left", "lib::c0");
    w.glob("lib::right", "lib::c0");
    w.module("lib::app", &[]);
    w.glob("lib::app", "lib::top");
    let mut names = chain_names("c", 9);
    names.extend(["topn", "leftn", "rightn", "missing"].map(String::from));
    let with_room = answers_in_both_modes(&w, "lib::app", &names);
    with_index_room(2, || {
        assert_same_answers(&w, &[]);
        assert_eq!(answers_in_both_modes(&w, "lib::app", &names), with_room);
        let r = w.resolver();
        r.glob_steps.set(0);
        assert!(
            r.lookup(&["missing".to_string()], "lib::app", None)
                .is_none()
        );
        assert!(r.glob_steps.get() > 0, "an open target is visited");
        assert_eq!(r.index_room.get(), 2, "nothing was stored");
    });
    let r = w.resolver();
    r.glob_steps.set(0);
    assert!(
        r.lookup(&["missing".to_string()], "lib::app", None)
            .is_none()
    );
    assert_eq!(r.glob_steps.get(), 0, "with room, no target is visited");
}

#[test]
fn a_segment_with_a_colon_keeps_its_answers() {
    let mut w = World::default();
    w.module("lib::index", &[]);
    w.module("lib::a:", &["f"]);
    w.module("lib::b", &["g"]);
    w.glob("lib::index", "lib::a:");
    w.glob("lib::index", "lib::b");
    assert_same_answers(&w, &["f", "g"]);
    assert_eq!(found(&w, "lib::index", "g").as_deref(), Some("lib::b::g"));
}

#[test]
fn a_namespace_that_is_opaque_keeps_its_answers() {
    let mut w = World::default();
    w.symbols
        .push(symbol("lib::ns", SymbolKind::Module, "lib/x.cs"));
    w.symbols
        .push(symbol("lib::ns::T", SymbolKind::Class, "lib/x.cs"));
    w.module("lib::index", &[]);
    w.glob("lib::index", "lib::ns");
    w.glob("lib::ns", "lib::index");
    assert_same_answers(&w, &["T"]);
}

/// The glob targets visited by `lookup` of each `(module, name)`.
fn steps(r: &Resolver<'_>, asks: impl IntoIterator<Item = (String, String)>) -> usize {
    r.glob_steps.set(0);
    for (module, name) in asks {
        r.lookup(&[name], &module, None);
    }
    r.glob_steps.get()
}

/// `modules` modules, each importing the name of the next from the barrel
/// `lib::index`, which globs all of them. With `folders`, the barrel
/// globs a barrel for each folder of 100 modules instead.
fn barrel_world(modules: usize, folders: bool, imports: bool) -> World {
    let mut w = World::default();
    w.module("lib::index", &[]);
    for i in 0..modules {
        let module = module_of(i, folders);
        if folders && i % 100 == 0 {
            let barrel = format!("lib::d{}::index", i / 100);
            w.module(&barrel, &[]);
            w.glob("lib::index", &barrel);
        }
        w.module(&module, &[&format!("f{i}")]);
        if folders {
            w.glob(&format!("lib::d{}::index", i / 100), &module);
        } else {
            w.glob("lib::index", &module);
        }
        if imports {
            let next = (i + 1) % modules;
            w.import(
                &module,
                &format!("f{next}"),
                &format!("lib::index::f{next}"),
            );
        }
    }
    w
}

const BIG: usize = 20_000;

fn module_of(i: usize, folders: bool) -> String {
    if folders {
        format!("lib::d{}::m{i}", i / 100)
    } else {
        format!("lib::m{i}")
    }
}

#[test]
fn names_read_through_a_barrel_cost_a_few_steps_each() {
    for folders in [false, true] {
        let w = barrel_world(BIG, folders, true);
        let r = w.resolver();
        let asks = (0..BIG).map(|i| (module_of(i, folders), format!("f{}", (i + 1) % BIG)));
        let steps = steps(&r, asks.clone());
        assert!(steps <= 10 * BIG, "{steps} steps, folders: {folders}");
        // Every name is found.
        for (module, name) in asks.step_by(997) {
            assert!(r.lookup(&[name], &module, None).is_some());
        }
    }
}

#[test]
fn the_lines_of_a_barrel_nobody_imports_cost_a_few_steps_each() {
    for folders in [false, true] {
        let w = barrel_world(BIG, folders, false);
        let r = w.resolver();
        r.glob_steps.set(0);
        let mut hits = 0;
        for u in w.uses.iter().filter(|u| u.scope.ends_with("index")) {
            hits += usize::from(r.lookup(&u.path, &u.scope, None).is_some());
        }
        assert_eq!(hits, BIG + if folders { BIG / 100 } else { 0 });
        let steps = r.glob_steps.get();
        assert!(steps <= 10 * BIG, "{steps} steps, folders: {folders}");
    }
}

#[test]
fn modules_that_glob_one_prelude_store_each_name_a_few_times() {
    let modules = 2_000;
    let mut w = World::default();
    w.module("lib::prelude", &[]);
    for i in 0..modules {
        let child = format!("lib::a{i}");
        w.module(
            &child,
            &[&format!("f{i}"), &format!("g{i}"), &format!("h{i}")],
        );
        w.glob("lib::prelude", &child);
        let user = format!("lib::m{i}");
        w.module(&user, &[]);
        w.glob(&user, "lib::prelude");
    }
    let r = w.resolver();
    r.glob_steps.set(0);
    for i in 0..modules {
        let name = format!("g{}", (i + 1) % modules);
        let hit = r.lookup(&[name], &format!("lib::m{i}"), None);
        assert!(hit.is_some());
    }
    let symbols = 3 * modules;
    let entries = r.index_entries.get();
    assert!(entries <= 4 * (modules + symbols), "{entries} entries");
    let steps = r.glob_steps.get();
    assert!(steps <= 10 * modules, "{steps} steps");
}

#[test]
fn a_package_and_its_submodules_that_glob_each_other_store_each_name_once() {
    let subs = 500;
    let per_sub = 20;
    let mut w = World::default();
    w.module("lib::pkg", &[]);
    w.module("lib::app", &[]);
    w.glob("lib::app", "lib::pkg");
    for i in 0..subs {
        let sub = format!("lib::pkg::s{i}");
        let names: Vec<String> = (0..per_sub).map(|k| format!("n{i}_{k}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        w.module(&sub, &names);
        w.glob("lib::pkg", &sub);
        w.glob(&sub, "lib::pkg");
    }
    let r = w.resolver();
    r.glob_steps.set(0);
    // A name of one of the first submodules: the search goes through the
    // cycle, as the full search does, and ends at the first target
    // that defines the name.
    for i in 0..3 {
        let hit = r.lookup(&[format!("n{i}_7")], "lib::app", None);
        assert_eq!(
            hit.map(|s| s.qualified.clone()),
            Some(format!("lib::pkg::s{i}::n{i}_7"))
        );
    }
    let names = subs * per_sub;
    let entries = r.index_entries.get();
    assert!(entries <= 4 * (subs + names), "{entries} entries");
    let steps = r.glob_steps.get();
    assert!(steps <= 10 * (subs + names), "{steps} steps");
}

#[test]
fn a_chain_of_globs_costs_a_little_for_each_link() {
    let links = 10_000;
    let mut w = World::default();
    for i in 0..links {
        w.module(&format!("lib::m{i}"), &[&format!("f{i}")]);
        if i + 1 < links {
            w.glob(&format!("lib::m{i}"), &format!("lib::m{}", i + 1));
        }
    }
    let r = w.resolver();
    r.glob_steps.set(0);
    for i in 0..links - 3 {
        let hit = r.lookup(&[format!("f{}", i + 3)], &format!("lib::m{i}"), None);
        assert_eq!(
            hit.map(|s| s.qualified.clone()),
            Some(format!("lib::m{}::f{}", i + 3, i + 3))
        );
    }
    let entries = r.index_entries.get();
    assert!(entries <= 4 * (2 * links), "{entries} entries");
    let steps = r.glob_steps.get();
    assert!(steps <= 10 * links, "{steps} steps");
}

#[test]
fn a_target_that_many_modules_glob_is_stored_once() {
    let modules = 2_000;
    let names: Vec<String> = (0..1_000).map(|k| format!("n{k}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut w = World::default();
    w.module("lib::shared", &names);
    for i in 0..modules {
        w.module(&format!("lib::m{i}"), &[]);
        w.glob(&format!("lib::m{i}"), "lib::shared");
        // Each module globs it twice.
        w.glob(&format!("lib::m{i}"), "lib::shared");
    }
    let r = w.resolver();
    r.glob_steps.set(0);
    for i in 0..modules {
        let hit = r.lookup(&[format!("n{}", i % 1_000)], &format!("lib::m{i}"), None);
        assert!(hit.is_some());
    }
    let entries = r.index_entries.get();
    assert!(entries <= 4 * (modules + names.len()), "{entries} entries");
    let steps = r.glob_steps.get();
    assert!(steps <= modules, "{steps} steps: the copy is not visited");
}

#[test]
fn one_ambiguous_path_leaves_an_unrelated_barrel_indexed() {
    let mut w = barrel_world(2_000, false, true);
    // A symbol whose text cannot be split into segments.
    w.symbols
        .push(symbol("other::a:::b", SymbolKind::Function, "lib/x.ts"));
    let r = w.resolver();
    let asks = (0..2_000).map(|i| (module_of(i, false), format!("f{}", (i + 1) % 2_000)));
    let steps = steps(&r, asks);
    assert!(steps <= 10 * 2_000, "{steps} steps");
}

#[test]
fn cycles_diamonds_and_chains_give_the_same_answers() {
    let mut w = World::default();
    // A package whose submodules glob it back, with more than a few.
    w.module("lib::pkg", &[]);
    for i in 0..9 {
        let sub = format!("lib::s{i}");
        w.module(&sub, &[&format!("n{i}"), "dup"]);
        w.glob("lib::pkg", &sub);
    }
    // Two of them lead back to it and to each other.
    w.glob("lib::s0", "lib::pkg");
    w.glob("lib::s1", "lib::s2");
    w.glob("lib::s2", "lib::s1");
    // A module that globs itself, and a glob that is listed twice.
    w.module("lib::selfish", &["me"]);
    w.glob("lib::selfish", "lib::selfish");
    w.glob("lib::selfish", "lib::pkg");
    w.glob("lib::selfish", "lib::pkg");
    assert!(assert_same_answers(&w, &["missing"]) > 20);
    assert_eq!(
        found(&w, "lib::selfish", "n4").as_deref(),
        Some("lib::s4::n4")
    );
    assert_eq!(
        found(&w, "lib::selfish", "dup").as_deref(),
        Some("lib::s0::dup")
    );
    let mut w = World::default();
    // A diamond.
    w.module("lib::top", &["t"]);
    w.module("lib::left", &["l"]);
    w.module("lib::right", &["r"]);
    w.module("lib::bottom", &["b"]);
    w.glob("lib::top", "lib::left");
    w.glob("lib::top", "lib::right");
    w.glob("lib::left", "lib::bottom");
    w.glob("lib::right", "lib::bottom");
    // A chain that is longer than the search goes.
    for i in 0..9 {
        w.module(&format!("lib::c{i}"), &[&format!("c{i}f")]);
        if i < 8 {
            w.glob(&format!("lib::c{i}"), &format!("lib::c{}", i + 1));
        }
    }
    // A glob of a name that is empty.
    w.glob("lib::top", "");
    assert!(assert_same_answers(&w, &["missing"]) > 20);
    assert_eq!(
        found(&w, "lib::top", "b").as_deref(),
        Some("lib::bottom::b")
    );
    assert_eq!(found(&w, "lib::c0", "c4f").as_deref(), Some("lib::c4::c4f"));
    assert_eq!(found(&w, "lib::c0", "c8f"), None);
}

/// What `lookup` of each of `names` in `module` answers with every glob
/// target visited and with the index; the two must be equal.
fn answers_in_both_modes(world: &World, module: &str, names: &[String]) -> Vec<Option<String>> {
    let r = world.resolver();
    names
        .iter()
        .map(|name| {
            r.all_globs.set(true);
            let all = r
                .lookup(std::slice::from_ref(name), module, None)
                .map(|s| s.qualified.clone());
            r.all_globs.set(false);
            let indexed = r
                .lookup(std::slice::from_ref(name), module, None)
                .map(|s| s.qualified.clone());
            assert_eq!(all, indexed, "{name} in {module}");
            all
        })
        .collect()
}

/// Modules `{prefix}0` to `{prefix}{count - 1}` that glob each other in a
/// row, each with the name `{prefix}{i}n`.
fn add_chain(w: &mut World, prefix: &str, count: usize) {
    for i in 0..count {
        w.module(&format!("lib::{prefix}{i}"), &[&format!("{prefix}{i}n")]);
        if i + 1 < count {
            w.glob(
                &format!("lib::{prefix}{i}"),
                &format!("lib::{prefix}{}", i + 1),
            );
        }
    }
}

fn chain_names(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|i| format!("{prefix}{i}n")).collect()
}

#[test]
fn a_chain_of_single_globs_resolves_to_depth_six_and_no_further() {
    let mut w = World::default();
    add_chain(&mut w, "m", 10);
    w.module("lib::app", &[]);
    w.glob("lib::app", "lib::m0");
    assert_same_answers(&w, &[]);
    let answers = answers_in_both_modes(&w, "lib::app", &chain_names("m", 10));
    // `m0` is searched at depth 0, and the search through `m6` at depth
    // 6 is the last that looks at a symbol: `m6n` resolves, `m7n` not.
    for (i, answer) in answers.iter().enumerate() {
        let wanted = (i <= MAX_REEXPORT_DEPTH).then(|| format!("lib::m{i}::m{i}n"));
        assert_eq!(*answer, wanted, "m{i}n");
    }
}

#[test]
fn a_chain_entered_through_an_alias_gives_the_same_answers() {
    let mut w = World::default();
    add_chain(&mut w, "m", 10);
    w.module("lib::app", &[]);
    // The import hop counts in the same depth, so one glob fewer remains.
    for name in chain_names("m", 10) {
        w.import("lib::app", &name, &format!("lib::m0::{name}"));
    }
    w.module("lib::re", &[]);
    w.import("lib::re", "m0", "lib::m0");
    w.glob("lib::app2", "lib::re");
    w.module("lib::app2", &[]);
    assert_same_answers(&w, &[]);
    let answers = answers_in_both_modes(&w, "lib::app", &chain_names("m", 10));
    let reached: Vec<bool> = answers.iter().map(Option::is_some).collect();
    assert!(reached[0] && reached[MAX_REEXPORT_DEPTH - 1] && !reached[9]);
    // Through a re-export of a module and then the chain.
    let names = chain_names("m", 10);
    let paths: Vec<Vec<String>> = names
        .iter()
        .map(|n| vec!["m0".to_string(), n.clone()])
        .collect();
    let r = w.resolver();
    for p in &paths {
        r.all_globs.set(true);
        let all = r.lookup(p, "lib::app2", None).map(|s| s.qualified.clone());
        r.all_globs.set(false);
        let indexed = r.lookup(p, "lib::app2", None).map(|s| s.qualified.clone());
        assert_eq!(all, indexed, "{p:?}");
    }
}

#[test]
fn a_diamond_on_a_chain_gives_the_same_answers_at_each_depth() {
    let mut w = World::default();
    add_chain(&mut w, "c", 9);
    w.module("lib::top", &["topn"]);
    w.module("lib::left", &["leftn"]);
    w.module("lib::right", &["rightn"]);
    w.glob("lib::top", "lib::left");
    w.glob("lib::top", "lib::right");
    w.glob("lib::left", "lib::c0");
    w.glob("lib::right", "lib::c0");
    w.module("lib::app", &[]);
    w.glob("lib::app", "lib::top");
    assert_same_answers(&w, &[]);
    let mut names = chain_names("c", 9);
    names.extend(["topn", "leftn", "rightn"].map(String::from));
    let answers = answers_in_both_modes(&w, "lib::app", &names);
    // The chain starts two globs below `top`: `c4n` is at depth 6.
    assert!(answers[4].is_some() && answers[5].is_none());
    assert!(answers[9].is_some() && answers[11].is_some());
}

#[test]
fn a_cycle_in_the_middle_of_a_chain_gives_the_same_answers() {
    let mut w = World::default();
    add_chain(&mut w, "m", 10);
    w.glob("lib::m4", "lib::m3");
    w.module("lib::app", &[]);
    w.glob("lib::app", "lib::m0");
    assert_same_answers(&w, &[]);
    let answers = answers_in_both_modes(&w, "lib::app", &chain_names("m", 10));
    assert!(answers[6].is_some() && answers[7].is_none());
    // From inside the cycle too.
    answers_in_both_modes(&w, "lib::m3", &chain_names("m", 10));
    answers_in_both_modes(&w, "lib::m4", &chain_names("m", 10));
}

#[test]
fn a_world_with_folder_barrels_gives_the_same_answers() {
    let w = barrel_world(150, true, true);
    assert!(assert_same_answers(&w, &[]) > 150);
}

fn methods(classes: usize) -> World {
    let mut w = World::default();
    for i in 0..classes {
        w.symbols.push(symbol(
            &format!("lib::c{i}::C{i}::update"),
            SymbolKind::Method,
            "lib/c.ts",
        ));
    }
    w
}

fn is_method(s: &Symbol) -> bool {
    s.kind == SymbolKind::Method
}

#[test]
fn a_method_name_that_repeats_is_scanned_once() {
    let w = methods(BIG);
    let r = w.resolver();
    for _ in 0..BIG {
        let hit = r.by_bare_name(
            "update",
            "lib::caller",
            Language::TypeScript,
            is_method,
            false,
        );
        assert!(hit.is_none());
    }
    assert!(
        r.bare_scanned.get() <= 2 * BIG,
        "{} symbols scanned",
        r.bare_scanned.get()
    );
}

/// A type in each of `modules` Rust modules of one crate, with the method
/// `update`.
fn rust_methods(modules: usize) -> World {
    let mut w = World::default();
    for i in 0..modules {
        w.symbols.push(symbol(
            &format!("lib::c{i}::C{i}::update"),
            SymbolKind::Method,
            "lib/src/c.rs",
        ));
    }
    w
}

#[test]
fn a_rust_method_name_that_every_module_declares_costs_its_own_module_at_each_call() {
    for modules in [1_000, 2_000] {
        let w = rust_methods(modules);
        let r = w.resolver();
        for i in 0..modules {
            let hit = r.by_bare_name(
                "update",
                &format!("lib::c{i}"),
                Language::Rust,
                is_method,
                false,
            );
            let wanted = format!("lib::c{i}::C{i}::update");
            assert_eq!(
                hit.map(|(s, c)| (s.qualified.as_str(), c)),
                Some((wanted.as_str(), Confidence::Low))
            );
        }
        // Every symbol of the name once, then the caller's own at each call;
        // a scan of every symbol at each call is `modules` times that.
        assert!(
            r.bare_scanned.get() <= 3 * modules,
            "{} symbols looked at for {modules} calls",
            r.bare_scanned.get()
        );
    }
}

/// Crates for the Rust symbols of [`bare_name_world`]: `app` may name `lib`,
/// `lib` nothing else, and `other` has no manifest, so it reaches every crate.
fn bare_name_crates() -> Vec<CrateInfo> {
    let info = |name: &str, deps: &[&str]| CrateInfo {
        name: name.to_string(),
        package: name.to_string(),
        dir: name.to_string(),
        description: String::new(),
        deps: deps.iter().map(|d| d.to_string()).collect(),
        code_deps: deps.iter().map(|d| d.to_string()).collect(),
        has_lib: true,
        has_bin: false,
        lib_path: None,
    };
    vec![info("lib", &[]), info("app", &["lib"]), info("dep", &[])]
}

#[test]
fn a_bare_name_gives_the_same_answer_cached_and_scanned() {
    let mut w = World::default();
    // Rust: methods that share a module, a private and a crate-wide one, one
    // in an integration test, one in a crate `app` cannot reach, a function
    // `accept` turns down, and names whose text has extra colons.
    let rust = [
        ("lib::x::X::dup", Visibility::Private, "lib/src/x.rs"),
        ("lib::x::Y::dup", Visibility::Public, "lib/src/x.rs"),
        ("lib::x::Z::solo", Visibility::Crate, "lib/src/x.rs"),
        ("lib::x::Z::mine", Visibility::Private, "lib/src/x.rs"),
        ("app::y::Q::update", Visibility::Private, "app/src/y.rs"),
        ("app::y::Q::mine", Visibility::Public, "app/src/y.rs"),
        ("other::z::W::dup", Visibility::Public, "other/tests/t.rs"),
        ("dep::m::D::update", Visibility::Public, "dep/src/m.rs"),
        ("dep::m::D::far", Visibility::Public, "dep/src/m.rs"),
        ("loner", Visibility::Public, "lib/src/l.rs"),
        ("b:::x::X::dup", Visibility::Public, "b/src/x.rs"),
        ("b:::x::X::odd", Visibility::Private, "b/src/x.rs"),
    ];
    for (qualified, visibility, file) in rust {
        let mut s = symbol(qualified, SymbolKind::Method, file);
        s.visibility = visibility;
        w.symbols.push(s);
    }
    w.symbols
        .push(symbol("lib::x::dup", SymbolKind::Function, "lib/src/x.rs"));
    let files = [
        ("lib/a.ts", "lib::a::A"),
        ("lib/b.ts", "lib::b::B"),
        ("app/c.ts", "app::c::C"),
        ("lib/a.py", "lib::a::P"),
        ("lib/a.java", "lib::j::J"),
        ("lib/a.rs", "lib::r::R"),
        ("lib/a.go", "lib::g::G"),
    ];
    for (file, class) in files {
        for name in ["dup", "update"] {
            w.symbols.push(symbol(
                &format!("{class}::{name}"),
                SymbolKind::Method,
                file,
            ));
        }
    }
    w.symbols
        .push(symbol("lib::a::A::solo", SymbolKind::Method, "lib/a.ts"));
    w.symbols
        .push(symbol("app::c::C::once", SymbolKind::Method, "app/c.ts"));
    let crates = bare_name_crates();
    let r = w.resolver().with_crates(&crates);
    let languages = [
        Language::TypeScript,
        Language::JavaScript,
        Language::Python,
        Language::Java,
        Language::Go,
        Language::Rust,
        Language::Cpp,
    ];
    let modules = [
        "lib::x", "lib::a", "lib::r", "lib", "app::y", "app::q", "other::z", "dep::m", "", "b:",
        "b:::x", "b",
    ];
    let names = [
        "dup", "update", "solo", "once", "none", "mine", "far", "loner", "odd",
    ];
    for language in languages {
        for module in modules {
            for name in names {
                for private_here in [false, true] {
                    let scanned = r
                        .scan_bare_name(name, module, language, is_method, private_here)
                        .map(|(s, c)| (s.qualified.clone(), c));
                    for _ in 0..2 {
                        let cached = r
                            .by_bare_name(name, module, language, is_method, private_here)
                            .map(|(s, c)| (s.qualified.clone(), c));
                        assert_eq!(scanned, cached, "{name} in {module} for {language:?}");
                    }
                }
            }
        }
    }
}

/// The edges of the repository's own `crates/` folder, resolved with the
/// index and, from the same parsed files, without it (`scan_repo` checks
/// that they are the same).
#[test]
#[ignore = "scans the crates of this repository; run with --ignored"]
fn the_indexed_scan_of_this_repository_matches_the_full_one() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    crate::scan::COMPARE_WITH_FULL_GLOBS.with(|c| c.set(true));
    let facts = crate::scan::scan_repo(crates).unwrap();
    crate::scan::COMPARE_WITH_FULL_GLOBS.with(|c| c.set(false));
    assert!(facts.edges.len() > 1_000);
}
