use super::*;

#[test]
fn maps_csharp_tests_and_the_command_that_runs_them() {
    let (dir, index) = csharp_fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();

    assert_eq!(map.tests_total, 4);
    let found: Vec<(&str, TestKind, Vec<&str>)> = map
        .test_files
        .iter()
        .map(|t| {
            (
                t.path.as_str(),
                t.kind,
                t.tests.iter().map(|c| c.name.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                "tests/Core.Tests/EngineTests.cs",
                TestKind::Integration,
                vec!["EngineTests.Runs", "EngineTests.Repeats"]
            ),
            (
                "tests/Core.Tests/HelperTests.cs",
                TestKind::Integration,
                vec!["HelperTests.Doubles"]
            ),
            (
                "tests/Mtp.Tests/EngineMtpTests.cs",
                TestKind::Integration,
                vec!["EngineMtpTests.Runs"]
            ),
        ]
    );
    assert_eq!(map.test_files[0].tests[0].line, 7);
    // VSTest: the class of the file; no VSTest host: the whole project.
    assert_eq!(
        map.test_files[0].command,
        "dotnet test tests/Core.Tests/Core.Tests.csproj --filter \"FullyQualifiedName~Acme.Core.Tests.EngineTests\""
    );
    assert_eq!(
        map.test_files[2].command,
        "dotnet test tests/Mtp.Tests/Mtp.Tests.csproj"
    );

    // Test files are no source files; the library files are.
    let paths: Vec<&str> = map.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "src/Core/Engine.cs",
            "src/Core/Helper.cs",
            "src/Core/Lonely.cs"
        ]
    );
    let helper = map
        .files
        .iter()
        .find(|f| f.path.ends_with("Helper.cs"))
        .unwrap();
    assert_eq!(helper.direct.to_vec(), ["tests/Core.Tests/HelperTests.cs"]);
    assert_eq!(
        helper.indirect,
        [
            "tests/Core.Tests/EngineTests.cs",
            "tests/Mtp.Tests/EngineMtpTests.cs"
        ]
    );
    assert_eq!(map.untested, ["src/Core/Lonely.cs"]);
}

#[test]
fn lists_the_csharp_tests_a_change_can_break() {
    let (dir, index) = csharp_fixture();
    let changed = ["src\\Core\\Helper.cs".to_string()];
    let impact = testmap::impacted_tests(dir.path(), &index, &changed).unwrap();

    assert_eq!(impact.changed, ["src/Core/Helper.cs"]);
    let rows: Vec<(&str, u32)> = impact
        .test_files
        .iter()
        .map(|t| (t.path.as_str(), t.distance))
        .collect();
    assert_eq!(
        rows,
        [
            ("tests/Core.Tests/HelperTests.cs", 1),
            ("tests/Core.Tests/EngineTests.cs", 2),
            ("tests/Mtp.Tests/EngineMtpTests.cs", 2),
        ],
        "nearest first"
    );
    assert_eq!(impact.tests_total, 4);
    // One run for each project, over the classes of every file it holds.
    assert_eq!(
        impact.commands,
        [
            "dotnet test tests/Core.Tests/Core.Tests.csproj --filter \"FullyQualifiedName~Acme.Core.Tests.HelperTests|FullyQualifiedName~Acme.Core.Tests.EngineTests\"",
            "dotnet test tests/Mtp.Tests/Mtp.Tests.csproj",
        ]
    );
    assert!(impact.untested_changes.is_empty());

    // A change nothing depends on, and a changed test file of a project with
    // no class filter: its run is the project.
    let changed = [
        "src/Core/Lonely.cs".to_string(),
        "tests/Mtp.Tests/EngineMtpTests.cs".to_string(),
    ];
    let impact = testmap::impacted_tests(dir.path(), &index, &changed).unwrap();
    assert_eq!(impact.test_files.len(), 1);
    assert_eq!(impact.test_files[0].distance, 0);
    assert_eq!(impact.untested_changes, ["src/Core/Lonely.cs"]);
    assert_eq!(
        impact.commands,
        ["dotnet test tests/Mtp.Tests/Mtp.Tests.csproj"]
    );
}

#[test]
fn maps_go_tests_and_the_command_that_runs_them() {
    let (dir, index) = go_fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();

    let found: Vec<(&str, TestKind, Vec<&str>)> = map
        .test_files
        .iter()
        .map(|t| {
            (
                t.path.as_str(),
                t.kind,
                t.tests.iter().map(|c| c.name.as_str()).collect(),
            )
        })
        .collect();
    // `TestMain`, a lower-case helper and `Testimony` are no tests; benchmarks,
    // fuzz targets and examples are.
    let many: Vec<String> = (0..10).map(|n| format!("TestMany{n}")).collect();
    assert_eq!(found.len(), 6);
    assert_eq!(
        found[0],
        (
            "many/many_test.go",
            TestKind::Integration,
            many.iter().map(String::as_str).collect()
        )
    );
    assert_eq!(
        found[1],
        (
            "store/cache_test.go",
            TestKind::Integration,
            vec!["TestCache"]
        )
    );
    assert_eq!(
        found[2],
        (
            "store/store_test.go",
            TestKind::Integration,
            vec![
                "TestNew",
                "TestGet",
                "BenchmarkNew",
                "ExampleNew",
                "FuzzGet"
            ]
        )
    );
    let command = |path: &str| {
        map.test_files
            .iter()
            .find(|t| t.path == path)
            .map(|t| t.command.as_str())
            .unwrap()
    };
    assert_eq!(
        command("store/store_test.go"),
        "go test ./store -run '^(TestNew|TestGet|ExampleNew|FuzzGet)$' -bench '^(BenchmarkNew)$'"
    );
    assert_eq!(
        command("store/cache_test.go"),
        "go test ./store -run '^(TestCache)$'"
    );
    // A module below the root runs from its own folder.
    assert_eq!(
        command("tools/gen/gen_test.go"),
        "go test -C tools/gen . -run '^(TestGen)$' -bench '^(BenchmarkGen)$'"
    );
    // A file of benchmarks alone runs no test.
    assert_eq!(
        command("tools/gen/bench_test.go"),
        "go test -C tools/gen . -run '^$' -bench '^(BenchmarkOnly)$'"
    );

    // Test files are no source files; a package's tests reach every file of it.
    let paths: Vec<&str> = map.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "lonely/lonely.go",
            "many/many.go",
            "store/extra.go",
            "store/store.go",
            "tools/gen/gen.go",
            "words/words.go"
        ]
    );
    let extra = map
        .files
        .iter()
        .find(|f| f.path == "store/extra.go")
        .unwrap();
    assert_eq!(
        extra.direct.to_vec(),
        ["store/cache_test.go", "store/store_test.go"]
    );
    let store = map
        .files
        .iter()
        .find(|f| f.path == "store/store.go")
        .unwrap();
    assert_eq!(store.indirect, ["words/words_test.go"]);
    assert_eq!(map.untested, ["lonely/lonely.go"]);
}

#[test]
fn lists_the_go_tests_a_change_can_break() {
    let (dir, index) = go_fixture();
    let changed = ["store\\store.go".to_string()];
    let impact = testmap::impacted_tests(dir.path(), &index, &changed).unwrap();

    assert_eq!(impact.changed, ["store/store.go"]);
    let rows: Vec<(&str, u32)> = impact
        .test_files
        .iter()
        .map(|t| (t.path.as_str(), t.distance))
        .collect();
    assert_eq!(
        rows,
        [
            ("store/cache_test.go", 1),
            ("store/store_test.go", 1),
            ("words/words_test.go", 2),
        ],
        "nearest first"
    );
    // One run for each package, over the tests of every file of it.
    assert_eq!(
        impact.commands,
        [
            "go test ./store -run '^(TestCache|TestNew|TestGet|ExampleNew|FuzzGet)$' -bench '^(BenchmarkNew)$'",
            "go test ./words -run '^(TestShout)$'",
        ]
    );
    assert!(impact.untested_changes.is_empty());

    // Many tests in one package: the package runs whole.
    let impact =
        testmap::impacted_tests(dir.path(), &index, &["many/many.go".to_string()]).unwrap();
    assert_eq!(impact.tests_total, 10);
    assert_eq!(impact.commands, ["go test ./many"]);

    // The module below the root, and the benchmarks of two files folded.
    let impact =
        testmap::impacted_tests(dir.path(), &index, &["tools/gen/gen.go".to_string()]).unwrap();
    assert_eq!(
        impact.commands,
        ["go test -C tools/gen . -run '^(TestGen)$' -bench '^(BenchmarkOnly|BenchmarkGen)$'"]
    );

    // A file no test reaches.
    let impact =
        testmap::impacted_tests(dir.path(), &index, &["lonely/lonely.go".to_string()]).unwrap();
    assert!(impact.test_files.is_empty() && impact.commands.is_empty());
    assert_eq!(impact.untested_changes, ["lonely/lonely.go"]);
}
