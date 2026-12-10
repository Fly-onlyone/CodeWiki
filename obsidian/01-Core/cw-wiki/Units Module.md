---
tags: [core, cw-wiki, module]
---

# Units Module

> Units: the top-level parts of a repository, each with its own folder under `01-Core`.

## What it does

Finds the top-level parts of a repository, called units. Each unit gets its own folder under `01-Core` in the vault. A Cargo package is a unit. For Python, JavaScript and TypeScript, Java and Kotlin, C#, Go, and C and C++ the scanner has no manifest it understands, so this module derives units from the layout and the build files. Every unit has the same shape ([[Unit]]), so the planner and the renderer treat Rust and other languages alike. It also decides which non-Rust files are test code.

## Source

- `crates/cw-wiki/src/units.rs` — module `cw_wiki::units`

## How it works

`discover` builds a [[Units]] value in three steps.

1. Each crate from the scan becomes a Rust unit. Its entry is `main` when the crate has a binary.
2. Every non-Rust source file is put into a group by language family. Python files group by top-level package, or by project (the folder of the nearest build file) when they sit outside a regular package. JavaScript and TypeScript files group by the nearest folder with a `package.json`. Java and Kotlin files group by the nearest `pom.xml` or Gradle file. C# files group by the nearest `.csproj` folder. Go files group by the nearest `go.mod`. C and C++ files group by CMake target, else by folder. A file with no match falls back to its top folder or its package name.
3. Each group becomes a unit if it holds at least one real symbol outside test files. A C# project of tests is the exception: it still becomes a unit, marked `tests`. The unit's root module is the common prefix of its module names. Manifests, lock file and package manager are found by family. A `package.json` supplies name, description, scripts and entries, and `resolve_js_entry` maps a built path such as `dist/x.js` back to a source file. Names and slugs are made unique, with a family suffix added on a clash.

Test code is found in two ways. `is_test_file` recognises it by folder names (`tests`, `__tests__`, `spec`, `e2e`, `testdata` for Go) and by file patterns such as `test_*.py`, `*.test.ts`, `*Test.java` and `*Spec.kt`. `discover` also marks files by what they hold: a C# test project, or a CMake target that CTest discovers or that links a test framework.

## Items

- `const CSHARP_TEST_ATTRIBUTES: [&str; 11]` — attributes that make a C# method a test, under any test framework.
- `pub struct Manifest` — A build or dependency file that belongs to a unit.
- `pub struct Entry` — A symbol where execution starts.
- [[Unit]] — one top-level part of the repository.
- [[Units]] — every unit of a repository and the lookup from code to unit.
- `enum Family` — language family: one unit never mixes two of these.
- `pub fn is_test_file(path: &str) -> bool` — true for a test file of a language other than Rust.
- `fn is_c_test_name(file: &str, stem: &str) -> bool` — A C or C++ file named like a test: `list_test.c`, `test_list.cpp`, `list_tests.cc`, `ListTest.cpp`, `ListTests.cpp`. A file in a `test` or `tests` folder is caught by its folder.
- `pub(crate) fn links_a_test_framework(links: &[String]) -> bool` — true when a target links a test framework: `GTest::gtest_main`, `Catch2::Catch2WithMain`, `doctest::doctest`.
- `fn in_jvm_test_set(dirs: &[&str]) -> bool` — true for a folder of a Gradle source set of tests: `src/test`, and the ones that name their target, such as Kotlin Multiplatform's `src/commonTest`, `src/jvmTest` and Android's `src/androidTest`.
- `pub(crate) fn is_jvm_test_file(path: &str) -> bool` — true for a Java or Kotlin file of test code, the source sets of tests included. `is_test_file` leaves the sets of a Java file alone, since a Java repository's notes must not change; the test map looks further.
- `pub(crate) fn is_kotlin_entry(symbol: &Symbol) -> bool` — A Kotlin program's `main`: a function at the top of a file, or an `@JvmStatic` one of an `object` or a companion, taking no parameter or the arguments (`Array<String>`, or `vararg String`).
- `pub(crate) fn is_csharp_test_attribute(attribute: &str) -> bool` — true when `attribute` (as written: `Fact`, `Xunit.Fact`, `FactAttribute`) marks a C# test.
- `pub(crate) fn xml_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str>` — text of the first `<tag>` element of `xml`, trimmed.
- `pub(crate) fn xml_elements<'a>(xml: &'a str, tag: &str) -> Vec<(&'a str, &'a str)>` — every element named `tag` in `xml` with its attribute text and, for one that is not self-closing, its inner text.
- `pub(crate) fn xml_attribute(attributes: &str, name: &str) -> Option<String>` — the value of attribute `name` in the attribute text of an element.
- `pub(crate) fn resolve_relative(dir: &str, target: &str) -> Option<String>` — the repo-relative path that the relative `target` names from `dir`, with its `..` and `.` segments resolved and either slash accepted; `None` when it climbs out of the repository.
- `pub(crate) fn slug(name: &str) -> String` — lowercase name safe as a folder and as a tag.
- `pub(crate) fn references_a_test_framework(project: &str) -> bool` — true when a project file references a test framework or says it is a test project.
- `discover` — find the units of a repository. `repo_name` names a unit that is the repository itself; `read` returns the text of a repo-relative file.

And 22 more items.

## Depends on

- [[Language]] — uses `Language`, `from_path`, `is_c_family`
- [[JsRepo]] — uses `manager_of`, `package_at`, `read`
- [[PythonRoots]] — uses `in_package`, `project_of`, `read`
- [[C Module]] — uses `ENTRY_NAMES`, `TEST_ATTR`
- [[Cfamily Module]] — uses `c_module_map`, `is_header`
- [[Gomod Module]] — uses `parse_go_mod`, `parse_go_work`
- [[Cmake]] — uses `Cmake`, `target_of`
- [[Cmake Module]] — uses `read_cmake`

## Used by

- [[Manifests Module]] — from `asked_in`, `central_version`, `js_lock`, `js_locked`
- [[Testmap Module]] — from `add_go_package_dependents`, `command`, `gather`, `is_csharp_test`
- [[Repo]] — from `at`, `is_test`, `new`
- [[Health Module]] — from `dead_code`, `is_test_symbol`
- [[Commands Module]] — from `unit_commands`
- [[Filemap Module]] — from `build`
- [[Machine]] — from `nuget_description`
- [[RenderCtx]] — from `new`

## Tested by

20 tests inline in `crates/cw-wiki/src/units.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/testmap.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-wiki --lib units::
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The inline tests of this module hold how units are found, language by language, on small hand-made repositories: a C# project, a Go module (with and without `go.mod` or a workspace file), a Gradle module of Java and Kotlin, and CMake targets are each one unit with the right name, root and manifests. Files without a build file are grouped by namespace, folder or top folder. A vendored tree gets no unit. A unit may hold both C and C++. The readers of `package.json` and project XML, the safe names and slugs, `resolve_js_entry`, and whole-word package matching are checked directly.

They also hold what counts as test code: the file patterns for Python, TypeScript, Java, Kotlin, C#, Go, C and C++, and the C# test attributes.

The testmap and pipeline suites use units through a full run. They show that units become crate notes, suite notes and test commands, that test files of other languages are told from code, that a Python source layout without init files is one unit whose imports resolve, and that notes follow their unit when its folder changes. The plugin, explanation, briefing and health suites only generate a wiki on a small fixture, so they would fail if a unit were missing, but they check nothing about how units are found.

Left unprotected: families the fixtures do not use are checked less closely. The rule that a name clash adds a family suffix, and the key `root-` plus a suffix for the unit that is the repository itself, have no test aimed at them. No test checks `index_of_file` alone.

## Gotchas

- A unit never mixes language families. A repository with Python and TypeScript gets separate units. Java and Kotlin, and C and C++, count as one family each.
- Configuration files or test suites alone do not make a unit.
- Unit names and folder slugs are kept unique separately, because a unit's key may equal its folder name.
- The unit that is the repository itself is keyed `root-` plus the family suffix, so its key survives a rename of the checkout folder.
- Manifests are read through a callback. When it returns nothing (as with `Repo::new`), the unit is still found but its manifest text is empty.
- A C or C++ file that belongs to no module (vendored trees) gets no unit.
- A CMake target that CTest only runs as a smoke test is still a program. Only a discovery command such as `gtest_discover_tests` marks its tests as tests of other code.

## See also

- [[_index]]
- [[cw-wiki]]
