---
tags: [core, cl-wiki, module]
---

# Csharp Module (testmap)

> C# tests: the methods that carry a test framework's attribute, run by `dotnet test` on the project nearest above the file, narrowed to the file's test classes under VSTest.

## What it does

This is the C# entry of the test map. It finds test methods, which are methods that carry a test framework attribute. It names them `Class.method`, and it builds the `dotnet test` command that runs them. A developer uses the result to know which tests to run after a change.

## Source

- `crates/cl-wiki/src/testmap/csharp.rs` — module `cl_wiki::testmap::csharp`

## How it works

`is_test_file` accepts a file named or placed like tests, or a file below a project that the scan marked as a test project. `project` finds the project file by walking up from the file's folder.

`command` starts with `dotnet test <project>`. When the project uses VSTest (it references `Microsoft.NET.Test.Sdk` and `global.json` does not name Microsoft.Testing.Platform), it adds `--filter` with `FullyQualifiedName~<Type>` for each outermost test type of the file, joined by `|`. `test_types` walks up the parent chain to the outermost type, because a filter on it matches nested types too. Under Microsoft.Testing.Platform the filter syntax differs, so the project runs whole.

`commands` merges the per-file commands: one run per project, with the union of the classes. One file with no filter makes the whole project run.

## Items

- `pub(super) struct CSharpTests` — internal struct; used by `LANGUAGES`.
- `fn is_csharp_test(symbol: &Symbol) -> bool` — A test method: an attribute of a test framework on a method.

## Depends on

- [[Testmap Module]] — uses `Env`, `ImpactedTestFile`, `TestCase`, `TestLanguage`
- [[Detect Module]] — uses `is_csharp_test_attribute`, `is_test_file`
- [[Xml Module]] — uses `xml_attribute`, `xml_elements`
- [[Language]] — uses `Language`
- [[Symbol]] — uses `Symbol`
- [[SymbolKind]] — uses `is_type`
- [[TestKind]] — uses `TestKind`

## Used by

- [[Testmap Module]] — from `LANGUAGES`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The C# tests of the map use a fixture with two test projects over one library. They hold that only methods with a test attribute are tests (`[Fact]`, `[Theory]`, not a plain method) and are named `Class.method`, that test projects are not source files while the library files are, and that a file the tests do not reach is untested.

They also hold the commands. A project under VSTest gets a `--filter` over the classes of the file. A project without a VSTest host runs whole. Several files of one project fold into one run with the union of their classes, and a changed test file of a project with no filter runs the project. Changes are listed nearest first, and a path written with backslashes is read as with slashes. A shared test checks that the map from a scan equals the map from the index, on the C# fixture too.

The nearest-test and unit-test-file tests use Rust, TypeScript and C fixtures, so they add nothing specific to C#.

Unprotected: a `global.json` that names Microsoft.Testing.Platform, and nested test types, which have no fixture.

## Gotchas

- Nested test classes are covered by the filter on the outermost type only.
- The project is the nearest project file above the file. A solution-level run is never produced.
- The `--filter` text is parsed back apart in `commands`, so its format must stay as written.

## See also

- [[_index]]
- [[cl-wiki]]
