---
tags: [core, cw-wiki, module]
---

# Integration Module

> The notes of the external packages the code uses and of the traits it follows as patterns.

## What it does

This module draws the text of two kinds of note: an integration, which is an external package the code imports, and a pattern, which is a trait or interface that several types follow. An integration note says what the package is, who uses it, and which build files ask for it and at which version. A pattern note shows a starter skeleton in the language of the trait, so a developer can write a new type that follows it.

## Source

- `crates/cw-wiki/src/render/integration.rs` — module `cw_wiki::render::integration`

## How it works

`render_integration` writes four sections. `What it does` comes from the package description if one was read. `Used for` counts the files that import the package and lists the notes whose modules import it, most files first, with the imported names, capped by `MAX_LISTED` and `MAX_NAMES`. `Configuration` reads each build file's declaration and joins build files that ask for the same thing on one line. A version, a locked version, features and "without its default features" are shown. Texts that contain a backtick are left out so they cannot break the Markdown.

`render_pattern` writes `When to apply` with links to existing implementors, `The pattern` with a code fence, `Why` from the trait's full doc comment, and `See also`. `pattern_skeleton` chooses the skeleton by language: Python, Java, Kotlin, Go, C#, C and C++, TypeScript and JavaScript, and Rust as the fallback. For a class (not an interface), the Kotlin, C# and C++ skeletons list only what may be overridden: `open`, `abstract`, `virtual`. Private methods and constructors are skipped.

## Items

- `fn pattern_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> (&'static str, String)` — the code a new type writes to take on a trait pattern, and the language it is in.
- `fn kotlin_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for Kotlin: an interface is implemented, a class is extended through what it lets be overridden.
- `fn csharp_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for C#: a class is extended through what it lets be overridden.
- `fn cpp_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for C++: a class is extended through its virtual methods.

## Depends on

- [[Render Module]] — uses `cpp_override`, `csharp_override`, `kotlin_override`, `kotlin_type_parameters`
- [[cw-wiki]] — uses `MAX_LISTED`
- [[Language]] — uses `from_path`
- [[Symbol]] — uses `Symbol`

## Used by

- [[cw-wiki]] — from `render_pattern`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The pipeline tests render integration notes for some fixtures, and one checks that an integration note says what is taken and at which version. The JavaScript and Python tests read the integration notes of `react` and `requests` and check the build-file lines, the locked versions and the user counts. Explained integration and pattern notes are also run through the plan in the explained-note tests, which care about their place and their behind marks, not their text. The moves tests build their fixtures from a Rust workspace with no outside package, so they reach this module only through a whole run.

The health test builds a wiki for a small fixture with an internal crate dependency only, so it produces no integration note and adds nothing here.

I found no test that pins the exact shape of a per-language skeleton. A change to the Python, Java, Go, Kotlin, C#, C++ or TypeScript output would not be caught by a named test.

## Gotchas

- Names or manifest texts with a backtick are dropped, not escaped.
- Skeleton bodies are placeholders (`todo!()`, `TODO()`, `NotImplementedException`) and are not meant to compile as a finished type.
- Lists are capped (`MAX_LISTED`, `MAX_NAMES`, `MAX_MANIFESTS`), so a widely used package shows only its main users.
- Users are found through the module symbol of each importing file; a file with no module symbol or no linked owner note is not named, though it still counts in the file total.
- A Go struct pattern is taken on by embedding it, a Go interface by writing methods.

## See also

- [[_index]]
- [[cw-wiki]]
