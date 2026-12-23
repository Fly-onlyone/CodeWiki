//! The work of a resolution where one module reaches every other: it must
//! grow with the repository, not with its square.

use super::*;
use crate::resolve::c::WALK_ROOM;

/// `count` C headers that declare a function each, an umbrella header that
/// includes them all, and `count` sources that include the umbrella.
fn c_umbrella(count: usize) -> World {
    let mut w = World::default();
    let module = |w: &mut World, qualified: &str, file: &str| {
        w.symbols.push(symbol(qualified, SymbolKind::Module, file));
    };
    module(&mut w, "all", "inc/all.h");
    for i in 0..count {
        module(&mut w, &format!("h{i}"), &format!("inc/h{i}.h"));
        w.symbols.push(symbol(
            &format!("h{i}::f{i}"),
            SymbolKind::Function,
            &format!("inc/h{i}.h"),
        ));
        w.glob("all", &format!("h{i}"));
        module(&mut w, &format!("s{i}"), &format!("src/s{i}.c"));
        w.glob(&format!("s{i}"), "all");
    }
    w
}

#[test]
fn sources_behind_an_umbrella_header_walk_a_few_includes_each() {
    for count in [500, 1_000] {
        let w = c_umbrella(count);
        let r = w.resolver();
        for i in 0..count {
            let j = (i * 7 + 1) % count;
            let name = [format!("f{j}")];
            let hit = r.lookup_c(&name, &format!("s{i}"), None, Want::Call);
            assert_eq!(
                hit.map(|s| s.qualified.clone()),
                Some(format!("h{j}::f{j}"))
            );
            // A name declared nowhere a source sees.
            assert!(
                r.lookup_c(&["none".to_string()], &format!("s{i}"), None, Want::Call)
                    .is_none()
            );
        }
        let steps = r.c_steps.get();
        assert!(
            steps <= 10 * count,
            "{steps} modules met for {count} sources"
        );
    }
}

#[test]
fn a_header_nobody_includes_is_seen_by_no_other_module_at_no_cost() {
    let mut w = c_umbrella(200);
    w.symbols
        .push(symbol("lonely", SymbolKind::Module, "inc/lonely.h"));
    w.symbols
        .push(symbol("lonely::solo", SymbolKind::Function, "inc/lonely.h"));
    // It includes a header, so it is a module of the graph that nothing
    // includes.
    w.glob("lonely", "h0");
    let r = w.resolver();
    assert!(r.c_includes.ids.contains_key("lonely"));
    assert!(r.c_includes.included_by[r.c_includes.ids["lonely"] as usize].is_empty());
    assert_eq!(r.c_depth("lonely", "lonely"), Some(0));
    assert_eq!(r.c_depth("lonely", "h0"), Some(1));
    r.c_steps.set(0);
    for i in 0..200 {
        let name = ["solo".to_string()];
        assert!(
            r.lookup_c(&name, &format!("s{i}"), None, Want::Call)
                .is_none()
        );
    }
    assert_eq!(r.c_steps.get(), 0);
    let name = ["solo".to_string()];
    let hit = r.lookup_c(&name, "lonely", None, Want::Call);
    assert_eq!(hit.map(|s| s.qualified.as_str()), Some("lonely::solo"));
}

/// How far each module sees each other, by the walk of every module at
/// once: 0 itself, 1 included, 2 through more headers, eight at most.
fn seen_by_full_walk(includes: &HashMap<String, Vec<String>>, module: &str) -> HashMap<String, u8> {
    let mut seen: HashMap<String, u8> = HashMap::new();
    seen.insert(module.to_string(), 0);
    let mut frontier = vec![module.to_string()];
    let mut depth = 0u8;
    while !frontier.is_empty() && depth < 8 {
        depth += 1;
        let mut next = Vec::new();
        for current in frontier {
            for included in includes.get(&current).into_iter().flatten() {
                if !seen.contains_key(included) {
                    seen.insert(included.clone(), depth.min(2));
                    next.push(included.clone());
                }
            }
        }
        frontier = next;
    }
    seen
}

#[test]
fn the_walk_one_question_at_a_time_sees_what_the_whole_walk_sees() {
    // A chain longer than the walk goes, cycles, a hub, and modules that
    // include nothing or that nothing includes.
    let modules: Vec<String> = (0..30).map(|i| format!("c{i}")).collect();
    let mut w = World::default();
    let mut includes: HashMap<String, Vec<String>> = HashMap::new();
    let mut include = |w: &mut World, from: usize, to: usize| {
        w.glob(&modules[from], &modules[to]);
        includes
            .entry(modules[from].clone())
            .or_default()
            .push(modules[to].clone());
    };
    for i in 0..12 {
        include(&mut w, i, i + 1);
    }
    include(&mut w, 12, 3);
    for i in 13..24 {
        include(&mut w, i, (i * 7 + 2) % 30);
        include(&mut w, i, (i * 3 + 1) % 24);
    }
    for i in 0..10 {
        include(&mut w, 24, i * 2);
    }
    for m in &modules {
        w.symbols
            .push(symbol(m, SymbolKind::Module, &format!("inc/{m}.h")));
    }
    let r = w.resolver();
    let mut seen_pairs = 0;
    // Each module asks in an order of its own, and again.
    for (k, from) in modules.iter().enumerate() {
        let whole = seen_by_full_walk(&includes, from);
        for round in 0..2 {
            for j in 0..modules.len() {
                let to = &modules[(j * 7 + k + round) % modules.len()];
                assert_eq!(
                    r.c_depth(from, to),
                    whole.get(to).copied(),
                    "{from} sees {to}"
                );
                seen_pairs += usize::from(whole.contains_key(to));
            }
        }
    }
    assert!(seen_pairs > 200, "{seen_pairs}");
    // The walks kept are dropped, oldest first, past their room, and the
    // answers stay.
    let held = r.c_seen.borrow().held;
    r.c_seen.borrow_mut().shed(0, held / 4);
    assert!(r.c_seen.borrow().held <= held / 4 + 30);
    for from in &modules {
        let whole = seen_by_full_walk(&includes, from);
        for to in &modules {
            assert_eq!(
                r.c_depth(from, to),
                whole.get(to).copied(),
                "{from} sees {to}"
            );
        }
    }
}

/// A Python package as `pyproject` lays one out: `scale/__init__.py` globs
/// each of `packages` packages, each package's `__init__.py` globs its
/// `per` modules, each module imports a name of another by its full path,
/// and a test module per package imports a name from the top.
fn python_package(packages: usize, per: usize) -> World {
    let mut w = World::default();
    w.module("scale", &[]);
    for p in 0..packages {
        let package = format!("scale::s{p}");
        w.module(&package, &[]);
        w.glob("scale", &package);
        for i in p * per..(p + 1) * per {
            let module = format!("{package}::m{i}");
            w.module(&module, &[&format!("f{i}")]);
            w.glob(&package, &module);
            w.import(&module, "f1", "scale::s0::m1::f1");
        }
        let k = p * per + per / 2;
        let test = format!("tests::t{p}");
        w.module(&test, &[]);
        w.import(&test, &format!("f{k}"), &format!("scale::f{k}"));
    }
    w
}

#[test]
fn names_imported_from_the_top_of_a_python_package_cost_a_few_steps_each() {
    for packages in [FEW_GLOBS + 16, 2 * (FEW_GLOBS + 16)] {
        let w = python_package(packages, 10);
        let r = w.resolver();
        r.glob_steps.set(0);
        for p in 0..packages {
            let k = p * 10 + 5;
            let hit = r.lookup(&[format!("f{k}")], &format!("tests::t{p}"), None);
            let wanted = format!("scale::s{p}::m{k}::f{k}");
            assert_eq!(hit.map(|s| s.qualified.as_str()), Some(wanted.as_str()));
        }
        // A target that may provide any name is tried for every name: each
        // package, and each module in it, before the one that has it.
        let steps = r.glob_steps.get();
        assert!(
            steps <= 4 * packages,
            "{steps} glob targets tried for {packages} names"
        );
        // The same answers as trying every target, from the barrel, from a
        // package and from a test, for names that exist and one that does not.
        let mut names: Vec<String> = (0..packages * 10)
            .step_by(37)
            .map(|i| format!("f{i}"))
            .collect();
        names.extend(["s3", "m5", "missing"].map(String::from));
        for module in ["scale", "scale::s2", "tests::t1"] {
            answers_in_both_modes(&w, module, &names);
        }
    }
    assert!(assert_same_answers(&python_package(6, 3), &[]) > 20);
}

/// `count` C# namespaces of five classes each, and a test namespace whose
/// files use them all, as the tests of a project do.
fn csharp_namespaces(count: usize) -> World {
    let mut w = World::default();
    for n in 0..count {
        let space = format!("App::N{n}");
        let file = format!("src/N{n}.cs");
        w.symbols.push(symbol(&space, SymbolKind::Module, &file));
        for c in n * 5..(n + 1) * 5 {
            let class = format!("{space}::C{c}");
            w.symbols.push(symbol(&class, SymbolKind::Class, &file));
        }
        w.glob("App::Tests", &space);
    }
    w.symbols
        .push(symbol("App::Tests", SymbolKind::Module, "tests/T.cs"));
    w
}

#[test]
fn a_csharp_name_is_looked_for_in_the_namespaces_that_have_it() {
    for count in [FEW_GLOBS + 16, 2 * (FEW_GLOBS + 16)] {
        let w = csharp_namespaces(count);
        let r = w.resolver();
        r.glob_steps.set(0);
        for n in 0..count {
            let k = n * 5 + 2;
            let hit = r.lookup(&[format!("C{k}")], "App::Tests", None);
            let wanted = format!("App::N{n}::C{k}");
            assert_eq!(hit.map(|s| s.qualified.as_str()), Some(wanted.as_str()));
            assert!(
                r.lookup(&[format!("Missing{n}")], "App::Tests", None)
                    .is_none()
            );
        }
        // Before, each name was tried in every namespace the tests use.
        let steps = r.glob_steps.get();
        assert!(
            steps <= 2 * count,
            "{steps} namespaces tried for {count} names"
        );
        let mut names: Vec<String> = (0..count * 5).step_by(7).map(|c| format!("C{c}")).collect();
        names.extend(["N3", "Missing"].map(String::from));
        answers_in_both_modes(&w, "App::Tests", &names);
    }
}

/// Headers that declare the same names at the same and at different
/// depths from the modules that include them, a chain past the depth the
/// walk goes, and private names.
fn c_ties() -> World {
    let mut w = World::default();
    let modules = ["x", "y", "z", "a", "b", "c", "d", "e", "u"];
    for m in modules {
        w.symbols
            .push(symbol(m, SymbolKind::Module, &format!("inc/{m}.h")));
    }
    for i in 0..10 {
        w.symbols.push(symbol(
            &format!("k{i}"),
            SymbolKind::Module,
            &format!("inc/k{i}.h"),
        ));
        if i > 0 {
            w.glob(&format!("k{}", i - 1), &format!("k{i}"));
        }
        w.symbols.push(symbol(
            &format!("k{i}::deep"),
            SymbolKind::Function,
            &format!("inc/k{i}.h"),
        ));
    }
    for (home, name) in [
        ("a", "dup"),
        ("b", "dup"),
        ("a", "near"),
        ("e", "near"),
        ("c", "mid"),
        ("d", "mid"),
        ("x", "dup"),
    ] {
        w.symbols.push(symbol(
            &format!("{home}::{name}"),
            SymbolKind::Function,
            &format!("inc/{home}.h"),
        ));
    }
    let mut hidden = symbol("b::secret", SymbolKind::Function, "inc/b.h");
    hidden.visibility = Visibility::Private;
    w.symbols.push(hidden);
    // y sees a and b at 1: a tie. z sees a at 1 and e at 2. u sees c and d
    // at 2: a tie. x declares `dup` itself.
    for (from, to) in [
        ("y", "a"),
        ("y", "b"),
        ("z", "a"),
        ("z", "c"),
        ("c", "e"),
        ("u", "c"),
        ("u", "d"),
        ("x", "y"),
        ("x", "k0"),
        ("u", "k0"),
        ("d", "b"),
    ] {
        w.glob(from, to);
    }
    w
}

#[test]
fn walks_dropped_between_and_during_lookups_give_the_same_answers() {
    let w = c_ties();
    let modules = ["x", "y", "z", "u", "a", "b", "c", "d", "e", "k0", "k3"];
    let names = ["dup", "near", "mid", "deep", "secret", "none"];
    let wants = [Want::Call, Want::Value, Want::Type];
    let ask = |r: &Resolver<'_>| {
        let mut answers = Vec::new();
        for round in 0..2 {
            for (k, module) in modules.iter().enumerate() {
                for j in 0..names.len() {
                    let name = names[(j + k + round) % names.len()];
                    for want in wants {
                        let hit = r.lookup_c(&[name.to_string()], module, None, want);
                        answers.push((module.to_string(), name, hit.map(|s| s.qualified.clone())));
                    }
                }
            }
        }
        answers
    };
    let full = ask(&w.resolver());
    let found = |module: &str, name: &str| {
        full.iter()
            .find(|(m, n, _)| m == module && *n == name)
            .and_then(|(_, _, hit)| hit.clone())
    };
    // The tie rule and the nearest header.
    assert_eq!(found("y", "dup"), None, "two headers at one include");
    assert_eq!(found("z", "near").as_deref(), Some("a::near"));
    assert_eq!(found("u", "mid"), None, "two headers at two includes");
    assert_eq!(found("x", "dup").as_deref(), Some("x::dup"));
    assert_eq!(found("x", "deep").as_deref(), Some("k0::deep"));
    assert_eq!(found("y", "secret"), None);
    for room in [1, 2, 3, 5, 8] {
        WALK_ROOM.with(|r| r.set(Some(room)));
        let r = w.resolver();
        let small = ask(&r);
        WALK_ROOM.with(|r| r.set(None));
        assert_eq!(small, full, "room {room}");
        assert!(r.c_seen.borrow().held <= room + 12, "room {room}");
    }
}

/// `count` C++ headers with a class and its method `total` each, and a
/// source for each that includes its header and defines the method. A
/// header includes two lower ones.
fn cpp_methods(count: usize) -> World {
    let mut w = World::default();
    for i in 0..count {
        let (header, source) = (format!("inc::h{i}"), format!("src::s{i}"));
        let (hpp, cpp) = (format!("inc/h{i}.hpp"), format!("src/s{i}.cpp"));
        w.symbols.push(symbol(&header, SymbolKind::Module, &hpp));
        w.symbols.push(symbol(
            &format!("{header}::C{i}::total"),
            SymbolKind::Method,
            &hpp,
        ));
        w.symbols.push(symbol(&source, SymbolKind::Module, &cpp));
        w.symbols.push(symbol(
            &format!("{source}::C{i}::total"),
            SymbolKind::Method,
            &cpp,
        ));
        w.glob(&source, &header);
        if i >= 2 {
            w.glob(&header, &format!("inc::h{}", i * 7 / 11));
            w.glob(&header, &format!("inc::h{}", i / 3));
        }
    }
    w
}

#[test]
fn a_cpp_method_name_that_every_class_declares_costs_what_the_caller_sees() {
    for count in [1_000, 2_000] {
        let w = cpp_methods(count);
        let r = w.resolver();
        for i in 0..count {
            for _ in 0..2 {
                let hit = r.by_bare_name(
                    "total",
                    &format!("src::s{i}"),
                    Language::Cpp,
                    is_method,
                    false,
                );
                // It sees the methods of the headers too: its own is the one
                // of its folder.
                assert_eq!(
                    hit.map(|(s, c)| (s.qualified.clone(), c)),
                    Some((format!("src::s{i}::C{i}::total"), Confidence::Low))
                );
            }
        }
        // Every symbol of the name once, then a few at each call; a scan of
        // every symbol at each call is `count` times that.
        assert!(
            r.bare_scanned.get() <= 40 * count,
            "{} symbols looked at for {count} sources",
            r.bare_scanned.get()
        );
    }
}

#[test]
fn a_c_bare_name_gives_the_same_answer_grouped_and_scanned() {
    // Modules in three folders with a chain longer than the walk goes,
    // cycles and a hub; method names that one, two, many or only private
    // symbols have, in headers and in sources.
    let folder = |i: usize| ["inc", "src", "lib"][i % 3];
    let modules: Vec<String> = (0..30).map(|i| format!("{}::c{i}", folder(i))).collect();
    let mut w = World::default();
    for i in 0..12 {
        w.glob(&modules[i], &modules[i + 1]);
    }
    w.glob(&modules[12], &modules[3]);
    for i in 13..24 {
        w.glob(&modules[i], &modules[(i * 7 + 2) % 30]);
        w.glob(&modules[i], &modules[(i * 3 + 1) % 24]);
    }
    for i in 0..10 {
        w.glob(&modules[24], &modules[i * 2]);
    }
    let names = ["once", "pair", "many", "hidden"];
    for (i, module) in modules.iter().enumerate() {
        let file = format!(
            "{}/c{i}.{}",
            folder(i),
            if i % 2 == 0 { "hpp" } else { "c" }
        );
        w.symbols.push(symbol(module, SymbolKind::Module, &file));
        for (n, name) in names.iter().enumerate() {
            let declared = match *name {
                "once" => i == 7,
                "pair" => i == 4 || i == 20,
                "many" => i % 2 == 0 || i % 5 == 0,
                _ => i % 3 == 0,
            };
            if !declared {
                continue;
            }
            let mut s = symbol(
                &format!("{module}::T{i}::{name}"),
                SymbolKind::Method,
                &file,
            );
            if *name == "hidden" || (i + n) % 4 == 0 {
                s.visibility = Visibility::Private;
            }
            w.symbols.push(s);
        }
    }
    // A method of the name in another language, a function `accept` turns
    // down, and a module that includes nothing and that nothing includes.
    w.symbols.push(symbol(
        "lib::other::O::many",
        SymbolKind::Method,
        "lib/other.rs",
    ));
    w.symbols
        .push(symbol("inc::c6::many", SymbolKind::Function, "inc/c6.hpp"));
    w.symbols
        .push(symbol("alone", SymbolKind::Module, "alone.c"));
    w.symbols
        .push(symbol("alone::A::once", SymbolKind::Method, "alone.c"));
    // Sixty headers nothing else includes, most with a method `many`, and a
    // source for each that includes two of them: it sees far fewer modules
    // than declare the name.
    let leaf = |k: usize| format!("{}::e{k}", folder(k));
    let user = |k: usize| format!("{}::u{k}", folder(k / 2));
    for k in 0..60 {
        let file = format!("{}/e{k}.hpp", folder(k));
        w.symbols.push(symbol(&leaf(k), SymbolKind::Module, &file));
        if k % 4 != 0 {
            w.symbols.push(symbol(
                &format!("{}::E{k}::many", leaf(k)),
                SymbolKind::Method,
                &file,
            ));
        }
        w.symbols.push(symbol(
            &user(k),
            SymbolKind::Module,
            &format!("{}/u{k}.cpp", folder(k / 2)),
        ));
        w.glob(&user(k), &leaf(k));
        w.glob(&user(k), &leaf((k * 7 + 4) % 60));
    }
    let users: Vec<String> = (0..60).map(user).collect();
    let r = w.resolver();
    let callers: Vec<&str> = modules
        .iter()
        .chain(&users)
        .map(String::as_str)
        .chain(["alone", "nowhere::x", "inc", "inc:"])
        .collect();
    let mut found = 0;
    // The second time with the walks kept, the third with next to no room
    // for them.
    for round in 0..3 {
        if round == 2 {
            WALK_ROOM.with(|room| room.set(Some(3)));
        }
        for from in &callers {
            for name in names.iter().chain(&["none"]) {
                for language in [Language::C, Language::Cpp] {
                    for private_here in [false, true] {
                        let scanned = r
                            .scan_bare_name(name, from, language, is_method, private_here)
                            .map(|(s, c)| (s.qualified.clone(), c));
                        let grouped = r
                            .by_bare_name(name, from, language, is_method, private_here)
                            .map(|(s, c)| (s.qualified.clone(), c));
                        assert_eq!(scanned, grouped, "{name} in {from}, round {round}");
                        found += usize::from(grouped.is_some());
                    }
                }
            }
        }
    }
    WALK_ROOM.with(|room| room.set(None));
    assert!(found > 200, "{found}");
    // Both ways through `c_seen_of` gave answers: by the headers of the
    // name, and by the modules the walk met.
    assert!(r.c_bare_by_walk.get() > 50, "{}", r.c_bare_by_walk.get());
}
