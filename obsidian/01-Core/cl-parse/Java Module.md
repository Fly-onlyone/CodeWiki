---
tags: [core, cl-parse, module]
---

# Java Module

> Java symbol and fact extraction.

## What it does

This module reads one Java file and turns it into facts: the package, classes, interfaces, enums, records, methods and constants, plus which names each one calls, uses or extends. It is the Java front end of the scanner. It works on the syntax tree from tree-sitter, using the node kinds in the grammar's published `node-types.json`. No query files are used. The helpers it shares with the other languages (the fact sink, text cleanup, `java_default_package`) live in [[Lang Module]].

## Source

- `crates/cl-parse/src/java.rs` — module `cl_parse::java`

## How it works

`parse_java` builds the tree and reads the `package` line. The package becomes the module name, with `::` between parts. A file with no package is named by its directory (`java_default_package`). It records the module as a symbol, then walks the top-level nodes. An import goes to `Extractor::import`; anything else goes to `type_decl`.

`type_decl` makes a symbol for the type, with its signature, Javadoc and annotations. It collects the member names of the body first. Then it records `extends` and `implements` types as inheritance, and walks the body through `members`. Methods, constructors, constants and enum constants each get a symbol. Plain fields give no symbol and only add the types and values they mention.

`walk` records what code mentions. `invocation` decides what a call looks like: a bare call is a member of an enclosing type or a static import; `this.x()` carries the class as `self_type`; `Type.x()` is a path; any other receiver is a method call of unknown type. Every fact goes into a [[Sink]].

Imports are stored as written. A static import also records the class it comes from. Later, `link_imports` in [[Lang Module]] decides which imports name repository code: Java and Kotlin share one package set, and a platform import under `java`, `javax`, `jdk` or `sun` is dropped. [[Scan Module]] calls it after all files are parsed.

## Items

- `pub fn parse_java(file: &str, source: &str) -> Result<ParsedFile>` — parse one Java source file. The module is the file's `package`, for example `com::acme::text`; a file without one is named by its directory. Imports are recorded as written; the scanner decides afterwards which of them name repository packages.
- `struct Ctx` — private struct; used by `Extractor::children`, `Extractor::enum_constant`, `Extractor::field`, `Extractor::invocation` and 6 more.
- `struct Modifiers` — private struct; used by `Extractor::modifiers`, `Extractor::signature`.
- `struct Extractor<'a>` — private struct; used by `parse_java`.
- `fn is_type_decl(kind: &str) -> bool` — private function, returns `bool`; called by `Extractor::members`.

## Depends on

- [[Lang Module]] — uses `block_doc`, `collapse`, `dotted`, `field_all`
- [[Sink]] — uses `Sink`, `between`, `inherits`, `new`
- [[Error]] — uses `external`, `invalid`
- [[Error Module]] — uses `Result`
- [[Visibility]] — uses `Visibility`
- [[ParsedFile]] — uses `ParsedFile`

## Used by

- [[Scan Module]] — from `parse_other`

## Tested by

5 tests inline in `crates/cl-parse/src/java.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`

```sh
cargo test -p cl-parse --lib java::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The inline tests call `parse_java` on short Java sources and check the symbols and facts. They hold these promises:

- Classes, interfaces, enums, records, methods, constructors, `static final` fields, interface constants and enum constants become symbols with the right kind, visibility, signature, Javadoc and annotations. The module is named after the `package`. Plain fields give no symbol.
- Imports are recorded as written: single, glob and static. A static import also records its class.
- Calls come out in source order. A bare call, `this.x()`, `Type.x()`, a constructor and a call on another receiver are told apart, and a member of the enclosing or a nested type is named in full.
- Value references keep only capitalised names, and `extends` and `implements` are found.
- A file with no package is named after its directory.

The wiki pipeline tests in `crates/cl-wiki/tests/pipeline/languages_a.rs` scan a Java Maven repository and one that mixes Java and Kotlin. They check the types, a pattern stub and the Maven commands, that one package holds both languages, and that a call from a Java class to a Kotlin object shows in the module note. That shows `link_imports` in [[Lang Module]] and the resolver at work, not this parser alone. One test in `crates/cl-wiki/tests/testmap/js_py.rs` checks that a JVM project with Java files gets the same test map from a scan and from the index. The health, link and explanation tests scan Rust fixtures only, and the Python and JavaScript pipeline tests hold no Java file.

Left unprotected: the visibility of `protected` and package-private members has no assertion beyond the cases in the sample file. Annotation types, compact record constructors, nested generics, and imports of a name that shadows a member have no test. A bare call to an inherited method is not followed, and no test pins that limit.

## Gotchas

- Only capitalized names count as value references. Java keeps methods and variables apart, so a lowercase name in an expression is a variable, and recording it would invent links.
- Visibility is mapped to the Rust-like scale. `protected` and package-private both become `Crate`. Members of an interface are `Public` unless marked.
- Plain instance fields make no symbol. Only `static final` fields and interface constants do.
- Inherited methods are not followed. A bare call finds only members of an enclosing type or a static import.
- A call on an unknown receiver, `super` included, is recorded by method name only, so the resolver may guess.

## See also

- [[_index]]
- [[cl-parse]]
