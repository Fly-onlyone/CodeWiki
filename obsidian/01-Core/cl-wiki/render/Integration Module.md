---
tags: [core, cl-wiki, module]
---

# Integration Module

> The notes of the external packages the code uses and of the traits it follows as patterns.

## What it does

This module draws the text of two kinds of note: an integration, which is an external package the code imports, and a pattern, which is a trait or interface that several types follow. An integration note says what the package is, who uses it, and which build files ask for it and at which version. A pattern note shows a starter skeleton in the language of the trait, so a developer can write a new type that follows it.

## Source

- `crates/cl-wiki/src/render/integration.rs` — module `cl_wiki::render::integration`

## How it works

`render_integration` writes its sections from the recorded imports and build files. `What it does` comes from the package description if one was read. `Used for` counts the files that import the package and lists the notes whose modules import it, most files first, with the imported names, capped by `MAX_LISTED` and `MAX_NAMES`. `Configuration` reads each build file's declaration and joins build files that ask for the same thing on one line. A version, a locked version, features and "without its default features" are shown. Texts that contain a backtick are left out so they cannot break the Markdown.

`render_pattern` writes `When to apply` with links to existing implementors, `The pattern` with a code fence, `Why` from the trait's full doc comment, and `See also`. `pattern_skeleton` chooses the skeleton by language: Python, Java, Kotlin, Go, C#, C and C++, TypeScript and JavaScript, and Rust as the fallback. A Go interface gets methods, and a Go struct is embedded. For a class (not an interface), the Kotlin, C# and C++ skeletons list only what may be overridden: `abstract`, `open` or `override` in Kotlin, `abstract` or `virtual` in C#, `virtual` in C++. Private methods are skipped, except in the Go and Rust skeletons.

## Items

- `fn pattern_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> (&'static str, String)` — the code a new type writes to take on a trait pattern, and the language it is in.
- `fn kotlin_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for Kotlin: an interface is implemented, a class is extended through what it lets be overridden.
- `fn csharp_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for C#: a class is extended through what it lets be overridden.
- `fn cpp_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for C++: a class is extended through its virtual methods.

## Depends on

- [[Render Module]] — uses `cpp_override`, `csharp_override`, `kotlin_override`, `kotlin_type_parameters`
- [[cl-wiki]] — uses `MAX_LISTED`
- [[Language]] — uses `from_path`
- [[Symbol]] — uses `Symbol`

## Used by

- [[cl-wiki]] — from `render_pattern`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The pipeline tests render integration notes and check them. The note lists who imports the package with the imported names, and two build files that ask for different things give two lines. Locked versions show from Cargo's neighbours in other languages: pnpm, yarn and bun lock files, the NuGet lock file and `go.sum`; a version from a Gradle catalog shows too. A binary lock file adds no locked version. A package description appears only when one is known, such as from the installed package in `node_modules`, and is then kept. The standard library gets no integration note, and another package of the same repository is no integration.

Pattern skeletons are pinned in the language tests: the full C# and Go interface stubs, and the opening lines of the Java and Kotlin stubs.

The move tests use fixtures with no outside package, and the health and agent-docs fixtures import none, so they add nothing here.

Left unprotected: the Python, C++, TypeScript, JavaScript and Rust skeletons, the Go struct embedding, the rule that a class stub lists only what may be overridden, and the caps on users, names and build files.

## Gotchas

- Names or manifest texts with a backtick are dropped, not escaped.
- Skeleton bodies are placeholders (`todo!()`, `TODO()`, `NotImplementedException`) and are not meant to compile as a finished type.
- The users, names and build files of an integration note are capped (`MAX_LISTED`, `MAX_NAMES`, `MAX_MANIFESTS`), so a widely used package shows only its main users. The Rust skeleton has no cap on methods.
- Users are found through the module symbol of each importing file. A file with no module symbol or no linked owner note is not named, though it still counts in the file total.
- A Go struct pattern is taken on by embedding it, a Go interface by writing methods.

## See also

- [[_index]]
- [[cl-wiki]]
