use super::package_json::parse_package_json;
use super::*;
use cl_parse::{RepoFacts, resolve_js_entry};

#[test]
fn recognises_test_files() {
    for path in [
        "tests/unit/a.py",
        "pkg/test_text.py",
        "pkg/conftest.py",
        "web/src/app.test.tsx",
        "web/src/__tests__/app.ts",
        "src/main/java/com/acme/LabelTest.java",
    ] {
        assert!(is_test_file(path), "{path}");
    }
    for path in ["pkg/text.py", "web/src/app.tsx", "pkg/contest.py"] {
        assert!(!is_test_file(path), "{path}");
    }
}

#[test]
fn names_are_safe_in_paths_and_tags() {
    assert_eq!(slug("My Bot - Python"), "my-bot-python");
    assert_eq!(slug("@scope/pkg"), "scope-pkg");
    assert_eq!(slug("..."), "code");
}

#[test]
fn finds_the_source_behind_a_package_entry() {
    let files: HashSet<&str> = ["web/src/index.ts", "web/cli.js"].into_iter().collect();
    let r = |spec: &str| resolve_js_entry(&files, "web", spec);
    assert_eq!(r("./dist/index.js").as_deref(), Some("web/src/index.ts"));
    assert_eq!(r("cli.js").as_deref(), Some("web/cli.js"));
    assert_eq!(r("../other.js"), None);
    assert_eq!(r("missing.js"), None);
}

#[test]
fn reads_package_json() {
    let p = parse_package_json(
        r#"{"name":"shop","description":"A shop.","main":"dist/index.js",
                "bin":{"shop":"./cli.js"},"scripts":{"start":"node server.js","test":"vitest"}}"#,
    );
    assert_eq!(p.name, "shop");
    assert_eq!(p.entries, ["dist/index.js", "./cli.js", "server.js"]);
    assert_eq!(p.scripts, ["start", "test"]);
    assert!(parse_package_json("not json").name.is_empty());
}

#[test]
fn matches_declared_packages_as_whole_words() {
    let unit = |text: &str| Unit {
        name: "u".into(),
        package: "u".into(),
        slug: "u".into(),
        dir: String::new(),
        description: String::new(),
        deps: Vec::new(),
        has_lib: false,
        has_bin: false,
        language: Language::Python,
        manifests: vec![Manifest {
            path: "requirements.txt".into(),
            text: text.into(),
        }],
        root: None,
        strip: 0,
        entries: Vec::new(),
        scripts: Vec::new(),
        tests: false,
        pm: None,
        lock: None,
    };
    assert_eq!(
        unit("Requests>=2\n").declares("requests"),
        ["requirements.txt"]
    );
    assert!(unit("requests-oauthlib\n").declares("requests").is_empty());
}

#[test]
fn recognises_csharp_test_files() {
    for path in [
        "tests/Core.Tests/EngineTests.cs",
        "src/Core.Tests/Engine.cs",
        "src/Core.UnitTests/Sub/Engine.cs",
        "src/Core/EngineTest.cs",
        "src/Core/EngineTests.cs",
    ] {
        assert!(is_test_file(path), "{path}");
    }
    for path in [
        "src/Core/Engine.cs",
        "src/Core.Testing/Engine.cs",
        "src/Tests.cs.txt",
        "src/Latest/Engine.cs",
    ] {
        assert!(!is_test_file(path), "{path}");
    }
    for name in [
        "Fact",
        "Xunit.Fact",
        "TheoryAttribute",
        "TestMethod",
        "Test",
    ] {
        assert!(is_csharp_test_attribute(name), "{name}");
    }
    for name in ["Obsolete", "Factory", "TestData"] {
        assert!(!is_csharp_test_attribute(name), "{name}");
    }
}

#[test]
fn reads_the_xml_of_project_files() {
    let xml = r#"<Project><ItemGroup>
  <PackageReference Include="Serilog" Version="4.2.0" />
  <PackageReferenceGroup Include="no" />
  <PackageReference Include='xunit.v3'>
    <Version>3.2.2</Version>
  </PackageReference>
</ItemGroup><Description> A  thing. </Description></Project>"#;
    let found = xml_elements(xml, "PackageReference");
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(
        xml_attribute(found[0].0, "Include").as_deref(),
        Some("Serilog")
    );
    assert_eq!(
        xml_attribute(found[0].0, "Version").as_deref(),
        Some("4.2.0")
    );
    assert_eq!(
        xml_attribute(found[1].0, "Include").as_deref(),
        Some("xunit.v3")
    );
    assert_eq!(xml_element(found[1].1, "Version"), Some("3.2.2"));
    assert_eq!(xml_element(xml, "Description"), Some("A  thing."));
    // `Include` is not `IncludeAssets`.
    assert_eq!(
        xml_attribute(r#" IncludeAssets="all" Include="X""#, "Include").as_deref(),
        Some("X")
    );
    assert_eq!(
        resolve_relative("tests/Core.Tests", r"..\..\src\Core\Core.csproj").as_deref(),
        Some("src/Core/Core.csproj")
    );
    assert_eq!(resolve_relative("a", "../../b"), None);
}

fn discovery(files: &[(&str, &str)]) -> Units {
    let dir = tempfile::tempdir().unwrap();
    for (rel, text) in files {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let facts = cl_parse::scan_repo(dir.path()).unwrap();
    let root = dir.path().to_path_buf();
    discover(&facts, "repo", &|path| {
        std::fs::read_to_string(root.join(path)).ok()
    })
}

#[test]
fn a_csharp_project_is_a_unit() {
    let units = discovery(&[
        (
            "Directory.Packages.props",
            "<Project><ItemGroup><PackageVersion Include=\"Serilog\" Version=\"4.2.0\" /></ItemGroup></Project>",
        ),
        (
            "src/Core/Core.csproj",
            "<Project><PropertyGroup><Description>The core.</Description></PropertyGroup><ItemGroup><PackageReference Include=\"Serilog\" /></ItemGroup></Project>",
        ),
        ("src/Core/packages.lock.json", "{}"),
        (
            "src/Core/Engine.cs",
            "namespace Acme.Core;\n\npublic class Engine { public void Run() { } }\n",
        ),
        (
            "src/App/App.csproj",
            "<Project><ItemGroup><ProjectReference Include=\"..\\Core\\Core.csproj\" /></ItemGroup></Project>",
        ),
        (
            "src/App/Program.cs",
            "using Acme.Core;\n\nnamespace Acme.App;\n\ninternal static class Program\n{\n    public static int Main(string[] args)\n    {\n        new Engine().Run();\n        return 0;\n    }\n}\n",
        ),
        ("src/Other/Other.csproj", "<Project />"),
        (
            "src/Other/Program.cs",
            "using Acme.Core;\nnew Engine().Run();\n",
        ),
        ("src/Many/Many.csproj", "<Project />"),
        (
            "src/Many/Entries.cs",
            "namespace Acme.Many;\n\npublic class A { static void Main() { } }\npublic class B { public static async Task<int> Main(string[] args) => 0; }\npublic class C { private static void Main(string[] a, int b) { } }\n",
        ),
        (
            "tests/Core.Tests/Core.Tests.csproj",
            "<Project><ItemGroup><ProjectReference Include=\"..\\..\\src\\Core\\Core.csproj\" /><PackageReference Include=\"xunit.v3\" /></ItemGroup></Project>",
        ),
        (
            "tests/Core.Tests/EngineTests.cs",
            "namespace Acme.Core.Tests;\n\npublic class EngineTests\n{\n    [Fact]\n    public void Runs() { new Acme.Core.Engine().Run(); }\n}\n",
        ),
        (
            "src/Core/Spec.cs",
            "namespace Acme.Core;\n\npublic class Spec { [Fact] public void Holds() { } }\n",
        ),
    ]);
    let names: Vec<&str> = units.list.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["app", "core", "many", "other", "core-tests"]);

    let core = units.by_name("core").unwrap();
    assert_eq!(core.language, Language::CSharp);
    assert_eq!(core.package, "Core");
    assert_eq!(core.dir, "src/Core");
    assert_eq!(core.description, "The core.");
    assert!(!core.tests && core.entries.is_empty() && !core.has_bin);
    let manifests: Vec<&str> = core.manifests.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(
        manifests,
        ["src/Core/Core.csproj", "Directory.Packages.props"]
    );
    assert_eq!(
        core.lock.as_ref().unwrap().path,
        "src/Core/packages.lock.json"
    );

    // A project depends on the projects it references.
    assert_eq!(units.by_name("app").unwrap().deps, ["core"]);
    assert_eq!(units.by_name("core-tests").unwrap().deps, ["core"]);
    assert!(core.deps.is_empty());

    // A static `Main` of either shape, or top-level statements.
    let app = units.by_name("app").unwrap();
    assert_eq!(
        app.entries,
        [Entry {
            symbol: "Acme::App::Program::Main".into(),
            declared: true
        }]
    );
    let other = units.by_name("other").unwrap();
    assert_eq!(other.entries[0].symbol, "src::Other::Main");
    let many = units.by_name("many").unwrap();
    let many_entries: Vec<&str> = many.entries.iter().map(|e| e.symbol.as_str()).collect();
    assert_eq!(many_entries, ["Acme::Many::A::Main", "Acme::Many::B::Main"]);
    assert!(!many.entries[0].declared);

    // A project of tests is a unit, and its code is test code, so is the
    // file of a test in a project that is no test project.
    assert!(units.by_name("core-tests").unwrap().tests);
    assert!(units.by_name("core-tests").unwrap().entries.is_empty());
    assert!(units.is_test("tests/Core.Tests/EngineTests.cs"));
    assert!(units.is_test("src/Core/Spec.cs"));
    assert!(!units.is_test("src/Core/Engine.cs"));
    assert_eq!(units.of_file("src/App/Program.cs").unwrap().name, "app");
}

#[test]
fn csharp_files_without_a_project_are_grouped_by_namespace() {
    let units = discovery(&[
        (
            "a/One.cs",
            "namespace Acme.Util;\n\npublic class One { void Go() { } }\n",
        ),
        (
            "b/Two.cs",
            "namespace Acme.Util;\n\npublic class Two { void Go() { } }\n",
        ),
    ]);
    assert_eq!(units.list.len(), 1);
    assert_eq!(units.list[0].package, "Acme.Util");
    assert!(units.list[0].manifests.is_empty());
}

#[test]
fn a_project_that_names_no_reference_depends_on_what_it_imports() {
    let units = discovery(&[
        ("src/Core/Core.csproj", "<Project />"),
        (
            "src/Core/Engine.cs",
            "namespace Acme.Core;\n\npublic class Engine { public void Run() { } }\n",
        ),
        ("src/App/App.csproj", "<Project />"),
        (
            "src/App/Use.cs",
            "using Acme.Core;\nnamespace Acme.App;\n\npublic class Use { void Go() { new Engine().Run(); } }\n",
        ),
    ]);
    assert_eq!(units.by_name("app").unwrap().deps, ["core"]);
}

#[test]
fn recognises_go_test_files() {
    for path in [
        "internal/store/store_test.go",
        "store_test.go",
        "internal/store/testdata/fixture.go",
    ] {
        assert!(is_test_file(path), "{path}");
    }
    for path in [
        "internal/store/store.go",
        "internal/store/testing_helpers.go",
        "internal/contest.go",
    ] {
        assert!(!is_test_file(path), "{path}");
    }
    // `testdata` is the Go tool's, no other language's.
    assert!(!is_test_file("data/testdata/fixture.py"));
}

/// A Go repository of four modules, one of them the repository itself.
fn go_repo() -> Units {
    discovery(&[
        (
            "go.mod",
            "module github.com/acme/app/v2

go 1.22

require github.com/acme/shared v1.0.0
require github.com/spf13/cobra v1.8.0
",
        ),
        (
            "go.sum",
            "github.com/spf13/cobra v1.8.0 h1:x=
",
        ),
        (
            "go.work",
            "go 1.22
use (
	.
	./shared
)
",
        ),
        (
            "cmd/app/main.go",
            "package main

import \"github.com/acme/app/v2/internal/store\"

func main() { store.New() }
",
        ),
        (
            "cmd/worker/main.go",
            "package main

func main() {}

func helper() {}
",
        ),
        (
            "cmd/worker/main_test.go",
            "package main

func main2() {}
",
        ),
        (
            "internal/store/store.go",
            "package store

func New() int { return 1 }

func main() {}
",
        ),
        (
            "internal/store/store_test.go",
            "package store

func TestNew() {}
",
        ),
        (
            "internal/store/testdata/fixture.go",
            "package fixture

func Fixture() {}
",
        ),
        (
            "shared/go.mod",
            "module github.com/acme/shared
",
        ),
        (
            "shared/shared.go",
            "package shared

func Shared() {}
",
        ),
        (
            "tools/gen/go.mod",
            "module example.com/gen

require github.com/acme/app/v2 v2.0.0

replace github.com/acme/app/v2 => ../..
",
        ),
        (
            "tools/gen/main.go",
            "package main

func main() {}
",
        ),
        (
            "other/go.mod",
            "module example.com/other
",
        ),
        (
            "other/other.go",
            "package other

import \"github.com/acme/shared\"

func Other() { shared.Shared() }
",
        ),
    ])
}

#[test]
fn a_go_module_is_a_unit() {
    let units = go_repo();
    go_unit_is_named_from_its_module(&units);
    go_programs_are_entries(&units);
    go_modules_depend_on_each_other(&units);
}

fn go_unit_is_named_from_its_module(units: &Units) {
    let names: Vec<&str> = units.list.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["app", "other", "shared", "gen"]);

    let app = units.by_name("app").unwrap();
    // Named from the module path, without its major version.
    assert_eq!(app.package, "app");
    assert_eq!(app.language, Language::Go);
    assert_eq!(app.dir, "");
    let manifests: Vec<&str> = app.manifests.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(manifests, ["go.mod", "go.work"]);
    assert_eq!(app.lock.as_ref().unwrap().path, "go.sum");
    assert_eq!(app.description, "");
    // The `cmd` folders belong to the module's unit.
    assert!(
        units
            .of_file("cmd/app/main.go")
            .is_some_and(|u| u.name == "app")
    );
    assert!(
        units
            .of_file("internal/store/store.go")
            .is_some_and(|u| u.name == "app")
    );
    // No `.go` file at the module's root: no package stands for the module.
    assert_eq!(app.root, None);
    assert_eq!(app.strip, 4);
}

fn go_programs_are_entries(units: &Units) {
    let app = units.by_name("app").unwrap();
    // Two programs, neither one the module's own way in; a `main` that
    // is not in `package main`, and one in a test file, start nothing.
    let entries: Vec<(&str, bool)> = app
        .entries
        .iter()
        .map(|e| (e.symbol.as_str(), e.declared))
        .collect();
    assert_eq!(
        entries,
        [
            ("github_com::acme::app::v2::cmd::app::main", false),
            ("github_com::acme::app::v2::cmd::worker::main", false),
        ]
    );
    assert!(app.has_bin);
    let generator = units.by_name("gen").unwrap();
    assert_eq!(generator.entries.len(), 1);
    assert!(generator.entries[0].declared);
    assert!(units.by_name("shared").unwrap().entries.is_empty());
}

fn go_modules_depend_on_each_other(units: &Units) {
    let generator = units.by_name("gen").unwrap();
    // The workspace file is a build file of the modules it lists, and of
    // no other.
    let shared: Vec<&str> = units
        .by_name("shared")
        .unwrap()
        .manifests
        .iter()
        .map(|m| m.path.as_str())
        .collect();
    assert_eq!(shared, ["shared/go.mod", "go.work"]);
    assert_eq!(generator.manifests.len(), 1);

    // `require` and a `replace` by a folder name another module of the
    // repository; a module that names none is read from its imports.
    assert_eq!(units.by_name("app").unwrap().deps, ["shared"]);
    assert_eq!(generator.deps, ["app"]);
    assert_eq!(units.by_name("other").unwrap().deps, ["shared"]);

    // The fixtures of the Go tool are test code.
    assert!(is_test_file("internal/store/testdata/fixture.go"));
}

#[test]
fn go_files_without_a_module_are_grouped_by_their_top_folder() {
    let units = discovery(&[
        (
            "tools/gen/main.go",
            "package main

func main() {}
",
        ),
        (
            "tools/gen/util.go",
            "package main

func util() {}
",
        ),
    ]);
    assert_eq!(units.list.len(), 1);
    assert_eq!(units.list[0].package, "tools.gen");
    assert!(units.list[0].manifests.is_empty());
    assert_eq!(units.list[0].entries.len(), 1);
}

#[test]
fn recognises_kotlin_test_files() {
    for path in [
        "src/test/kotlin/com/acme/AppTest.kt",
        "src/commonTest/kotlin/com/acme/Shared.kt",
        "src/jvmTest/kotlin/com/acme/Shared.kt",
        "app/src/androidTest/kotlin/Instrumented.kt",
        "src/main/kotlin/com/acme/AppTests.kt",
        "src/main/kotlin/com/acme/AppIT.kt",
        "src/main/kotlin/com/acme/UserSpec.kt",
    ] {
        assert!(is_test_file(path), "{path}");
        assert!(is_jvm_test_file(path), "{path}");
    }
    for path in [
        "src/main/kotlin/com/acme/App.kt",
        "src/commonMain/kotlin/com/acme/App.kt",
        "src/jvmMain/kotlin/com/acme/App.kt",
        "src/main/kotlin/com/acme/Contest.kt",
        "src/Test/kotlin/com/acme/App.kt",
    ] {
        assert!(!is_test_file(path), "{path}");
    }
    // A Java repository's notes do not change: the source sets of tests
    // are the test map's to know for a Java file.
    assert!(!is_test_file("src/integrationTest/java/com/acme/Flow.java"));
    assert!(is_jvm_test_file(
        "src/integrationTest/java/com/acme/Flow.java"
    ));
    assert!(is_jvm_test_file("src/test/java/com/acme/AppTest.java"));
    assert!(!is_jvm_test_file("src/main/java/com/acme/App.java"));
}

#[test]
fn a_gradle_module_of_java_and_kotlin_is_one_unit() {
    let units = discovery(&[
        ("settings.gradle.kts", "include(\"app\", \"lib\")\n"),
        ("gradle/libs.versions.toml", "[libraries]\n"),
        ("app/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
        (
            "app/src/main/kotlin/com/acme/app/Main.kt",
            "package com.acme.app

import com.acme.store.Cart

fun main(args: Array<String>) {
    Cart().checkout()
}
",
        ),
        (
            "app/src/main/kotlin/com/acme/app/Tool.kt",
            "package com.acme.app

object Tool {
    @JvmStatic
    fun main(args: Array<String>) {}

    fun run() {}
}
",
        ),
        (
            "app/src/main/kotlin/com/acme/app/Other.kt",
            "package com.acme.other

fun main(x: Int) {}

fun helper() {}
",
        ),
        (
            "app/src/main/kotlin/com/acme/app/Hidden.kt",
            "package com.acme.hidden

private fun main() {}
",
        ),
        (
            "app/src/main/java/com/acme/store/Cart.java",
            "package com.acme.store;

public class Cart {
    public void checkout() {}
}
",
        ),
        (
            "app/src/test/kotlin/com/acme/app/MainTest.kt",
            "package com.acme.app.tests

fun main() {}
",
        ),
        ("lib/build.gradle", "plugins { id 'java' }\n"),
        (
            "lib/src/main/java/com/acme/lib/Util.java",
            "package com.acme.lib;

public class Util {
    public static String shout(String s) { return s; }
}
",
        ),
    ]);
    assert_eq!(
        units.list.len(),
        2,
        "{:?}",
        units.list.iter().map(|u| &u.name).collect::<Vec<_>>()
    );
    let app = units.by_name("app").unwrap();
    // Two Kotlin files for every Java file: the unit is Kotlin.
    assert_eq!(app.language, Language::Kotlin);
    assert_eq!(app.dir, "app");
    assert_eq!(
        app.manifests
            .iter()
            .map(|m| m.path.as_str())
            .collect::<Vec<_>>(),
        ["app/build.gradle.kts"]
    );
    assert_eq!(
        units
            .of_file("app/src/main/java/com/acme/store/Cart.java")
            .map(|u| u.name.as_str()),
        Some("app")
    );
    // The version catalog stands where a lock file does.
    assert_eq!(app.lock.as_ref().unwrap().path, "gradle/libs.versions.toml");
    // A top-level `main`, an `@JvmStatic` one, and none that takes
    // another parameter, is private or sits in a test.
    let entries: Vec<&str> = app.entries.iter().map(|e| e.symbol.as_str()).collect();
    assert_eq!(
        entries,
        ["com::acme::app::Tool::main", "com::acme::app::main"]
    );
    assert!(!app.entries[0].declared);
    // A module of Java alone is as it was: no catalog, Java.
    let lib = units.by_name("lib").unwrap();
    assert_eq!(lib.language, Language::Java);
    assert!(lib.lock.is_none());
}

#[test]
fn recognises_c_and_cpp_test_files() {
    for path in [
        "tests/list.c",
        "test/unit/a.cpp",
        "src/list_test.c",
        "src/list_test.cc",
        "src/test_list.cpp",
        "src/list_tests.cpp",
        "src/ListTest.cpp",
        "src/ListTests.cxx",
    ] {
        assert!(is_test_file(path), "{path}");
    }
    for path in [
        "src/list.c",
        "src/latest.cpp",
        "src/Test.cpp",
        // Headers are named for what they declare; a header called
        // `...Test.h` is a helper of tests, not a test.
        "src/ListTest.h",
        "src/attest.h",
    ] {
        assert!(!is_test_file(path), "{path}");
    }
}

#[test]
fn cmake_targets_are_the_units_of_c_code() {
    let units = discovery(&[
        (
            "CMakeLists.txt",
            "project(demo)\nadd_subdirectory(core)\nadd_subdirectory(app)\nadd_subdirectory(tests)\nfind_package(ZLIB)\n",
        ),
        (
            "core/CMakeLists.txt",
            "add_library(core src/list.c src/map.c)\ntarget_include_directories(core PUBLIC include)\n",
        ),
        ("core/include/core/list.h", "int list_len(void);\n"),
        (
            "core/src/list.c",
            "#include \"core/list.h\"\nint list_len(void) { return 0; }\n",
        ),
        ("core/src/map.c", "int map_len(void) { return 1; }\n"),
        (
            "app/CMakeLists.txt",
            "add_executable(demo main.c)\ntarget_link_libraries(demo core)\n",
        ),
        (
            "app/main.c",
            "#include \"core/list.h\"\nint main(void) { return list_len(); }\n",
        ),
        (
            "tests/CMakeLists.txt",
            "add_executable(core_tests list_test.cpp)\ntarget_link_libraries(core_tests core GTest::gtest_main)\ngtest_discover_tests(core_tests)\n",
        ),
        (
            "tests/list_test.cpp",
            "#include \"core/list.h\"\nTEST(List, Len) { list_len(); }\n",
        ),
        ("vcpkg.json", "{\"dependencies\": [\"zlib\"]}"),
        ("conanfile.txt", "[requires]\nzlib/1.3.1\n"),
        ("conan.lock", "{\"requires\": [\"zlib/1.3.1#aa\"]}"),
        ("CMakePresets.json", "{\"version\": 3}"),
    ]);
    let names: Vec<&str> = units.list.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["demo", "core"]);
    let core = units.by_name("core").unwrap();
    assert_eq!(core.language, Language::C);
    assert!(core.has_lib && !core.has_bin);
    assert_eq!(core.dir, "core");
    // The header sits in the unit of the source that includes it.
    assert_eq!(
        units
            .of_file("core/include/core/list.h")
            .map(|u| u.name.as_str()),
        Some("core")
    );
    let manifests: Vec<&str> = core.manifests.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(
        manifests,
        [
            "core/CMakeLists.txt",
            "CMakePresets.json",
            "vcpkg.json",
            "conanfile.txt"
        ]
    );
    assert_eq!(core.lock.as_ref().unwrap().path, "conan.lock");
    // A program, its entry, and the library it links.
    let app = units.by_name("demo").unwrap();
    assert!(app.has_bin && !app.has_lib);
    assert_eq!(app.deps, ["core"]);
    assert_eq!(app.entries.len(), 1);
    assert_eq!(app.entries[0].symbol, "app::main::main");
    assert!(app.entries[0].declared);
    // The test executable is registered with CTest: its files are test
    // code, and it has no notes about its code.
    assert!(units.is_test("tests/list_test.cpp"));
    assert!(!units.is_test("core/src/list.c"));
    assert!(
        units.list.iter().all(|u| u.name != "core_tests")
            || units.by_name("core_tests").unwrap().tests
    );
}

#[test]
fn c_files_without_cmake_are_grouped_by_folder() {
    let units = discovery(&[
        ("src/main.c", "int main(void) { return 0; }\n"),
        (
            "src/net/socket.c",
            "#include \"socket.h\"\nint open_socket(void) { return 1; }\n",
        ),
        ("src/net/socket.h", "int open_socket(void);\n"),
        ("src/net/pool.c", "int pool(void) { return 2; }\n"),
        ("src/db/store.c", "int store(void) { return 3; }\n"),
        ("libs/zip/zip.c", "int zip(void) { return 4; }\n"),
        ("libs/zip/zip.h", "int zip(void);\n"),
        ("libs/zip/zip_extra.c", "int extra(void) { return 5; }\n"),
    ]);
    let mut names: Vec<&str> = units.list.iter().map(|u| u.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["db", "net", "root-c", "zip"]);
    // A header and its source are in one unit.
    assert_eq!(
        units.of_file("src/net/socket.h").map(|u| u.name.as_str()),
        Some("net")
    );
    assert_eq!(
        units.of_file("src/net/pool.c").map(|u| u.name.as_str()),
        Some("net")
    );
    assert_eq!(units.of_file("src/main.c").unwrap().entries.len(), 1);
    assert_eq!(units.by_name("net").unwrap().manifests, []);
    assert!(!units.by_name("net").unwrap().has_bin);
}

#[test]
fn a_unit_may_hold_both_c_and_cpp() {
    let units = discovery(&[
        ("CMakeLists.txt", "add_library(mixed a.c b.cpp)\n"),
        ("a.c", "int a(void) { return 1; }\n"),
        ("b.cpp", "int b() { return 2; }\n"),
        ("b2.cpp", "int b2() { return 3; }\n"),
    ]);
    let unit = units.by_name("mixed").unwrap();
    // The language with more files names the unit.
    assert_eq!(unit.language, Language::Cpp);
    assert_eq!(units.list.len(), 1);
    assert_eq!(
        units.of_file("b2.cpp").map(|u| u.name.as_str()),
        Some("mixed")
    );
}

#[test]
fn a_vendored_tree_has_no_unit() {
    let units = discovery(&[
        ("src/a.c", "int a(void) { return 1; }\n"),
        ("third_party/zlib/z.c", "int z(void) { return 2; }\n"),
    ]);
    assert!(units.of_file("third_party/zlib/z.c").is_none());
    assert!(units.of_file("src/a.c").is_some());
}

#[test]
fn the_app_is_the_program_with_a_window_that_most_of_the_code_is_in() {
    let krate = |name: &str, dir: &str, bin: bool, deps: &[&str]| cl_parse::CrateInfo {
        name: name.replace('-', "_"),
        package: name.into(),
        dir: dir.into(),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        has_bin: bin,
        has_lib: !bin,
        description: String::new(),
        code_deps: Vec::new(),
        lib_path: None,
    };
    let named = |crates: Vec<cl_parse::CrateInfo>| {
        let facts = RepoFacts {
            crates,
            ..Default::default()
        };
        main_program(&discover(&facts, "repo", &|_| None)).map(|unit| unit.name.clone())
    };
    let base = krate("base", "crates/base", false, &[]);
    let wiki = krate("wiki", "crates/wiki", false, &["base"]);
    // The server is built from more, and nobody sees it.
    let server = krate("server", "crates/server", true, &["wiki", "base"]);
    let app = krate("my-app", "crates/my-app", true, &["gpui-kit", "base"]);
    let tray = krate("a-tray", "crates/a-tray", true, &["gpui"]);
    let bench = krate("bench", "benches/all", true, &["gpui", "wiki", "base"]);
    assert_eq!(
        named(vec![
            base.clone(),
            wiki.clone(),
            server.clone(),
            app,
            tray,
            bench
        ])
        .as_deref(),
        Some("my_app")
    );
    // An app that has its window from a part of its own, beside a small
    // program that shows the widgets.
    let ui = krate("ui", "crates/ui", false, &["gpui"]);
    let through = krate("desk", "crates/desk", true, &["ui", "wiki"]);
    let gallery = krate("a-gallery", "crates/a-gallery", true, &["gpui"]);
    let all = vec![base.clone(), wiki.clone(), ui, through, gallery];
    assert_eq!(named(all).as_deref(), Some("desk"));
    // Without a window it is the one built from the most.
    let cli = krate("cli", "crates/cli", true, &["base"]);
    assert_eq!(
        named(vec![base.clone(), wiki, cli, server]).as_deref(),
        Some("server")
    );
    assert_eq!(named(vec![base]), None);
}
