---
tags: [core, cl-wiki, module]
---

# Detect Module

> Telling test code and entry points from the rest, in the languages other than Rust.

## What it does

CodeLore must tell test code from product code, and find where a program starts, in languages other than Rust. Both depend on naming habits and folder layouts, and this module holds those rules. Its answers decide which files count as tests, which functions count as entry points (so they are not reported as dead code), and which files the test map considers.

## Source

- `crates/cl-wiki/src/units/detect.rs` — module `cl_wiki::units::detect`

## How it works

`is_test_file` is the main check. A path is test code when a folder is named `tests`, `test`, `__tests__`, `spec`, `e2e` or `testing`; when it is a Go file under `testdata`; when it is in a C# project folder like `Core.Tests`; or when its name fits a convention: `test_`, `_test`, `.test.`, `.spec.`, `conftest.py`, Java `Test`/`Tests`/`IT`, C# `Test`/`Tests`, Kotlin with `Spec` or in a test source set, and C or C++ names from `is_c_test_name`.

`is_jvm_test_file` goes further for the test map and also accepts Gradle source sets such as `src/commonTest`. `is_test_file` leaves them out for Java, because a Java repository's notes must not change.

Entry checks: `is_c_entry` accepts `main`, `wmain`, `WinMain` and `wWinMain` as free functions outside headers and tests. `is_kotlin_entry`, `is_csharp_entry` and `is_go_entry` do the same for their languages. For C and C# tests, `links_a_test_framework` checks CMake link names and `references_a_test_framework` checks a project file for `IsTestProject` or a test package.

## Items

- `const CSHARP_TEST_ATTRIBUTES: [&str; 11]` — attributes that make a C# method a test, under any test framework.
- `const CSHARP_TEST_PACKAGES: [&str; 5]` — packages whose reference makes a C# project a test project.
- `pub fn is_test_file(path: &str) -> bool` — true for a test file of a language other than Rust.
- `fn is_c_test_name(file: &str, stem: &str) -> bool` — A C or C++ file named like a test: `list_test.c`, `test_list.cpp`, `list_tests.cc`, `ListTest.cpp`, `ListTests.cpp`. A file in a `test` or `tests` folder is caught by its folder.
- `pub(super) fn is_c_entry(symbol: &Symbol) -> bool` — A C or C++ program's way in: `main`, `wmain`, `WinMain` or `wWinMain` in a source file. `DllMain` is not one: a library calls it, not a program.
- `const C_TEST_LIBRARIES: [&str; 12]` — libraries a CMake target links to run tests with.
- `pub(crate) fn links_a_test_framework(links: &[String]) -> bool` — true when a target links a test framework: `GTest::gtest_main`, `Catch2::Catch2WithMain`, `doctest::doctest`.
- `fn in_jvm_test_set(dirs: &[&str]) -> bool` — true for a folder of a Gradle source set of tests: `src/test`, and the ones that name their target, such as Kotlin Multiplatform's `src/commonTest`, `src/jvmTest` and Android's `src/androidTest`.
- `pub(crate) fn is_jvm_test_file(path: &str) -> bool` — true for a Java or Kotlin file of test code, the source sets of tests included. `is_test_file` leaves the sets of a Java file alone, since a Java repository's notes must not change; the test map looks further.
- `pub(crate) fn is_kotlin_entry(symbol: &Symbol) -> bool` — A Kotlin program's `main`: a function at the top of a file, or an `@JvmStatic` one of an `object` or a companion, taking no parameter or the arguments (`Array<String>`, or `vararg String`).
- `pub(crate) fn is_csharp_test_attribute(attribute: &str) -> bool` — true when `attribute` (as written: `Fact`, `Xunit.Fact`, `FactAttribute`) marks a C# test.
- `pub(super) fn is_test_name(name: &str) -> bool` — true for a C# project or folder named for its tests: `Core.Tests`.
- `pub(crate) fn references_a_test_framework(project: &str) -> bool` — true when a project file references a test framework or says it is a test project.
- `pub(super) fn is_csharp_entry(symbol: &Symbol) -> bool` — true for a C# program's way in: a static `Main` method that takes no arguments or the command line, or the top-level statements of a file.
- `pub(super) fn is_go_entry(symbol: &Symbol, symbols: &HashMap<&str, &Symbol>) -> bool` — true for a Go program's way in: `func main()` of a package called `main`.

## Depends on

- [[C Module]] — uses `ENTRY_NAMES`, `TEST_ATTR`
- [[Xml Module]] — uses `xml_attribute`, `xml_elements`
- [[Cfamily Module]] — uses `is_header`
- [[Symbol]] — uses `Symbol`

## Used by

- [[Units Module]] — from `go_modules_depend_on_each_other`, `recognises_c_and_cpp_test_files`, `recognises_csharp_test_files`, `recognises_go_test_files`
- [[Discover Module]] — from `add_group`, `c_tests_target`, `entries_of`, `register_files`
- [[Health Module]] — from `dead_code`, `is_test_symbol`
- [[Testmap Module]] — from `gather`, `old_go_package_edges`
- [[Csharp Module (testmap)]] — from `is_csharp_test`, `is_test_file`
- [[Go Module (testmap)]] — from `go_package_groups`, `is_test_file`
- [[Commands Module]] — from `python_commands`
- [[Repo]] — from `is_test`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`
- and 1 more

```sh
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The testmap tests are the main guard. Their C and C++, C#, Go and JVM fixtures only find their test files, test names and run commands because these rules accept the files: `list_test.c`, `stack_test.cpp`, the files of a `Core.Tests` project, Go `_test.go` files, and Kotlin and Java files in Gradle source sets such as `src/commonTest` and `src/jvmTest`. The Python and JavaScript fixtures in the same folder rely on the file-name rules too, and they keep `conftest.py` out of the test files.

The test-files test covers Rust test files kept apart and a build script, through the test map, dead code and the security scan. It does not exercise the rules of the other languages.

The health tests reach the module through the dead-code and cycle checks, on Rust fixtures. They hold that test-only items are never reported dead and that a file in a crate's `tests` folder does not create a false cycle.

Not pinned down one by one: each Kotlin and Java suffix rule, the Kotlin and C# entry signatures, the list of C test libraries, and the briefing tests, which use these checks only through their fixtures.

## Gotchas

- The rules are name-based. A file called `latest.py` is not a test, but a folder called `spec` makes everything under it one.
- Java source sets are deliberately left out of `is_test_file`, so old Java notes do not change. Use `is_jvm_test_file` for the test map. A Kotlin file in a source set is a test in both.
- `DllMain` is not an entry point: a library calls it.
- A Kotlin `main` that is private is not an entry point.
- C# attribute names are matched without package prefix and without the `Attribute` suffix.
- `is_test_name` accepts a `Specs` suffix for a project name, but the folder rule in `is_test_file` does not.
- A C test target is decided in discovery from CMake, not from these name rules alone.

## See also

- [[_index]]
- [[cl-wiki]]
