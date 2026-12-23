//! Unit tests of the map of tests: commands, and the walks over the graph.

use super::*;

fn krate(package: &str, dir: &str, has_lib: bool) -> CrateInfo {
    CrateInfo {
        name: package.replace('-', "_"),
        package: package.into(),
        dir: dir.into(),
        description: String::new(),
        deps: Vec::new(),
        code_deps: Vec::new(),
        has_lib,
        has_bin: !has_lib,
        lib_path: None,
    }
}

#[test]
fn equal_lists_of_test_files_are_kept_once() {
    let mut lists = SharedLists::default();
    let first = lists.of(&[1, 2, 3]);
    let again = lists.of(&[1, 2, 3]);
    let other = lists.of(&[1, 2]);
    assert!(Arc::ptr_eq(&first, &again));
    assert!(!Arc::ptr_eq(&first, &other));
    assert_eq!((&*again, &*other), (&[1, 2, 3][..], &[1, 2][..]));
    assert_eq!(lists.0.len(), 2);
}

#[test]
fn derives_the_command_that_runs_a_test_file() {
    let crates = [
        krate("cl-wiki", "crates/cl-wiki", true),
        krate("tool", "", false),
    ];
    let files: HashSet<String> = HashSet::from([
        "crates/cl-wiki/tests/cli/main.rs".into(),
        "crates/cl-wiki/tests/api.rs".into(),
    ]);
    let run = |path: &str, kind| command(&crates, &files, path, kind);
    assert_eq!(
        run("crates/cl-wiki/tests/health.rs", TestKind::Integration),
        "cargo test -p cl-wiki --test health"
    );
    // Helper modules under `tests/` are not test targets.
    assert_eq!(
        run("crates/cl-wiki/tests/common/mod.rs", TestKind::Integration),
        ""
    );
    // A folder with a `main.rs` is one, and its other files are its modules.
    for path in [
        "crates/cl-wiki/tests/cli/main.rs",
        "crates/cl-wiki/tests/cli/args.rs",
        "crates/cl-wiki/tests/cli/deep/flags.rs",
    ] {
        assert_eq!(
            run(path, TestKind::Integration),
            "cargo test -p cl-wiki --test cli",
            "{path}"
        );
    }
    // Files under `tests/<stem>/` beside `tests/<stem>.rs` are its modules.
    for path in [
        "crates/cl-wiki/tests/api/repos.rs",
        "crates/cl-wiki/tests/api/deep/flags.rs",
    ] {
        assert_eq!(
            run(path, TestKind::Integration),
            "cargo test -p cl-wiki --test api",
            "{path}"
        );
    }
    // Unit tests kept apart run as the tests of their module.
    assert_eq!(
        run("crates/cl-wiki/src/health/tests.rs", TestKind::Unit),
        "cargo test -p cl-wiki --lib health::tests::"
    );
    assert_eq!(
        run("crates/cl-wiki/src/health/tests/drift.rs", TestKind::Unit),
        "cargo test -p cl-wiki --lib health::tests::drift::"
    );
    assert_eq!(
        run("crates/cl-wiki/src/health.rs", TestKind::Unit),
        "cargo test -p cl-wiki --lib health::"
    );
    assert_eq!(
        run("crates/cl-wiki/src/lib.rs", TestKind::Unit),
        "cargo test -p cl-wiki --lib"
    );
    assert_eq!(
        run("src/main.rs", TestKind::Unit),
        "cargo test -p tool --bins"
    );
    assert_eq!(
        run("src/parse.rs", TestKind::Unit),
        "cargo test -p tool parse::"
    );
}

#[test]
fn distances_count_hops_and_survive_cycles() {
    let mut next: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (from, to) in [("a", "b"), ("b", "c"), ("c", "a"), ("b", "d")] {
        next.entry(from.into()).or_default().insert(to.into());
    }
    let none = Groups::default();
    let seen = distances("a", &next, &none);
    assert_eq!(
        seen,
        BTreeMap::from([("a", 0), ("b", 1), ("c", 2), ("d", 2)])
    );
    assert_eq!(
        distances("zzz", &next, &Groups::default()),
        BTreeMap::from([("zzz", 0)])
    );
}

#[test]
fn the_numbered_search_finds_what_distances_finds() {
    // A cycle (a, b, c), two routes of different length to `t2` and `t4`,
    // `lonely` that nothing depends on, and test files one, two and
    // three steps from `a`; `t4` is four steps from `x`.
    let edges = [
        ("a", "b"),
        ("b", "c"),
        ("c", "a"),
        ("a", "t1"),
        ("b", "t2"),
        ("t1", "d"),
        ("d", "e"),
        ("e", "t4"),
        ("c", "t2"),
        ("t2", "t4"),
        ("x", "a"),
    ];
    let mut next: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (from, to) in edges {
        next.entry(from.into()).or_default().insert(to.into());
    }
    let sources: Vec<String> = ["a", "b", "c", "d", "e", "lonely", "x"]
        .map(String::from)
        .into();
    let tests = ["t1", "t2", "t4", "t0"];
    let groups = Groups::default();
    let mut reach = TestReach::new(&sources, tests.into_iter(), &next, &groups);
    // Twice over, so a start sees nothing left by the one before.
    for _ in 0..2 {
        for start in sources.iter().map(String::as_str).chain(tests) {
            let want: Vec<(&str, u32)> = distances(start, &next, &groups)
                .into_iter()
                .filter(|(file, hops)| tests.contains(file) && *hops > 0)
                .collect();
            assert_eq!(reach.reaching(start), want, "from {start}");
        }
    }
    assert_eq!(reach.reaching("a"), [("t1", 1), ("t2", 2), ("t4", 3)]);
    assert_eq!(reach.reaching("x"), [("t1", 2), ("t2", 3), ("t4", 4)]);
    assert!(reach.reaching("lonely").is_empty());
    assert!(reach.reaching("not in the graph").is_empty());
}

#[test]
fn a_group_reaches_its_tests_in_one_step() {
    // `a`, `b` and `c` are one group with the tests `t1` and `t2`; `a`
    // depends on `x`, `t3` depends on `b`, and `d` on `t1`.
    let mut next: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (from, to) in [("x", "a"), ("b", "t3"), ("t1", "d")] {
        next.entry(from.into()).or_default().insert(to.into());
    }
    let (a, b, c) = ("a".to_string(), "b".to_string(), "c".to_string());
    let (t1, t2) = ("t1".to_string(), "t2".to_string());
    let mut groups = Groups::default();
    groups.add(vec![&a, &b, &c], vec![&t2, &t1]);
    let sources: Vec<String> = ["a", "b", "c", "d", "x"].map(String::from).into();
    let tests = ["t1", "t2", "t3"];
    let mut reach = TestReach::new(&sources, tests.into_iter(), &next, &groups);
    for _ in 0..2 {
        for start in sources.iter().map(String::as_str).chain(tests) {
            let want: Vec<(&str, u32)> = distances(start, &next, &groups)
                .into_iter()
                .filter(|(file, hops)| tests.contains(file) && *hops > 0)
                .collect();
            assert_eq!(reach.reaching(start), want, "from {start}");
        }
    }
    assert_eq!(reach.reaching("c"), [("t1", 1), ("t2", 1)]);
    assert_eq!(reach.reaching("b"), [("t1", 1), ("t2", 1), ("t3", 1)]);
    assert_eq!(reach.reaching("x"), [("t1", 2), ("t2", 2)]);
    assert!(reach.reaching("d").is_empty());
    let from_x = distances("x", &next, &groups);
    assert_eq!(from_x.get("d"), Some(&3), "a group's test leads on");
}

#[test]
fn the_files_of_a_go_package_share_one_list_of_direct_tests() {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("go.mod", "module example.com/scale\n\ngo 1.22\n");
    for i in 0..12 {
        write(
            &format!("pkg/f{i:02}.go"),
            &format!(
                "package pkg\n\n// F{i} adds.\nfunc F{i}(x int) int {{\n\treturn x + {i}\n}}\n"
            ),
        );
        if i % 4 == 0 {
            write(
                &format!("pkg/f{i:02}_test.go"),
                &format!("package pkg\n\nimport \"testing\"\n\nfunc TestF{i}(t *testing.T) {{}}\n"),
            );
        }
    }
    let facts = cl_parse::scan_repo(dir.path()).unwrap();

    // The package rule is no edge: each file would have every test file.
    let gathered = gather(dir.path(), &RepoView::of(&facts));
    assert!(
        !gathered
            .dependents
            .values()
            .flatten()
            .any(|f| f.ends_with("_test.go")),
        "{:?}",
        gathered.dependents
    );

    let map = test_map_of(dir.path(), &facts);
    assert_eq!(map.files.len(), 12);
    let first = &map.files[0].direct;
    assert_eq!(
        first.to_vec(),
        ["pkg/f00_test.go", "pkg/f04_test.go", "pkg/f08_test.go"]
    );
    for file in &map.files {
        assert!(Arc::ptr_eq(&file.direct, first), "{}", file.path);
    }
}

#[test]
fn the_unit_tests_kept_apart_are_the_ones_a_pass_over_all_test_files_finds() {
    let sources = [
        "crates/tray/src/main.rs",
        "crates/tray/src/tray_icon.rs",
        "src/a.rs",
        "src/io/mod.rs",
        "src/lib.rs",
        "src/net.rs",
        "src/net/mod.rs",
        "src/tests_util.rs",
        "tests/src/x.rs",
    ];
    let tests = [
        "crates/tray/src/tests.rs",
        "src/a/tests.rs",
        "src/b/tests.rs",
        "src/io/tests.rs",
        "src/io/tests/deep/x.rs",
        "src/net/tests.rs",
        "src/net/tests/proxy.rs",
        "src/tests.rs",
        "src/tests/more.rs",
        "src/testsuite.rs",
        "tests/it.rs",
        "tests/src/tests.rs",
    ];
    let file = |path: &str| FileTests {
        path: path.into(),
        unit_tests: 0,
        direct: Arc::from(Vec::new()),
        indirect: Vec::new(),
        indirect_total: 0,
        nearest: None,
        nearest_units: None,
    };
    let map = TestMap {
        tests_total: tests.len(),
        test_files: tests
            .iter()
            .map(|path| TestFile {
                path: path.to_string(),
                kind: if path.starts_with("tests/it") {
                    TestKind::Integration
                } else {
                    TestKind::Unit
                },
                tests: vec![TestCase {
                    name: "t".into(),
                    line: 1,
                }],
                command: String::new(),
                note: None,
            })
            .collect(),
        files: sources.iter().map(|p| file(p)).collect(),
        untested: Vec::new(),
        lib_roots: LibRoots::from([(
            "crates/tray/src".to_string(),
            "crates/tray/src/tray_icon.rs".to_string(),
        )]),
    };
    // The pass over every test file that the lookup by path stands for.
    let scan = |of: &[&FileTests]| -> Vec<String> {
        let is_source = |p: &str| sources.contains(&p);
        map.test_files
            .iter()
            .filter(|t| t.kind == TestKind::Unit && is_unit_test_file(&t.path))
            .filter(|t| {
                unit_test_parent(&t.path, &map.lib_roots, is_source)
                    .is_some_and(|source| of.iter().any(|f| f.path == source))
            })
            .map(|t| t.path.clone())
            .collect()
    };
    let found = |of: &[&FileTests]| -> Vec<String> {
        map.apart_of(of).iter().map(|t| t.path.clone()).collect()
    };
    let mut any = 0;
    for a in &map.files {
        assert_eq!(found(&[a]), scan(&[a]), "{}", a.path);
        any += scan(&[a]).len();
        for b in &map.files {
            assert_eq!(found(&[a, b]), scan(&[a, b]), "{} {}", a.path, b.path);
        }
    }
    assert!(any >= 6, "{any}");
    let all: Vec<&FileTests> = map.files.iter().collect();
    assert_eq!(found(&all), scan(&all));
}

/// The package rule of Go as it was before groups: every `_test.go` file of
/// a folder is an edge from each non-test Go file of that folder.
fn old_go_package_edges(files: &[String], dependents: &mut HashMap<String, BTreeSet<String>>) {
    let mut by_folder: BTreeMap<&str, (Vec<&String>, Vec<&String>)> = BTreeMap::new();
    for file in files.iter().filter(|f| f.ends_with(".go")) {
        let folder = file.rsplit_once('/').map_or("", |(dir, _)| dir);
        let entry = by_folder.entry(folder).or_default();
        if file.ends_with("_test.go") {
            entry.0.push(file);
        } else if !crate::units::is_test_file(file) {
            entry.1.push(file);
        }
    }
    for (tests, sources) in by_folder.values() {
        for source in sources {
            dependents
                .entry((*source).clone())
                .or_default()
                .extend(tests.iter().map(|t| (*t).clone()));
        }
    }
}

/// A plain breadth-first search over `next`: every node reached from
/// `start` with its step count, `start` at 0.
fn plain_steps<'a>(
    start: &'a str,
    next: &'a HashMap<String, BTreeSet<String>>,
) -> BTreeMap<&'a str, u32> {
    let mut seen: BTreeMap<&str, u32> = BTreeMap::from([(start, 0)]);
    let mut queue: VecDeque<&str> = VecDeque::from([start]);
    while let Some(current) = queue.pop_front() {
        for node in next.get(current).into_iter().flatten() {
            if !seen.contains_key(node.as_str()) {
                seen.insert(node, seen[current] + 1);
                queue.push_back(node);
            }
        }
    }
    seen
}

#[test]
fn go_groups_reach_what_the_old_package_edges_reach() {
    let files: Vec<String> = [
        "a/README.md",
        "a/a1.go",
        "a/a1_test.go",
        "a/a2.go",
        "a/a2_test.go",
        "a/inner/i1.go",
        "a/inner/i1_test.go",
        "a/script.py",
        "a/testdata/gen.go",
        "b/b1.go",
        "b/b1_test.go",
        "b/b2.go",
        "c/c_test.go",
        "c/d_test.go",
        "go.mod",
    ]
    .map(String::from)
    .into();
    // file -> a file that depends on it.
    let explicit = [
        // Package B imports package A: two chained groups.
        ("a/a1.go", "b/b1.go"),
        // A test file that imports and is in the group of its folder.
        ("a/a1.go", "b/b1_test.go"),
        ("b/b2.go", "b/b1_test.go"),
        // A test file others build on.
        ("a/a2_test.go", "b/b2.go"),
        // Nested folders: `a` imports `a/inner`.
        ("a/inner/i1.go", "a/a2.go"),
        // A Go file of the graph that is no source.
        ("a/a2.go", "a/testdata/gen.go"),
        ("a/testdata/gen.go", "c/c_test.go"),
        ("a/script.py", "a/a1.go"),
    ];
    let mut dependents: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (file, user) in explicit {
        dependents
            .entry(file.into())
            .or_default()
            .insert(user.into());
    }
    let groups = go_package_groups(&files);
    let mut old = dependents.clone();
    old_go_package_edges(&files, &mut old);
    assert!(old.values().map(BTreeSet::len).sum::<usize>() > explicit.len());

    let sources: Vec<String> = [
        "a/a1.go",
        "a/a2.go",
        "a/inner/i1.go",
        "a/script.py",
        "b/b1.go",
        "b/b2.go",
    ]
    .map(String::from)
    .into();
    // `a/a2_test.go` holds no test: a node, not a test file.
    let tests = [
        "a/a1_test.go",
        "a/inner/i1_test.go",
        "b/b1_test.go",
        "c/c_test.go",
        "c/d_test.go",
    ];
    let mut reach = TestReach::new(&sources, tests.into_iter(), &dependents, &groups);
    let mut longest = 0;
    for start in files.iter().map(String::as_str).chain(["missing.go"]) {
        let want: Vec<(&str, u32)> = plain_steps(start, &old)
            .into_iter()
            .filter(|(file, hops)| tests.contains(file) && *hops > 0)
            .collect();
        longest = longest.max(want.iter().map(|(_, hops)| *hops).max().unwrap_or(0));
        assert_eq!(reach.reaching(start), want, "from {start}");
    }
    assert!(longest >= 3, "the chain of groups is walked: {longest}");

    // The walk behind `impacted_tests`, against the same walk over the old
    // edges.
    let facts = Facts {
        test_files: Vec::new(),
        sources: sources.clone(),
        dependents,
        groups,
        credits: HashMap::new(),
        lib_roots: LibRoots::new(),
    };
    let old_reached = |changed: &[String]| {
        let mut hit: BTreeMap<String, (u32, Vec<String>)> = BTreeMap::new();
        let mut untested = Vec::new();
        for file in changed {
            let mut reached = false;
            for (path, hops) in plain_steps(file, &old) {
                if tests.contains(&path) {
                    reached = true;
                    let entry = hit.entry(path.to_string()).or_insert((hops, Vec::new()));
                    entry.0 = entry.0.min(hops);
                    if !entry.1.contains(file) {
                        entry.1.push(file.clone());
                    }
                }
            }
            if !reached && sources.binary_search(file).is_ok() {
                untested.push(file.clone());
            }
        }
        (hit, untested)
    };
    let mut cases: Vec<Vec<String>> = files.iter().map(|f| vec![f.clone()]).collect();
    cases.push(vec!["a/a1.go".into(), "a/inner/i1.go".into()]);
    cases.push(vec![
        "a/a2_test.go".into(),
        "b/b2.go".into(),
        "c/c_test.go".into(),
    ]);
    cases.push(files.clone());
    for changed in &cases {
        let (hit, untested) = reached_by(&facts, changed, |path| tests.contains(&path));
        let hit: BTreeMap<String, (u32, Vec<String>)> = hit
            .into_iter()
            .map(|(path, found)| (path.to_string(), found))
            .collect();
        assert_eq!((hit, untested), old_reached(changed), "{changed:?}");
    }
}
