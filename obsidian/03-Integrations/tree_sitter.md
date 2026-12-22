---
tags: [integration]
---

# tree_sitter

> External crate `tree_sitter`, imported by 10 source files.

## What it does

Tree-sitter is the parser behind the structural index. It turns source text into a syntax tree, even when the file has errors. The `cl-parse` crate walks that tree to collect facts: symbols, calls, type mentions and imports. One extractor exists for each language: Rust, Python, TypeScript and JavaScript, Java, Kotlin, C#, Go, and C and C++. Each language needs its own grammar crate beside this one.

## Used for

Imported by 10 source files. Main users:

- [[Typescript Module]] — imports `Node`, `Parser`
- [[C Module]] — imports `Node`, `Parser`
- [[Csharp Module]] — imports `Node`, `Parser`
- [[Go Module]] — imports `Node`, `Parser`
- [[Java Module]] — imports `Node`, `Parser`
- [[Kotlin Module]] — imports `Node`, `Parser`
- [[Lang Module]] — imports `Node`
- [[Python Module]] — imports `Node`, `Parser`

## Configuration

- `crates/cl-parse/Cargo.toml` — declares the dependency: version `0.27.2`, locked `0.27.3`

## Wire-up

Each extractor builds a `Parser`, calls `set_language` with its grammar, and parses the source. If no tree comes back, it returns an error. It records `root.has_error()` as `has_errors`, so later steps know the facts may be incomplete.

Grammar choices: the TypeScript extractor uses the TSX grammar for `.tsx`, `.js`, `.jsx`, `.mjs` and `.cjs` files, and the plain TypeScript grammar otherwise. The C extractor picks the C++ grammar or the C grammar by what the scan tells it. Kotlin uses the `kotlin-ng` grammar.

The extractor then walks `Node` values from the root. The [[Lang Module]] holds the shared part for Python, TypeScript, Java, Kotlin, C#, Go and C and C++: its `Sink` collects facts, and helpers such as `named` and `field_all` list children and fields of a node. The [[Rust Module]] has its own walker.

Before parsing, the C extractor blanks macros the grammar cannot read, and the Kotlin extractor blanks the `fun` of a `fun interface`. Both keep every byte position.

After parsing, the link functions in the Lang module decide if each import is repository code, an outside package, or the language's own library (for example the Python standard library, `java`, `kotlin`, or the .NET platform names). TypeScript sorts its imports while it walks.

## Auth mode

No sign-in. Parsing is local and needs no network.

## Gotchas

- Tree-sitter does not fail on bad syntax. It returns a tree with error nodes, so check `has_errors` before trusting the facts of a file.
- Node text is read from the source bytes. `utf8_text` can fail, and the helpers then give an empty string.
- Children are collected into a `Vec` before the walk, because the extractor changes its own state while visiting the tree.
- Qualified names use `::` in every language, so one resolver serves all of them. A Python name `pkg.util.shout` becomes `pkg::util::shout`.
- Signatures are cut at 300 characters.
- Plain JavaScript is read with the TSX grammar, so it accepts JSX but also TypeScript-only syntax without complaint. Plain `.ts` files need the other grammar, because a `<T>value` cast is not valid TSX.
- A grammar that cannot be loaded or a file that gives no tree is an error for that file only; the other extractors are not affected.
- Each grammar is its own crate in `crates/cl-parse/Cargo.toml` with its own version, and all must work with the `tree-sitter` core (the manifest asks for 0.27.2, the lock file holds 0.27.3). The lock file holds the grammar versions the manifest asks for. Raise them together and rerun the extractor tests.
- The Rust extractor skips the bodies of `mod tests`. It records the attribute `cfg(test)` (`CFG_TEST_ATTR`) on an item whose `cfg` names `test` and has no `not(`, such as `#[cfg(all(test, windows))]`. Without that mark, an item used only by tests would look unused. A feature named like `testing` does not count.

## See also

- [[_index]]
