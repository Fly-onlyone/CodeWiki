---
tags: [core, cw-wiki, module]
---

# Detect Module

> Telling test code and entry points from the rest, in the languages other than Rust.

## Source

- `crates/cw-wiki/src/units/detect.rs` — module `cw_wiki::units::detect`

## How it works

1. `python_commands` in [[Commands Module]] and `is_test_symbol` in [[Health Module]], and 10 more, call `is_test_file`. `is_test_file` calls `is_c_test_name`, then `in_jvm_test_set`.
2. `is_test_symbol` in [[Health Module]] and `is_csharp_test` in [[Csharp Module (testmap)]], and 1 more, call `is_csharp_test_attribute`.
3. `Ctx::c_tests_target` in [[Discover Module]] and `CTests::is_test_file` in [[CTests]] call `links_a_test_framework`.
4. `dead_code` in [[Health Module]] and `Ctx::entries_of` in [[Discover Module]] call `is_kotlin_entry`. `is_kotlin_entry` calls `is_test_file`.
5. `gather` in [[Testmap Module]] and `Ctx::add_group` in [[Discover Module]] call `references_a_test_framework`. `references_a_test_framework` calls `xml_elements`, then `xml_attribute` (both in [[Xml Module]]).

5 more entry points: `is_c_entry`, `is_jvm_test_file`, `is_test_name`, `is_csharp_entry`, `is_go_entry`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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
- [[Csharp Module (testmap)]] — from `is_csharp_test`, `is_test_file`
- [[Go Module (testmap)]] — from `add_go_package_dependents`, `is_test_file`
- [[Commands Module]] — from `python_commands`
- [[Testmap Module]] — from `gather`
- [[Repo]] — from `is_test`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`
- and 1 more

```sh
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[cw-wiki]]
