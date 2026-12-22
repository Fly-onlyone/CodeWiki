//! Test map and impacted tests on a fixture workspace.

mod support;

use std::fs;
use std::path::Path;

use cl_index::Index;
use cl_wiki::service;
use cl_wiki::testmap::{self, TestKind};

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// `util.rs` (unit tests) <- `area.rs` <- `tests/area.rs` and `app/main.rs`
/// (unit test); `lonely.rs` is used and tested by nothing.
fn fixture() -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(r, "crates/lib/Cargo.toml", "[package]\nname = \"shapes\"\n");
    write(
        r,
        "crates/lib/src/lib.rs",
        "pub mod area;\npub mod lonely;\npub mod util;\n",
    );
    write(
        r,
        "crates/lib/src/util.rs",
        "pub fn square(x: f64) -> f64 { x * x }\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn squares() {\n        assert_eq!(square(3.0), 9.0);\n    }\n}\n",
    );
    write(
        r,
        "crates/lib/src/area.rs",
        "use crate::util::square;\n\npub fn of_square(side: f64) -> f64 { square(side) }\n",
    );
    write(r, "crates/lib/src/lonely.rs", "pub fn nobody() {}\n");
    write(
        r,
        "crates/lib/tests/area.rs",
        "use shapes::area::of_square;\n\n#[test]\nfn square_area() {\n    assert_eq!(of_square(2.0), 4.0);\n}\n\n#[test]\nfn zero_side() {\n    assert_eq!(of_square(0.0), 0.0);\n}\n\nfn helper() {}\n",
    );
    write(
        r,
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\n[dependencies]\nshapes = { path = \"../lib\" }\n",
    );
    write(
        r,
        "crates/app/src/main.rs",
        "use shapes::area::of_square;\n\nfn main() {\n    let _ = of_square(1.0);\n}\n\n#[cfg(test)]\nmod tests {\n    #[tokio::test]\n    async fn runs() {}\n}\n",
    );
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    service::reindex(r, &mut index).unwrap();
    (dir, index)
}

#[test]
fn maps_tests_to_the_files_they_reach() {
    let (dir, index) = fixture();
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
            ("crates/app/src/main.rs", TestKind::Unit, vec!["runs"]),
            ("crates/lib/src/util.rs", TestKind::Unit, vec!["squares"]),
            (
                "crates/lib/tests/area.rs",
                TestKind::Integration,
                vec!["square_area", "zero_side"]
            ),
        ]
    );
    assert_eq!(map.test_files[1].tests[0].line, 8);
    assert_eq!(
        map.test_files[2].command,
        "cargo test -p shapes --test area"
    );

    let file = |path: &str| map.files.iter().find(|f| f.path == path).unwrap();
    let area = file("crates/lib/src/area.rs");
    assert_eq!(area.unit_tests, 0);
    assert_eq!(
        area.direct.to_vec(),
        ["crates/app/src/main.rs", "crates/lib/tests/area.rs"]
    );
    let util = file("crates/lib/src/util.rs");
    assert_eq!(util.unit_tests, 1);
    assert!(util.direct.is_empty(), "{util:?}");
    assert_eq!(
        util.indirect,
        ["crates/app/src/main.rs", "crates/lib/tests/area.rs"]
    );
    // Test files are not listed as code to be tested.
    assert!(map.files.iter().all(|f| !f.path.contains("/tests/")));
    // `lib.rs` only declares modules, so it is not reported.
    assert_eq!(map.untested, ["crates/lib/src/lonely.rs"]);
}

#[test]
fn lists_the_tests_a_change_can_break() {
    let (dir, index) = fixture();
    let changed = ["crates\\lib\\src\\util.rs".to_string()];
    let impact = testmap::impacted_tests(dir.path(), &index, &changed).unwrap();

    assert_eq!(impact.changed, ["crates/lib/src/util.rs"]);
    let rows: Vec<(&str, u32)> = impact
        .test_files
        .iter()
        .map(|t| (t.path.as_str(), t.distance))
        .collect();
    assert_eq!(
        rows,
        [
            ("crates/lib/src/util.rs", 0),
            ("crates/app/src/main.rs", 2),
            ("crates/lib/tests/area.rs", 2),
        ],
        "nearest first"
    );
    assert_eq!(impact.tests_total, 4);
    assert_eq!(
        impact.commands,
        [
            "cargo test -p shapes --lib util::",
            "cargo test -p app --bins",
            "cargo test -p shapes --test area",
        ]
    );
    assert_eq!(impact.test_files[2].tests, ["square_area", "zero_side"]);
    assert_eq!(impact.test_files[2].because, ["crates/lib/src/util.rs"]);
    assert!(impact.untested_changes.is_empty());

    // A change nothing depends on, a changed test file, and a non-source file.
    let changed = [
        "crates/lib/src/lonely.rs".to_string(),
        "crates/lib/tests/area.rs".to_string(),
        "README.md".to_string(),
    ];
    let impact = testmap::impacted_tests(dir.path(), &index, &changed).unwrap();
    assert_eq!(impact.test_files.len(), 1);
    assert_eq!(impact.test_files[0].path, "crates/lib/tests/area.rs");
    assert_eq!(impact.test_files[0].distance, 0);
    assert_eq!(impact.untested_changes, ["crates/lib/src/lonely.rs"]);

    let none = testmap::impacted_tests(dir.path(), &index, &[]).unwrap();
    assert!(none.test_files.is_empty() && none.commands.is_empty());
}

/// Two test projects over one library: `Core.Tests` runs under VSTest, where
/// `--filter` names classes, `Mtp.Tests` has no VSTest host and runs whole.
fn csharp_fixture() -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Acme.slnx", "<Solution />\n");
    write(
        r,
        "src/Core/Core.csproj",
        "<Project Sdk=\"Microsoft.NET.Sdk\" />\n",
    );
    write(
        r,
        "src/Core/Helper.cs",
        "namespace Acme.Core;\n\npublic static class Helper\n{\n    public static int Twice(int x) => x * 2;\n}\n",
    );
    write(
        r,
        "src/Core/Engine.cs",
        "namespace Acme.Core;\n\npublic class Engine\n{\n    public int Run() => Helper.Twice(2);\n}\n",
    );
    write(
        r,
        "src/Core/Lonely.cs",
        "namespace Acme.Core;\n\npublic class Lonely\n{\n    public void Nobody() { }\n}\n",
    );
    write(
        r,
        "tests/Core.Tests/Core.Tests.csproj",
        "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"..\\..\\src\\Core\\Core.csproj\" /><PackageReference Include=\"Microsoft.NET.Test.Sdk\" /><PackageReference Include=\"xunit.v3\" /></ItemGroup></Project>\n",
    );
    write(
        r,
        "tests/Core.Tests/EngineTests.cs",
        "using Acme.Core;\n\nnamespace Acme.Core.Tests;\n\npublic class EngineTests\n{\n    [Fact]\n    public void Runs() { Assert.Equal(4, new Engine().Run()); }\n\n    [Theory]\n    [InlineData(1)]\n    public void Repeats(int n) { new Engine().Run(); }\n\n    public void NotATest() { }\n}\n",
    );
    write(
        r,
        "tests/Core.Tests/HelperTests.cs",
        "using Acme.Core;\n\nnamespace Acme.Core.Tests;\n\npublic class HelperTests\n{\n    [Fact]\n    public void Doubles() { Assert.Equal(4, Helper.Twice(2)); }\n}\n",
    );
    write(
        r,
        "tests/Mtp.Tests/Mtp.Tests.csproj",
        "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"..\\..\\src\\Core\\Core.csproj\" /><PackageReference Include=\"xunit.v3\" /></ItemGroup></Project>\n",
    );
    write(
        r,
        "tests/Mtp.Tests/EngineMtpTests.cs",
        "using Acme.Core;\n\nnamespace Acme.Mtp.Tests;\n\npublic class EngineMtpTests\n{\n    [Fact]\n    public void Runs() { new Engine().Run(); }\n}\n",
    );
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    service::reindex(r, &mut index).unwrap();
    (dir, index)
}

/// A Go module with a package that has an in-package test file and an external
/// test package, a package that imports it, one with ten tests, one with
/// none, and a second module in a folder of its own.
fn go_fixture() -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "go.mod", "module example.com/app\n\ngo 1.22\n");
    write(
        r,
        "store/store.go",
        "package store\n\ntype Store struct{ items map[string]string }\n\nfunc New() *Store { return &Store{items: map[string]string{}} }\n\nfunc (s *Store) Get(key string) string { return s.items[key] }\n",
    );
    write(
        r,
        "store/extra.go",
        "package store\n\nfunc Extra() int { return 1 }\n",
    );
    write(
        r,
        "store/store_test.go",
        "package store\n\nimport \"testing\"\n\nfunc TestMain(m *testing.M) { m.Run() }\n\nfunc TestNew(t *testing.T) { New() }\n\nfunc TestGet(t *testing.T) { New().Get(\"a\") }\n\nfunc testHelper(t *testing.T) {}\n\nfunc Testimony(t *testing.T) {}\n\nfunc BenchmarkNew(b *testing.B) { New() }\n\nfunc ExampleNew() { New() }\n\nfunc FuzzGet(f *testing.F) { New() }\n",
    );
    write(
        r,
        "store/cache_test.go",
        "package store_test\n\nimport (\n\t\"testing\"\n\n\t\"example.com/app/store\"\n)\n\nfunc TestCache(t *testing.T) { store.New() }\n",
    );
    write(
        r,
        "words/words.go",
        "package words\n\nimport \"example.com/app/store\"\n\nfunc Shout() { store.New() }\n",
    );
    write(
        r,
        "words/words_test.go",
        "package words\n\nimport \"testing\"\n\nfunc TestShout(t *testing.T) { Shout() }\n",
    );
    write(
        r,
        "lonely/lonely.go",
        "package lonely\n\nfunc Nobody() {}\n",
    );
    write(r, "many/many.go", "package many\n\nfunc Many() {}\n");
    let mut many = String::from("package many\n\nimport \"testing\"\n");
    for n in 0..10 {
        many.push_str(&format!("\nfunc TestMany{n}(t *testing.T) {{ Many() }}\n"));
    }
    write(r, "many/many_test.go", &many);
    write(r, "tools/gen/go.mod", "module example.com/gen\n");
    write(r, "tools/gen/gen.go", "package gen\n\nfunc Gen() {}\n");
    write(
        r,
        "tools/gen/gen_test.go",
        "package gen\n\nimport \"testing\"\n\nfunc TestGen(t *testing.T) { Gen() }\n\nfunc BenchmarkGen(b *testing.B) { Gen() }\n",
    );
    write(
        r,
        "tools/gen/bench_test.go",
        "package gen\n\nimport \"testing\"\n\nfunc BenchmarkOnly(b *testing.B) { Gen() }\n",
    );
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    service::reindex(r, &mut index).unwrap();
    (dir, index)
}

/// A Gradle build of three modules with Kotlin and Java side by side, a
/// Kotlin Multiplatform module, a module under a nested build, one with too
/// many test classes, and two Maven builds.
fn jvm_fixture() -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "settings.gradle.kts",
        "include(\"core\", \"app\", \"kmp\", \"wide\")\n",
    );
    write(r, "gradlew", "#!/bin/sh\n");
    write(r, "core/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    write(
        r,
        "core/src/main/java/com/acme/core/Money.java",
        "package com.acme.core;\n\npublic class Money {\n    public int cents() { return 1; }\n}\n",
    );
    write(
        r,
        "core/src/main/kotlin/com/acme/core/Prices.kt",
        "package com.acme.core\n\nfun total(m: Money): Int = m.cents() * 2\n",
    );
    write(
        r,
        "core/src/main/kotlin/com/acme/core/Cart.kt",
        "package com.acme.core\n\nclass Cart {\n    fun count(): Int = 0\n}\n",
    );
    write(
        r,
        "core/src/test/kotlin/com/acme/core/PricesTest.kt",
        "package com.acme.core\n\nimport org.junit.jupiter.api.Test\nimport org.junit.jupiter.params.ParameterizedTest\n\nclass PricesTest {\n    @Test\n    fun `totals a price`() {\n        total(Money())\n    }\n\n    @ParameterizedTest\n    fun totalsMany() {\n        total(Money())\n    }\n\n    fun helper() {}\n\n    @org.junit.jupiter.api.Nested\n    inner class Inner {\n        @Test\n        fun nested() {\n            total(Money())\n        }\n    }\n}\n",
    );
    write(
        r,
        "core/src/test/java/com/acme/core/MoneyTest.java",
        "package com.acme.core;\n\nimport org.junit.jupiter.api.RepeatedTest;\nimport org.junit.jupiter.api.Test;\n\nclass MoneyTest {\n    @Test\n    void cents() {\n        new Money().cents();\n    }\n\n    @RepeatedTest(3)\n    void repeated() {\n        new Money().cents();\n    }\n}\n",
    );
    write(
        r,
        "core/src/test/kotlin/com/acme/core/CartSpec.kt",
        "package com.acme.core\n\nimport io.kotest.core.spec.style.StringSpec\n\nclass CartSpec : StringSpec({\n    \"counts\" { Cart().count() }\n})\n",
    );
    write(r, "app/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    write(
        r,
        "app/src/main/kotlin/com/acme/app/App.kt",
        "package com.acme.app\n\nimport com.acme.core.Cart\n\nfun run(): Int = Cart().count()\n",
    );
    write(
        r,
        "app/src/test/kotlin/com/acme/app/AppTest.kt",
        "package com.acme.app\n\nimport kotlin.test.Test\n\nclass AppTest {\n    @Test\n    fun runs() { run() }\n}\n",
    );
    write(
        r,
        "kmp/build.gradle.kts",
        "plugins { kotlin(\"multiplatform\") }\n",
    );
    write(
        r,
        "kmp/src/commonMain/kotlin/com/acme/kmp/Shared.kt",
        "package com.acme.kmp\n\nfun shared(): Int = 1\n\nfun jvmOnly(): Int = 2\n",
    );
    write(
        r,
        "kmp/src/commonTest/kotlin/com/acme/kmp/SharedTest.kt",
        "package com.acme.kmp\n\nimport kotlin.test.Test\n\nclass SharedTest {\n    @Test\n    fun works() { shared() }\n}\n",
    );
    write(
        r,
        "kmp/src/jvmTest/kotlin/com/acme/kmp/JvmOnlyTest.kt",
        "package com.acme.kmp\n\nimport kotlin.test.Test\n\nclass JvmOnlyTest {\n    @Test\n    fun only() { jvmOnly() }\n}\n",
    );
    write(r, "wide/build.gradle", "plugins { id 'java' }\n");
    write(
        r,
        "wide/src/main/java/com/acme/wide/Wide.java",
        "package com.acme.wide;\n\npublic class Wide {\n    public static int wide() { return 1; }\n}\n",
    );
    for n in 0..9 {
        write(
            r,
            &format!("wide/src/test/java/com/acme/wide/Wide{n}Test.java"),
            &format!(
                "package com.acme.wide;\n\nimport org.junit.Test;\n\npublic class Wide{n}Test {{\n    @Test\n    public void wide() {{ Wide.wide(); }}\n}}\n"
            ),
        );
    }
    // A nested Gradle build without a wrapper.
    write(r, "plain/settings.gradle", "include 'lib'\n");
    write(r, "plain/lib/build.gradle", "plugins { id 'java' }\n");
    write(
        r,
        "plain/lib/src/main/java/com/acme/plain/Plain.java",
        "package com.acme.plain;\n\npublic class Plain {\n    public static int plain() { return 1; }\n}\n",
    );
    write(
        r,
        "plain/lib/src/test/java/com/acme/plain/PlainTest.java",
        "package com.acme.plain;\n\nimport org.junit.Test;\n\npublic class PlainTest {\n    @Test\n    public void plain() { Plain.plain(); }\n}\n",
    );
    // A Maven build of one module.
    write(
        r,
        "single/pom.xml",
        "<project><artifactId>single</artifactId></project>\n",
    );
    write(
        r,
        "single/src/main/java/com/acme/single/Calc.java",
        "package com.acme.single;\n\npublic class Calc {\n    public static int add() { return 1; }\n}\n",
    );
    write(
        r,
        "single/src/test/java/com/acme/single/CalcTest.java",
        "package com.acme.single;\n\nimport org.junit.Test;\n\npublic class CalcTest {\n    @Test\n    public void adds() { Calc.add(); }\n}\n",
    );
    // A Maven reactor, and a module of it.
    write(
        r,
        "reactor/pom.xml",
        "<project><modules><module>svc</module></modules></project>\n",
    );
    write(
        r,
        "reactor/svc/pom.xml",
        "<project><artifactId>svc</artifactId></project>\n",
    );
    write(
        r,
        "reactor/svc/src/main/java/com/acme/svc/Svc.java",
        "package com.acme.svc;\n\npublic class Svc {\n    public static int svc() { return 1; }\n}\n",
    );
    write(
        r,
        "reactor/svc/src/test/java/com/acme/svc/SvcTest.java",
        "package com.acme.svc;\n\nimport org.junit.jupiter.api.Test;\n\nclass SvcTest {\n    @Test\n    void svc() { Svc.svc(); }\n\n    @Test\n    void again() { Svc.svc(); }\n}\n",
    );
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    service::reindex(r, &mut index).unwrap();
    (dir, index)
}

/// A CMake project with GoogleTest registered through CTest, a library with
/// header and source apart, Catch2 and Boost.Test executables that CTest does
/// not know by test, a plain `add_test`, and a folder with no build file.
fn cpp_fixture() -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "CMakeLists.txt",
        "cmake_minimum_required(VERSION 3.20)\nproject(geo CXX)\nenable_testing()\nadd_subdirectory(src)\nadd_subdirectory(tests)\n",
    );
    write(
        r,
        "src/CMakeLists.txt",
        "add_library(geo geo/circle.cpp geo/area.cpp)\ntarget_include_directories(geo PUBLIC .)\n",
    );
    write(
        r,
        "src/geo/circle.hpp",
        "#pragma once\nnamespace geo { class Circle { public: double area() const; static Circle unit(); }; double square(double x); }\n",
    );
    write(
        r,
        "src/geo/circle.cpp",
        "#include \"geo/circle.hpp\"\nnamespace geo {\ndouble Circle::area() const { return 3.14 * square(1.0); }\nCircle Circle::unit() { return Circle(); }\n}\n",
    );
    write(
        r,
        "src/geo/area.cpp",
        "#include \"geo/circle.hpp\"\nnamespace geo { double square(double x) { return x * x; } }\n",
    );
    write(
        r,
        "src/geo/lonely.hpp",
        "#pragma once\ninline int nobody() { return 0; }\n",
    );
    write(
        r,
        "tests/CMakeLists.txt",
        "add_executable(geo_tests circle_test.cpp square_test.cpp)\ntarget_link_libraries(geo_tests geo GTest::gtest_main)\ngtest_discover_tests(geo_tests)\nadd_executable(catch_tests map_test.cpp)\ntarget_link_libraries(catch_tests geo Catch2::Catch2WithMain)\nadd_executable(boost_tests b_test.cpp)\ntarget_link_libraries(boost_tests geo)\nadd_executable(smoke_check check/smoke.cpp)\ntarget_link_libraries(smoke_check geo)\nadd_test(NAME smoke COMMAND smoke_check)\n",
    );
    write(
        r,
        "tests/circle_test.cpp",
        "#include <gtest/gtest.h>\n#include \"geo/circle.hpp\"\n\nTEST(Circle, Area) { EXPECT_GT(geo::Circle().area(), 0); }\nTEST_F(CircleFixture, Unit) { geo::Circle::unit(); }\nTEST_P(CircleParams, Sizes) { geo::Circle c; }\n",
    );
    write(
        r,
        "tests/square_test.cpp",
        "#include <gtest/gtest.h>\n#include \"geo/circle.hpp\"\n\nTEST(Square, Zero) { EXPECT_EQ(geo::square(0), 0); }\n",
    );
    write(
        r,
        "tests/map_test.cpp",
        "#include <catch2/catch_test_macros.hpp>\n#include \"geo/circle.hpp\"\n\nTEST_CASE(\"circle area\", \"[circle]\") { geo::Circle().area(); }\nTEST_CASE(\"unit circle\") { geo::Circle::unit(); }\n",
    );
    write(
        r,
        "tests/b_test.cpp",
        "#include <boost/test/unit_test.hpp>\n#include \"geo/circle.hpp\"\n\nBOOST_AUTO_TEST_CASE(squares) { geo::square(2); }\n",
    );
    write(
        r,
        "tests/check/smoke.cpp",
        "#include \"geo/circle.hpp\"\n\nint main() { return geo::square(1) > 0 ? 0 : 1; }\n",
    );
    // No build file at all: tests the repository cannot say how to run.
    write(r, "bare/list.c", "int list_len(void) { return 3; }\n");
    write(r, "bare/list.h", "int list_len(void);\n");
    write(
        r,
        "bare/list_test.c",
        "#include \"list.h\"\nTEST(List, Len) { list_len(); }\n",
    );
    // A Catch2 title may hold a comma.
    write(
        r,
        "bare/stack_test.cpp",
        "#include <catch2/catch_test_macros.hpp>\n#include \"list.h\"\n\nTEST_CASE(\"push, then pop\") { list_len(); }\n",
    );
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    service::reindex(r, &mut index).unwrap();
    (dir, index)
}

/// One package `demo` whose files sit at known steps from its test files:
/// `own.rs` holds tests of its own; `base.rs` <- `tests/near.rs`, and
/// <- `mid.rs` <- `tests/far.rs`, and <- `user.rs`, whose unit tests are no
/// test file; `deep.rs` <- `l1.rs` <- `l2.rs` <- `l3.rs` <- `tests/top.rs`;
/// `hub.rs` <- ten test files; `lonely.rs` is reached by nothing.
fn near_fixture() -> (tempfile::TempDir, Index) {
    let mut files: Vec<(String, String)> = vec![
        ("Cargo.toml".into(), "[package]\nname = \"demo\"\n".into()),
        (
            "src/lib.rs".into(),
            "pub mod base;\npub mod deep;\npub mod hub;\npub mod l1;\npub mod l2;\npub mod l3;\npub mod lonely;\npub mod mid;\npub mod own;\npub mod user;\n".into(),
        ),
        (
            "src/own.rs".into(),
            "pub fn own() -> u8 { 1 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {}\n\n    #[test]\n    fn two() {}\n}\n".into(),
        ),
        ("src/base.rs".into(), "pub fn base() -> u8 { 1 }\n".into()),
        (
            "src/mid.rs".into(),
            "use crate::base::base;\n\npub fn mid() -> u8 { base() }\n".into(),
        ),
        (
            "src/user.rs".into(),
            "use crate::base::base;\n\npub fn user() -> u8 { base() }\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn uses() {\n        assert_eq!(user(), 1);\n    }\n}\n".into(),
        ),
        (
            "tests/near.rs".into(),
            "use demo::base::base;\n\n#[test]\nfn near() {\n    assert_eq!(base(), 1);\n}\n".into(),
        ),
        (
            "tests/far.rs".into(),
            "use demo::mid::mid;\n\n#[test]\nfn far() {\n    assert_eq!(mid(), 1);\n}\n".into(),
        ),
        ("src/deep.rs".into(), "pub fn deep() -> u8 { 1 }\n".into()),
        (
            "src/l1.rs".into(),
            "use crate::deep::deep;\n\npub fn l1() -> u8 { deep() }\n".into(),
        ),
        (
            "src/l2.rs".into(),
            "use crate::l1::l1;\n\npub fn l2() -> u8 { l1() }\n".into(),
        ),
        (
            "src/l3.rs".into(),
            "use crate::l2::l2;\n\npub fn l3() -> u8 { l2() }\n".into(),
        ),
        (
            "tests/top.rs".into(),
            "use demo::l3::l3;\n\n#[test]\nfn top() {\n    assert_eq!(l3(), 1);\n}\n".into(),
        ),
        ("src/hub.rs".into(), "pub fn hub() -> u8 { 1 }\n".into()),
        ("src/lonely.rs".into(), "pub fn lonely() {}\n".into()),
    ];
    for n in 1..=10 {
        files.push((
            format!("tests/h{n:02}.rs"),
            format!(
                "use demo::hub::hub;\n\n#[test]\nfn h{n:02}() {{\n    assert_eq!(hub(), 1);\n}}\n"
            ),
        ));
    }
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    repo(&borrowed)
}

fn nearest(map: &testmap::TestMap, files: &[&str]) -> testmap::NearTests {
    let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
    map.nearest(&files)
}

/// An index of the files, written to a temporary folder.
fn repo(files: &[(&str, &str)]) -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    for (rel, text) in files {
        write(dir.path(), rel, text);
    }
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    service::reindex(dir.path(), &mut index).unwrap();
    (dir, index)
}

#[path = "testmap/c_cpp.rs"]
mod c_cpp;
#[path = "testmap/csharp_go.rs"]
mod csharp_go;
#[path = "testmap/js_py.rs"]
mod js_py;
#[path = "testmap/jvm.rs"]
mod jvm;
#[path = "testmap/near.rs"]
mod near;
