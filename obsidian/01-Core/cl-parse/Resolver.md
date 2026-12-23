---
tags: [core, cl-parse]
---

# Resolver

> `Resolver` struct defined in `cl_parse::resolve` with 7 methods.

## What it does

The `Resolver` turns the loose facts of all files into the edges of the code graph (calls, imports, implements, references, declares). The scanner only records names as they were written, such as a call to `shout`. The resolver decides which symbol that name means, with no compiler, using the imports, modules and symbols it knows. It also lists which outside packages each file uses. One resolver serves every language, with special lookups for C and C++ (`lookup_c`) and C# (`lookup_csharp`).

## Source

- `crates/cl-parse/src/resolve.rs` — definition of `Resolver`

## How it works

`new` indexes every symbol by qualified name and by bare name. It collects the Go, Kotlin, C and C++ modules, calls `see_c_modules` and `see_enclosing_namespaces`, then reads every import and stores it as module, alias, absolute path. Globs are stored apart, and a target globbed twice is kept once. `with_crates` adds the dependency list of each Cargo package.

`lookup` resolves a path written inside a module. A C or C++ module goes to `lookup_c` and a C# namespace to `lookup_csharp`. Otherwise it builds candidates in order: through an import, relative to the module, as a crate name. If none resolves, it tries the glob imports, but only the targets that `glob_positions` says can provide the first segment. `resolve_abs` follows re-exports through imports and globs up to `MAX_REEXPORT_DEPTH`, but not out of C#, Go or Kotlin modules, where an import binds a name in one file. `lookup_from` also checks the scopes around the caller, so an item declared inside a function is found. A class body is not such a scope.

`resolve` goes file by file. An import that resolves gives an Imports edge. One that does not, and names no local module, crate or toolchain crate, becomes an outside use. Module declarations give Declares edges, and impls of a trait give Implements. A plain call that resolves gives a High confidence edge. A method call on a known `self` type is Medium. When the type is unknown, `by_bare_name` matches by name alone and gives Low. It reads an index built once per name: a `BareIndex` for Rust (field `rust_bare`), a `CBareIndex` for C and C++ (field `c_bare`). `scan_bare_name` is the plain scan both must agree with.

For C and C++, `c_depth` asks how many includes away a module sees another, walking one level further only when a question needs it.

## Items

Declared as `pub struct Resolver<'a>`.

Members:

- `new` — public method, returns `Self`; called by `Scan::resolve`.
- `pub(crate) fn visit_all_globs(&self, all: bool)` — tests: visit every glob target, or only the ones that can provide a name.
- `fn see_enclosing_namespaces(&mut self)` — C# code sees the types of the namespaces around its own without a `using`: in `A.B.C`, the types of `A.B` and `A`. Each namespace of a C# file opens its ancestors as glob imports, nearest first. These are no import of any file, so they give no import edge.
- `absolutize` — rewrite `crate`, `self`, `super` and `Self` prefixes to absolute form. Paths with no such prefix are returned unchanged (still relative).
- `fn resolve_abs(&self, segs: &[String], depth: usize) -> Option<&'a Symbol>` — resolve an absolute path, following re-exports through `use` aliases and glob imports of the modules along the way. A segment that names an item of its module is that item: the globs of the module are not searched for it, as Rust's own items shadow its glob imports. Without that, modules that glob each other (a crate root's `use app::*`, `app`'s `pub(crate) use render::*`, each child's `use crate::*`) give every module path endless aliases (`app::render::app::menus::…`), and each name that resolves to nothing tried all of them to the depth limit: some ten thousand steps for each name, which never ended on a real crate.
- `fn is_opaque(&self, module: &str) -> bool` — whether a module is one whose imports and globs a path is never followed through.
- `pub fn with_crates(mut self, crates: &'a [CrateInfo]) -> Self` — tell the resolver which crates each Cargo package depends on, so that a name never matches a method in a crate the caller cannot reach.

## Depends on

- [[Resolve Module]] — uses `BareKey`, `MAX_REEXPORT_DEPTH`, `index_names`
- [[C Module (resolve)]] — uses `CBareIndex`, `Includes`, `Walks`
- [[cl-parse]] — uses `glob_positions`, `see_c_modules`
- [[Comp Module]] — uses `Follows`, `GlobIndex`
- [[Lookup Module]] — uses `BareIndex`
- [[Confidence]] — uses `Confidence`
- [[Language]] — uses `from_path`
- [[Symbol]] — uses `Symbol`

## Used by

- [[Resolve Module]] — from `a_bare_name_gives_the_same_answer_cached_and_scanned`, `assert_same_answers`, `resolver`, `steps`
- [[cl-parse]] — from `glob_successors`, `leads_anywhere`, `lookup`, `lookup_from`
- [[Scan Module]] — from `resolve`

## Tested by

41 tests inline in `crates/cl-parse/src/resolve.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/gitintel.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`
- and 9 more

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

The tests in `crates/cl-parse/src/resolve/tests.rs` and `crates/cl-parse/src/resolve/tests/growth.rs` hold the glob search, the bare-name lookup and the C include walks of the `Resolver`. The scan tests in `crates/cl-parse/src/scan/tests/` write small repositories to a temporary folder, run `scan_repo` and look at the edges. The `cl-wiki` tests scan fixtures but check the reports they produce. One health test pins a resolver rule: a call `v.retain(..)` on a receiver of unknown type, with a `retain` method elsewhere, gives exactly one Low confidence edge, and the cycle check ignores it.

The resolve tests hold one promise: no cache or index changes an answer. Barrels, chains, diamonds, cycles, aliases and opaque Go, Kotlin and C# namespaces give the same result with the glob index as with a visit of every target, for `lookup`, `lookup_from` and `resolve_abs`; the six-link depth limit is pinned. The grouped Rust and C bare-name lookups give what a full scan gives, also with almost no room for kept walks, and the C tie rule and nearest-header rule are pinned. The growth tests count work, which must stay near the size of the repository, not its square: umbrella headers, Python package imports, and a method name that every class declares.

The scan tests hold in place:

- A call through a `pub use` re-export reaches its target with High confidence; Implements, References, Imports and Declares edges appear.
- A bare method name matches only in a crate the caller depends on, and never across languages.
- Per language: Python roots, TypeScript aliases, Java and Kotlin in one package, C# namespaces, Go modules, and C and C++ header pairs. A name two headers declare stays unbound.
- A scan run twice gives equal results.

Unprotected: the confidence ladder is checked only where a fixture hits it, and the drop of a self-calling edge has no named test.

## Gotchas

- Resolution is a guess without a compiler, so each edge carries a confidence of High, Medium or Low.
- A path that does not resolve is never guessed for a plain call. It is assumed to name something outside the repository.
- A name never matches a symbol in another language. Paths and imports cross between Java and Kotlin, but bare-name matching does not. C and C++ count as one language.
- Bare-name matching for Rust respects visibility and crate dependencies. A crate the caller does not depend on cannot be matched, and common names such as `len` or `get` match only a private method in the caller's own module.
- Tests, benches and examples count as separate crates. Their items are visible only from the same file.
- In C and C++, a name that two headers at the same include distance both declare names nothing. Private symbols of another module are never seen.
- Edges are de-duplicated. The `site` kept is the earliest call place.
- A caller equal to its target is dropped, so recursion gives no edge.
- The glob index is a speed-up only. Its caches fill on first use, so a `Resolver` is not shared between threads.

## See also

- [[_index]]
- [[Resolve Module]]
