---
tags: [core, cw-parse, module]
---

# Resolve Module

> Name resolution without a compiler.

## What it does

This module is name resolution without a compiler. It takes the per-file facts of every language (Rust, Python, TypeScript, Java, Kotlin, C#, Go, C and C++) and produces the graph edges, and it lists the outside packages each file uses. The work is done by the [[Resolver]]. Because the matching is heuristic, each edge records how sure the match was, as a confidence level.

## Source

- `crates/cw-parse/src/resolve.rs` — module `cw_parse::resolve`

## How it works

`Resolved` is the result: a list of edges and a list of `ExternalUse` rows. An `ExternalUse` says that a file uses a package outside the repository, and which names it takes from it. `leaves` trims that list so a module is left out when a name inside it is listed, for example `de` beside `de::Visitor`.

The rest are helpers and word lists. For Rust visibility, `home_module` gives the module a symbol lives in, and for a method it skips the type too. `within` tests nesting. `visible_from` decides whether code in a module can name a symbol: private items only inside their module, `pub(crate)` items only inside their crate. `is_separate_target` marks files under `tests`, `benches` or `examples` outside `src`, which behave as crates of their own.

The `COMMON_*_METHODS` lists (Rust, C#, Go, Kotlin, C and C++) hold method names that the platform library has almost everywhere, such as `len` or `Add`. The resolver uses them to refuse a name-only guess on a receiver of unknown type. `Want` tells the C and C++ lookup whether a name stands for a module, a type, a call or a value.

## Items

- `pub struct ExternalUse` — A `use` of a crate that is not part of the repository.
- `fn leaves(names: BTreeSet<String>) -> Vec<String>` — `names` without each one that only leads to another: `de` beside `de::Visitor`.
- `pub struct Resolved` — public struct; used by `Resolver::resolve`.
- `const TOOLCHAIN_CRATES: [&str; 5]` — crates that ship with the toolchain; never reported as integrations.
- `fn home_module(symbol: &Symbol) -> &str` — the module a Rust symbol is declared in: its qualified name without its own name, and without the type for a method (`module::Type::name`).
- `fn within(module: &str, outer: &str) -> bool` — `module` is `outer` or nested inside it.
- `fn is_separate_target(file: &str) -> bool` — A file of an integration test, a bench or an example: a crate of its own, whose items the library cannot name.
- `fn visible_from(symbol: &Symbol, module: &str) -> bool` — whether Rust code in `module` can name `symbol`: a private item in its own module and the ones inside it, a `pub(crate)` item in its crate, and an item of a test, bench or example only from that file.
- `const COMMON_METHODS: [&str; 64]` — method names so common in the standard library that a receiver of unknown type almost never means a repository method of the same name.
- `const COMMON_CSHARP_METHODS: [&str; 52]` — the same for C#, whose method names are capitalized. The lookup is by exact name, so `Add` and `add` stay apart.
- `const COMMON_GO_METHODS: [&str; 52]` — the same for Go, whose exported names are capitalized: methods of the standard library that nearly every receiver of unknown type has.
- `const COMMON_KOTLIN_METHODS: [&str; 81]` — the same for Kotlin: the scope functions, the collection and string extensions and the infix functions of its standard library, which any receiver of unknown type may be given. They are extension functions of the platform, so a repository function of the same name is no answer.
- `const COMMON_C_METHODS: &[&str]` — the same for C and C++: the calls of the standard library, the C library and the usual containers that a receiver of unknown type nearly always means.
- `enum Want` — what a name stands for at the place it is written, in C and C++ code.
- `fn same_language(a: Language, b: Language) -> bool` — private function, returns `bool`; called by `Resolver::by_bare_name`.
- [[Resolver]] — struct

And 1 more private item with no comment.

## Depends on

- [[Language]] — uses `Language`, `is_c_family`
- [[Model Module]] — uses `Edge`
- [[Symbol]] — uses `Symbol`

## Used by

- [[Resolver]] — from `by_bare_name`, `lookup_c`, `resolve`, `resolve_abs`
- [[Scan Module]] — from `RepoFacts`
- [[Manifests Module]] — from `describe`
- [[Index]] — from `external_uses`
- [[RenderCtx]] — from `render_integration`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/contracts.rs`, `crates/cw-wiki/tests/coverage.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/gitintel.rs`, `crates/cw-wiki/tests/health.rs`
- and 4 more

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test contracts
cargo test -p cw-wiki --test coverage
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test gitintel
cargo test -p cw-wiki --test health
```

## What the tests protect

`crates/cw-parse/src/resolve.rs` has no tests inside it. The code is held by the scan tests in `crates/cw-parse/src/scan.rs`, which write a small repository to a temporary folder, run `scan_repo` and check the edges and outside uses that come out. The `cw-wiki` test files also scan fixtures, but they check the generated wiki, not edges.

The scan tests hold in place:

- A call through a re-export reaches its target with High confidence, and trait impls and type mentions become Implements and References edges. File-to-file Imports edges and Declares edges exist.
- An import of a package outside the repository becomes an `ExternalUse` with its names, and nothing else does.
- Names never match across languages, though C and C++ may meet.
- A call edge keeps the place of the first call.
- A bare method name matches only in a crate the caller depends on.
- Language specifics: Python roots, TypeScript path aliases, pnpm workspace packages, Java and Kotlin in one package, C# namespaces, Go modules and dot imports, and C and C++ header and source pairs, vendored trees, and a name that two headers both declare, which stays unbound.
- A scan twice over the same files gives the same result.

Left unprotected: no test names the `COMMON_*_METHODS` lists, so a name added to or removed from one is not caught unless a scan fixture uses it. `visible_from` for private and `pub(crate)` items, the file-of-its-own rule for tests, benches and examples, and the cut-off for long re-export chains have no test named for them. `leaves` is checked only if a fixture produces nested names.

## Gotchas

- Each `COMMON_*_METHODS` list is for one language and is matched by exact name, so `Add` and `add` stay apart. A call on an unknown receiver with a listed name is almost never a repository method, so only a private method of the caller's own module can match.
- `TOOLCHAIN_CRATES` keeps `std`, `core`, `alloc`, `proc_macro` and `test` out of the outside-package report.
- `MAX_REEXPORT_DEPTH` caps how far a chain of re-exports is followed. A longer chain is not followed, and the name stays unresolved.
- `ExternalUse` names are in name order and use the language's own style: `extract::Path` for Rust, `adapters.HTTPAdapter` for Python and Java.
- `same_language` treats C and C++ as one language, so they can match each other by name. Any other pair of languages never does.

## See also

- [[_index]]
- [[cw-parse]]
