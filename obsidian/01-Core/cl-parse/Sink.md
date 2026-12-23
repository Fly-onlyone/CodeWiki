---
tags: [core, cl-parse]
---

# Sink

> Collects the facts of one file.

## What it does

`Sink` collects the facts of one source file while an extractor walks its syntax tree. The Python, TypeScript, Java, Kotlin, C#, Go, C and C++ extractors all call the same methods on it, so they all produce the same [[ParsedFile]]: symbols, calls, value and type references, imports and inheritance. This keeps the language-specific code small, because it only has to decide what a node means. It lives in [[Lang Module]] beside the other shared helpers.

## Source

- `crates/cl-parse/src/lang.rs` — definition of `Sink`

## How it works

An extractor makes a `Sink` with `new`, giving the file, its text, the module name and whether the tree had syntax errors. It then calls `module_symbol` once, `symbol` for each declaration, and `value`, `type_ref`, `call`, `import`, `import_external` and `inherits` for what it finds. At the end it takes `sink.out`.

`symbol` pushes a public symbol with the qualified name `scope::name` and returns it. The caller then fills in the signature, doc, visibility and attributes. `call` stores where the callee's name starts, so a later step can order calls as they stand in the source. `inherits` becomes an impl fact that links a type to its parent.

## Items

Declared as `pub(crate) struct Sink<'a>`.

Members:

- `pub fn new(file: &'a str, source: &'a str, module: &str, has_errors: bool) -> Self` — public method, returns `Self`; called by `parse_c`, `parse_csharp`, `parse_go`, `parse_java` and 3 more.
- `pub fn text(&self, node: Node) -> &'a str` — public method, returns `&'a str`.
- `pub fn between(&self, start: usize, end: usize) -> &'a str` — public method, returns `&'a str`.
- `pub fn module_symbol( &mut self, signature: String, doc: String, start_line: u32, end_line: u32, )` — record the module the file defines, spanning `start_line..=end_line`.
- `pub fn symbol(&mut self, scope: &str, name: &str, kind: SymbolKind, span: Node) -> &mut Symbol` — add a public symbol named `name` under `scope` covering `span`, and return it so the caller can fill in the remaining fields.
- `pub fn value(&mut self, owner: &str, path: Vec<String>)` — A name used as a value inside `owner`.
- `pub fn type_ref(&mut self, owner: &str, path: Vec<String>)` — A type mentioned inside `owner`.
- `call` — A call made by `owner`. `method` marks `receiver.name(...)` where the receiver's type is unknown; `self_type` is set only when the receiver is the instance itself. `at` is the node of the callee's name; where it starts is the call's place in the source.
- `pub fn import(&mut self, path: Vec<String>, alias: &str, glob: bool, public: bool)` — A name bound by an import. An empty `alias` binds nothing and only states that the file depends on `path`.
- `pub fn import_external(&mut self, package: &str, name: &str)` — the file takes `name` from `package`, which is outside the repository. An empty `name` states only that it uses the package.
- `pub fn inherits(&mut self, qualified: &str, parent: Vec<String>)` — `qualified` extends or implements the type written as `parent`.

## Depends on

- [[Rust Module]] — uses `CallSite`, `ImplFact`, `TypeRef`, `ValueRef`
- [[Lang Module]] — uses `is_generic_param`, `split_qualified`
- [[Symbol]] — uses `Symbol`
- [[SymbolKind]] — uses `SymbolKind`
- [[ParsedFile]] — uses `ParsedFile`
- [[UseImport]] — uses `UseImport`

## Used by

- [[Go Module]] — from `Extractor`, `embeds`, `function`, `interface_body`
- [[Typescript Module]] — from `Extractor`, `class`, `field`, `interface`
- [[cl-parse]] — from `bases`, `block_test`, `export`, `function_test`
- [[Kotlin Module]] — from `Extractor`, `call_by_name`, `parse_kotlin`, `signature`
- [[Python Module]] — from `Extractor`, `attribute`, `class`, `parse_python`
- [[Csharp Module]] — from `Extractor`, `base_list`, `parse_csharp`, `signature`
- [[Java Module]] — from `Extractor`, `parse_java`, `signature`, `type_decl`
- [[C Module]] — from `Extractor`, `include`, `names_in_text`, `parse_c`

## Tested by

5 tests inline in `crates/cl-parse/src/lang.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`

```sh
cargo test -p cl-parse --lib lang::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test testmap
```

## What the tests protect

No test calls `Sink` on its own. The inline tests in `crates/cl-parse/src/lang.rs` check the helpers beside it (module names for Python files, TypeScript specifier lookup and package names, NuGet ids and C# package names, text cleaning), not `Sink`.

`Sink` is held only through the extractors that use it. Their tests parse sample files and check what comes out: symbols with their spans, calls with their place in the source and method flag, value and type references, imports with aliases and globs, and inheritance. If `Sink` changed the shape of a call, a reference or an inherit fact, those tests would fail, but they would name the extractor, not `Sink`.

The `cl-wiki` tests reach it only through a scan of a fixture, and only some of them use a language that goes through `Sink`. `crates/cl-wiki/tests/pipeline.rs`, its part `crates/cl-wiki/tests/pipeline/explained.rs` and the health tests scan Rust fixtures, which have their own parser, so they do not touch `Sink`. The part `crates/cl-wiki/tests/pipeline/js_python_units.rs` does: it scans a React project and a Python project and checks that imports through tsconfig aliases, and through a `src` layout with no `__init__` files, link to the modules they name. The test map tests in `crates/cl-wiki/tests/testmap/js_py.rs` rely on the imports it records: a change to a Python or JavaScript source file must reach the test files that import it, at the right distance, through a package name too (`@acme/ui`).

Left unprotected: no test says that the same path for the same owner is stored once, that a single uppercase letter is not a type reference, that `inherits` skips a parent outside the file's module, or that an import with an empty path does nothing.

## Gotchas

- `value` and `type_ref` remember what they saw for each owner. The same path for the same owner is stored once.
- `type_ref` ignores single uppercase letters such as `T`, which are almost always generic parameters.
- `inherits` only accepts a name inside the file's own module. A name outside it is silently skipped.
- `import` with an empty path does nothing. An empty alias is allowed and only states that the file depends on the path.
- `symbol` returns a mutable reference into a vector. Fill it before you call another `Sink` method.

## See also

- [[_index]]
- [[Lang Module]]
