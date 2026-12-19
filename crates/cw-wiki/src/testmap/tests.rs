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
        krate("cw-wiki", "crates/cw-wiki", true),
        krate("tool", "", false),
    ];
    let files: HashSet<String> = HashSet::from([
        "crates/cw-wiki/tests/cli/main.rs".into(),
        "crates/cw-wiki/tests/api.rs".into(),
    ]);
    let run = |path: &str, kind| command(&crates, &files, path, kind);
    assert_eq!(
        run("crates/cw-wiki/tests/health.rs", TestKind::Integration),
        "cargo test -p cw-wiki --test health"
    );
    // Helper modules under `tests/` are not test targets.
    assert_eq!(
        run("crates/cw-wiki/tests/common/mod.rs", TestKind::Integration),
        ""
    );
    // A folder with a `main.rs` is one, and its other files are its modules.
    for path in [
        "crates/cw-wiki/tests/cli/main.rs",
        "crates/cw-wiki/tests/cli/args.rs",
        "crates/cw-wiki/tests/cli/deep/flags.rs",
    ] {
        assert_eq!(
            run(path, TestKind::Integration),
            "cargo test -p cw-wiki --test cli",
            "{path}"
        );
    }
    // Files under `tests/<stem>/` beside `tests/<stem>.rs` are its modules.
    for path in [
        "crates/cw-wiki/tests/api/repos.rs",
        "crates/cw-wiki/tests/api/deep/flags.rs",
    ] {
        assert_eq!(
            run(path, TestKind::Integration),
            "cargo test -p cw-wiki --test api",
            "{path}"
        );
    }
    // Unit tests kept apart run as the tests of their module.
    assert_eq!(
        run("crates/cw-wiki/src/health/tests.rs", TestKind::Unit),
        "cargo test -p cw-wiki --lib health::tests::"
    );
    assert_eq!(
        run("crates/cw-wiki/src/health/tests/drift.rs", TestKind::Unit),
        "cargo test -p cw-wiki --lib health::tests::drift::"
    );
    assert_eq!(
        run("crates/cw-wiki/src/health.rs", TestKind::Unit),
        "cargo test -p cw-wiki --lib health::"
    );
    assert_eq!(
        run("crates/cw-wiki/src/lib.rs", TestKind::Unit),
        "cargo test -p cw-wiki --lib"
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
    let facts = cw_parse::scan_repo(dir.path()).unwrap();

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
        "src/a.rs",
        "src/io/mod.rs",
        "src/lib.rs",
        "src/net.rs",
        "src/net/mod.rs",
        "src/tests_util.rs",
        "tests/src/x.rs",
    ];
    let tests = [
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
    };
    // The pass over every test file that the lookup by path stands for.
    let scan = |of: &[&FileTests]| -> Vec<String> {
        let is_source = |p: &str| sources.contains(&p);
        map.test_files
            .iter()
            .filter(|t| t.kind == TestKind::Unit && is_unit_test_file(&t.path))
            .filter(|t| {
                unit_test_parent(&t.path, is_source)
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
    assert!(any >= 5, "{any}");
    let all: Vec<&FileTests> = map.files.iter().collect();
    assert_eq!(found(&all), scan(&all));
}
