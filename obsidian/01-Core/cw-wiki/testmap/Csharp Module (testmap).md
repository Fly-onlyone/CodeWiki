---
tags: [core, cw-wiki, module]
---

# Csharp Module (testmap)

> C# tests: the methods that carry a test framework's attribute, run by `dotnet test` on the project nearest above the file, narrowed to the file's test classes under VSTest.

## Source

- `crates/cw-wiki/src/testmap/csharp.rs` — module `cw_wiki::testmap::csharp`

## How it works

What the functions of this module call:

1. `CSharpTests::is_test_file` calls `is_test_file` in [[Detect Module]], then `CSharpTests::project`.
2. `CSharpTests::command` calls `CSharpTests::project`, then `xml_elements`, then `xml_attribute` (both in [[Xml Module]]), then `CSharpTests::test_types`. `CSharpTests::test_types` calls `is_csharp_test`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[cw-wiki]]
