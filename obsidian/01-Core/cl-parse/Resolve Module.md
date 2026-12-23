---
tags: [core, cl-parse, module]
---

# Resolve Module

> Name resolution without a compiler.

## What it does

This module is name resolution without a compiler. It takes the per-file facts of every language (Rust, Python, TypeScript, Java, Kotlin, C#, Go, C and C++) and produces the graph edges, and it lists the outside packages each file uses. The work is done by the [[Resolver]]. Because the matching is heuristic, each edge records how sure the match was, as a confidence level.

## Source

- `crates/cl-parse/src/resolve.rs` — module `cl_parse::resolve`

## How it works

`Resolved` is the result: a list of edges and a list of `ExternalUse` rows. An `ExternalUse` says that a file uses a package outside the repository, and which names it takes from it. `leaves` drops a module from that list when a name inside it is listed, for example `de` beside `de::Visitor`.

For Rust visibility, `home_module` gives the module a symbol lives in. `visible_from` decides whether code in a module can name a symbol: private items only inside their module, `pub(crate)` items only inside their crate. `is_separate_target` marks files under `tests`, `benches` or `examples` outside `src`, which behave as crates of their own.

The `COMMON_*_METHODS` lists hold method names that the platform library has almost everywhere, so the resolver refuses a name-only guess on a receiver of unknown type.

A module with glob imports (`use a::*`, or a barrel file) must ask each glob target whether it can give a name. So the resolver builds a glob index the first time a module is asked. It splits the graph of glob targets into components, so a cycle of barrels is one unit. Each `Comp` knows which first segments it provides within `GLOB_HOPS` links. A barrel (more than `FEW_GLOBS` targets) groups targets by shared component. A component that cannot be told is `open` and is always searched; `leads_anywhere` decides that. `INDEX_NAMES` bounds the names all indexes may hold; past it each target is tested, with the same answer.

A call on a receiver of unknown type goes to `by_bare_name`, which groups the symbols of a name once: Rust by module and crate, C and C++ by declaring module (field `c_bare`). Other caches are in [[Lookup Module]] and [[C Module (resolve)]].

## Items

- `pub struct ExternalUse` — A `use` of a crate that is not part of the repository.
- `fn leaves(names: BTreeSet<String>) -> Vec<String>` — `names` without each one that only leads to another: `de` beside `de::Visitor`.
- `pub struct Resolved` — public struct; used by `Resolver::resolve`, `assert_same_edges`.
- `const TOOLCHAIN_CRATES: [&str; 5]` — crates that ship with the toolchain; never reported as integrations.
- `fn home_module(symbol: &Symbol) -> &str` — the module a Rust symbol is declared in: its qualified name without its own name, and without the type for a method (`module::Type::name`).
- `fn within(module: &str, outer: &str) -> bool` — `module` is `outer` or nested inside it.
- `fn is_separate_target(file: &str) -> bool` — A file of an integration test, a bench or an example: a crate of its own, whose items the library cannot name.
- `fn visible_from(symbol: &Symbol, module: &str) -> bool` — whether Rust code in `module` can name `symbol`: a private item in its own module and the ones inside it, a `pub(crate)` item in its crate, and an item of a test, bench or example only from that file.
- `const COMMON_CSHARP_METHODS: [&str; 52]` — the same for C#, whose method names are capitalized. The lookup is by exact name, so `Add` and `add` stay apart.
- `const COMMON_GO_METHODS: [&str; 52]` — the same for Go, whose exported names are capitalized: methods of the standard library that nearly every receiver of unknown type has.
- `const COMMON_KOTLIN_METHODS: [&str; 81]` — the same for Kotlin: the scope functions, the collection and string extensions and the infix functions of its standard library, which any receiver of unknown type may be given. They are extension functions of the platform, so a repository function of the same name is no answer.
- `const COMMON_C_METHODS: &[&str]` — the same for C and C++: the calls of the standard library, the C library and the usual containers that a receiver of unknown type nearly always means.
- `enum Want` — what a name stands for at the place it is written, in C and C++ code.
- `fn same_language(a: Language, b: Language) -> bool` — private function, returns `bool`; called by `BareIndex::new`, `Resolver::scan_bare_name`.
- [[Resolver]] — struct
- `type BareKey = (String, Language, String, bool)` — what `Resolver::by_bare_name` answers for: the name, the language of the caller, the crate of its module, and `private_here`.
- `const FEW_GLOBS: usize` — A module with at most this many glob targets tests each of them: a test is one probe of a set the targets share, and stores nothing for the module.
- `const INDEX_NAMES: usize` — the names that the unions of components and the indexes of barrels may hold together. Past it a component may provide any name and a barrel tests each of its targets, which costs time and no memory.
- `fn index_names() -> usize` — private function, returns `usize`; called by `Resolver::new`.
- `fn is_ambiguous(path: &str) -> bool` — whether a path's text may split into segments other than its own.

And 2 more items.

Submodules: [[C Module (resolve)]], [[Comp Module]], [[Edges Module]], [[Lookup Module]].

## Depends on

- [[Resolver]] — uses `Resolver`, `new`, `resolve_abs`, `with_crates`
- [[Language]] — uses `Language`, `is_c_family`
- [[Model Module]] — uses `Edge`
- [[Scan Module]] — uses `scan_repo`
- [[Symbol]] — uses `Symbol`
- [[SymbolKind]] — uses `SymbolKind`
- [[ParsedFile]] — uses `ParsedFile`
- [[UseImport]] — uses `UseImport`

## Used by

- [[cl-parse]] — from `build_glob_index`, `follows`, `is_unknown`, `lookup_c`
- [[Scan Module]] — from `a_vendored_tree_is_not_parsed_beside_the_projects_own_code`, `assert_same_edges`, `scans_a_c_project_with_header_and_source_pairs_edges`, `scans_fixture_repository`
- [[Resolver]] — from `Resolver`, `new`, `resolve_abs`
- [[cl-wiki]] — from `render_integration`
- [[Comp Module]] — from `GLOB_HOPS`
- [[Lookup Module]] — from `new`
- [[Manifests Module]] — from `describe`
- [[Index]] — from `external_uses`

## Tested by

41 tests in `crates/cl-parse/src/resolve/tests.rs` and `crates/cl-parse/src/resolve/tests/growth.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/gitintel.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`
- and 10 more

```sh
cargo test -p cl-parse --lib resolve::tests::
cargo test -p cl-parse --lib resolve::tests::growth::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test contracts
cargo test -p cl-wiki --test coverage
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test gitintel
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The tests in `crates/cl-parse/src/resolve/tests.rs` hold the glob index and the bare-name lookup, and the scan tests in `crates/cl-parse/src/scan/tests/` hold the edges and outside uses the whole resolver produces from a small repository. The `cl-wiki` test files (agent docs, contracts, coverage, decisions, git intelligence, briefing, pipeline) scan fixtures too, but check the wiki and reports built on the scan, not resolver rules. One health test pins a resolver rule: a call `v.retain(..)` on a receiver of unknown type, with a `retain` method elsewhere, gives exactly one Low confidence edge, and the cycle check does not count it.

The resolve tests promise that every speed-up leaves the answer unchanged. They build worlds of barrels, chains, diamonds, cycles, aliases, folder modules, names with colons and opaque Go, Kotlin and C# namespaces, and compare the indexed lookup with a mode that visits every glob target. A bare name gives the same answer cached and scanned in every language, C and C++ included. They also hold in place:

- A search goes six links deep and no further, and a name the module defines beats its globs.
- A segment with a colon, or one ambiguous path, never hides an answer.
- With no room for names, a barrel tests each target and the answers stay the same.

The tests in `crates/cl-parse/src/resolve/tests/growth.rs` and the large cases of `tests.rs` count work at growing sizes, so the cost stays near the size of the repository, not its square: barrels of 20,000 modules, umbrella headers, Python package imports, a C# test namespace that uses many namespaces, and a method name every class declares.

One test compares the full and indexed search on this repository; it runs only with `--ignored`.

Unprotected: no test names the `COMMON_*_METHODS` lists, and the work counts are upper bounds, so a small slowdown passes.

## Gotchas

- Each `COMMON_*_METHODS` list is for one language and is matched by exact name, so `Add` and `add` stay apart. For a listed name on an unknown receiver, only a private Rust method of the caller's own module can match; C and C++ callers get no match.
- `TOOLCHAIN_CRATES` keeps `std`, `core`, `alloc`, `proc_macro` and `test` out of the outside-package report.
- `MAX_REEXPORT_DEPTH` caps how far a chain of re-exports is followed, and `GLOB_HOPS` uses the same limit for globs. A longer chain is not followed, and the name stays unresolved.
- The glob index must give the same answer as visiting every target. When a new import or glob form is added, `leads_anywhere` and `is_unknown` must call the target open, or the index would hide a real match.
- A component chain is dropped without recursion on purpose, so a very long chain of barrels cannot overflow the stack.
- `ExternalUse` names are in name order and use the language's own style: `extract::Path` for Rust, `adapters.HTTPAdapter` for Python and Java.
- `same_language` treats C and C++ as one language, so they can match each other by name. Any other pair of languages never does.

## See also

- [[_index]]
- [[cl-parse]]
