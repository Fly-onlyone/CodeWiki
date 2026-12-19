//! The work of a resolution where one module reaches every other: it must
//! grow with the repository, not with its square.

use super::*;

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
    let r = w.resolver();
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
