---
tags: [core, openui-lang]
---

# openui-lang

> Parser and static evaluator for OpenUI Lang.

## What it does

OpenUI Lang is a compact language in which a model describes a user interface as a list of `name = Component(args)` statements. This crate parses that text and checks it against a library of allowed components. It turns the result into a plain tree of nodes. It is an independent Rust implementation, written against the published 1.0 specification and the behavior of the reference parser.

The crate has no UI dependencies. Drawing the tree is the caller's job. The app uses it to turn model-written text into something it can render.

## Source

- `crates/openui-lang/Cargo.toml` — package manifest
- `crates/openui-lang/src/lib.rs` — crate root

## How it works

A caller follows four steps. It builds a `Library` of allowed components with `component`, each with positional parameters of a `Kind`. It calls `parse` on the model's text to get a `Program`. It calls `evaluate` with the program and the library to get a `Document`. It renders `Document.root`, which is a `Node` tree.

`evaluate` starts at the `root` statement. If there is none, it falls back to the library's root component and records a warning. With neither, the document has no root and an error. It follows references, computes expressions and checks each component call against the library. Problems go into `Document.errors` with codes from the specification and a `Severity`. A bad component becomes `Null` and the rest still renders. `is_valid` is true when there is a root and no `Error` severity problem.

The crate root only re-exports types from the [[Parser Module]] and the [[Eval Module]]; the [[Lexer Module]] is a public module.

## Items

Modules:

- [[Eval Module]] — static evaluation of a program into a tree of elements.
- [[Lexer Module]] — tokenizer for OpenUI Lang.
- [[Parser Module]] — statement splitting and expression parsing.

## Depends on

- [[Parser Module]] — uses `Expr`, `parse`

## Tested by

17 tests inline in the crate's source files.

```sh
cargo test -p openui-lang
```

## What the tests protect

The tests of this crate are inline, in the lexer, the parser and the evaluator, plus one doc example on the crate root. Together they hold that text is tokenized by the rules of the reference, that the parser never fails and gives a tree for half-written input, and that the evaluator resolves references, reports the specification's error codes, falls back to the library's root, rejects actions and cycles, and prints signatures for prompts. The doc example builds a small library, parses two statements, evaluates them and asserts the document is valid with an element as root; it keeps the public re-exports (`Kind`, `Library`, `Node`, `evaluate`, `parse`) usable. The test run is `cargo test -p openui-lang`.

The crate has no tests in a folder of its own and no end-to-end test with a renderer. The picture checks of other crates use it as a client, but that is their protection, not this crate's.

Left unprotected: the re-exports other than those in the doc example, the manifest, `Document::is_valid` as a rule beyond the cases the evaluator tests run, and the app that draws the tree. Each is checked only where another crate happens to use it.

## Gotchas

- Only warnings leave a document valid. Any `Error` severity makes `is_valid` false even when part of the tree renders.
- The language is static here: `Query`, `Mutation`, `Action` and custom functions produce a warning and nothing else.
- Partial input is normal. Check `Document.incomplete` to know that the text was auto-closed.
- Positional arguments map to parameters by order, so required parameters must come first in a library definition.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
