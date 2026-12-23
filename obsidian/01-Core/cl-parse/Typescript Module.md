---
tags: [core, cl-parse, module]
---

# Typescript Module

> TypeScript and TSX symbol and fact extraction.

## What it does

This module reads one TypeScript, TSX, JavaScript or JSX file and turns it into a [[ParsedFile]]: the module, its functions, classes, interfaces, enums, type aliases, constants and namespaces, plus the calls, type mentions, imports and inheritance in them. It is the front end for the whole JavaScript family in the scanner. It uses tree-sitter and the node names published in the grammar's `node-types.json`. The file-to-module name (`ts_module`) and import lookup (`resolve_ts_import`, `ts_package`) are in [[Lang Module]].

## Source

- `crates/cl-parse/src/typescript.rs` — module `cl_parse::typescript`

## How it works

`parse_typescript` calls `parse_typescript_with` with an alias check that always says no. The function picks a grammar by file extension. `.tsx`, `.js`, `.jsx`, `.mjs` and `.cjs` use the TSX grammar, which also accepts plain JavaScript. Any other file uses the plain TypeScript grammar. It then collects the roots (names bound by imports and top-level declarations), records the module symbol, and walks each top-level statement with `item`.

The handling of `import`, `export` and re-exports lives in the submodule `crates/cl-parse/src/typescript/modules.rs`, as methods of the same `Extractor`.

The caller passes two functions. `resolve` takes an import specifier such as `"./util/text"` and returns the module that file defines, or nothing when no such file is indexed. `is_alias` says that a specifier matches a path alias of the repository's tsconfig. `Extractor::target` uses both to sort each import into three kinds: a repository module, an outside package, or unknown. The order is: `resolve` first, then the alias check (unknown, so it is not an outside package), then `ts_package` from [[Lang Module]], which names the package or returns nothing for a Node built-in or an unknown alias. Repository imports go to the [[Sink]] as paths. Package imports go through `import_package` and record the names taken.

After the walk, any name listed in an `export { a, b }` clause is made public.

## Items

- `parse_typescript` — parse one TypeScript or TSX source file. `module` is the qualified module the file defines, for example `src::util::text`. `resolve` maps a relative import specifier written in this file to the module it names, or `None` when no such file is indexed.
- `parse_typescript_with` — as `parse_typescript`, with `is_alias` saying that a specifier is an alias of the repository (a `paths` pattern of its tsconfig matches): such an import is the repository's own, so it is no outside package even when no file was found for it.
- `enum Target` — what an import specifier names.
- `fn pattern_names(node: Node, src: &[u8], out: &mut HashSet<String>)` — names bound by a declaration or parameter pattern.
- `fn bindings(node: Node, src: &[u8], out: &mut HashSet<String>)` — names bound anywhere in a function scope, not descending into nested functions and classes.

And 4 more private items with no comment.

## Depends on

- [[Lang Module]] — uses `block_doc`, `collapse`, `dotted`, `field_all`
- [[Sink]] — uses `Sink`, `between`, `inherits`, `new`
- [[Error]] — uses `external`, `invalid`
- [[cl-parse]] — uses `export`
- [[Error Module]] — uses `Result`
- [[Symbol]] — uses `Symbol`
- [[Visibility]] — uses `Visibility`
- [[ParsedFile]] — uses `ParsedFile`

## Used by

- [[cl-parse]] — from `export`, `import`, `reexport`, `specifier_name`
- [[Scan Module]] — from `parse_other`

## Tested by

5 tests in `crates/cl-parse/src/typescript/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`

```sh
cargo test -p cl-parse --lib typescript::tests::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The tests in `crates/cl-parse/src/typescript/tests.rs` parse a sample TypeScript file with a stand-in import resolver and check what comes out of `parse_typescript`.

They hold in place:

- Symbols: functions with signature, doc text and line span, nested functions as private, symbols exported by a trailing `export { }` clause, constants, arrow functions, interfaces with `extends`, type aliases, enums and their members, classes with `abstract`, `extends` and `implements`, methods and fields with their visibility, and namespaces whose inner exports stay private when the namespace is not exported.
- Doc text from a `/** */` block and from a run of `//` lines.
- Imports: a package keeps one segment, built-ins and unresolved paths vanish, a resolved path is recorded with its alias, a default import and a re-export are recorded.
- Calls: a name bound locally hides an import of the same name, a call on `this` carries the enclosing class, a call on a local value is a method call of unknown type, and calls keep source order.
- Inheritance, type mentions (generic parameters excluded) and value uses.
- A TSX file parses and a component used as an element counts as a reference.

Of the `cl-wiki` tests, only `crates/cl-wiki/tests/pipeline/js_python_units.rs` runs TypeScript: a React project whose imports through tsconfig aliases must become links between its modules, not outside packages. `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs` and the health tests scan Rust fixtures. The test map tests in `crates/cl-wiki/tests/testmap/js_py.rs` scan JavaScript and TypeScript projects and check that a test file is reached through the imports this parser records, including one workspace package importing another by name.

Left unprotected: `parse_typescript_with` with a true `is_alias` is tested only through the scan. An angle-bracket cast in a plain `.ts` file, `import x = require("…")`, a re-export from a package, and broken source have no check.

## Gotchas

- Plain `.ts` needs its own grammar, because a cast like `<T>value` is not valid TSX. A `.ts` file with JSX would fail to parse cleanly.
- Only exported, top-level things are `Public`. Anything inside a function body is `Private`.
- A default import is recorded as the name `default` under the module's path or package.
- An import of a module file records a dependency on the whole module, even if the imported name is not an indexed symbol.
- An import that matches a tsconfig alias but names no indexed file is not an outside package. It is dropped as unknown.
- A dotted call counts as a path only when it starts at a root. Otherwise it is a method call on an unknown receiver.
- A doc comment is the `/** */` block above, or failing that a run of `//` lines. A comment that trails code on its own line is not used.

## See also

- [[_index]]
- [[cl-parse]]
