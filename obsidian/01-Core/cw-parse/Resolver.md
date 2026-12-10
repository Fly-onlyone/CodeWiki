---
tags: [core, cw-parse]
---

# Resolver

> `Resolver` struct defined in `cw_parse::resolve` with 28 methods.

## What it does

The `Resolver` turns the loose facts of all files into the edges of the code graph (calls, imports, implements, references, declares). The scanner only records names as they were written, such as a call to `shout`. The resolver decides which symbol that name means, with no compiler, using the imports, modules and symbols it knows. It also lists which outside packages each file uses. One resolver serves every language, with special lookups for C and C++ (`lookup_c`) and C# (`lookup_csharp`).

## Source

- `crates/cw-parse/src/resolve.rs` — definition of `Resolver`

## How it works

`new` indexes every symbol by qualified name and by bare name. It collects the Go, Kotlin, C and C++ modules, calls `see_c_modules` and `see_enclosing_namespaces`, then reads every import and stores it as module, alias, absolute path. Globs are stored apart. `with_crates` adds the dependency list of each Cargo package.

`lookup` resolves a path written inside a module. A C or C++ module goes to `lookup_c` and a C# namespace to `lookup_csharp`. Otherwise it builds candidates in order: through an import, relative to the module, as a crate name. If none resolves, it tries the glob imports, but only the targets that `glob_positions` says can provide the first segment, from an index that is built once for each module and shared by targets in the same component. `resolve_abs` follows re-exports through imports and globs up to a fixed depth (`MAX_REEXPORT_DEPTH`). It does not follow imports out of C#, Go or Kotlin modules, because there an import binds a name in one file and re-exports nothing. `lookup_from` also checks the scopes around the caller, so an item declared inside a function is found. A class body is not such a scope.

`resolve` goes file by file. An import that resolves gives a file-to-file Imports edge. One that does not, and names no local module, crate or toolchain crate, becomes an outside use. Module declarations give Declares edges, and impls of a trait give Implements. A plain call that resolves gives a High confidence edge. A method call on a known `self` type is Medium. When the type is unknown, `by_bare_name` matches by name alone and gives Low. Outside Rust and the C family its answer is remembered for each name, language and crate. Value and type mentions give References.

## Items

Declared as `pub struct Resolver<'a>`.

Members:

- `new` — public method, returns `Self`; called by `scan_repo`.
- `pub(crate) fn visit_all_globs(&self, all: bool)` — tests: visit every glob target, or only the ones that can provide a name.
- `fn see_c_modules(&mut self, symbols: &[Symbol], files: &[(String, ParsedFile)])` — find the modules of C and C++ code, what each includes, and the namespaces that were declared.
- `fn c_seen(&self, module: &str) -> Rc<HashMap<String, u8>>` — the modules `module` sees, nearest first: itself, what its files include, and what those include. Transitive, as the preprocessor is.
- `fn c_home<'s>(&self, symbol: &'s Symbol) -> Option<&'s str>` — the module a C or C++ symbol is declared in.
- `lookup_c` — resolve a name written in a C or C++ module. The enclosing scopes of `from` come first (the class, then the module), then whatever the module sees, the nearest header first. A name that two headers at the same distance both declare names nothing.
- `fn see_enclosing_namespaces(&mut self)` — C# code sees the types of the namespaces around its own without a `using`: in `A.B.C`, the types of `A.B` and `A`. Each namespace of a C# file opens its ancestors as glob imports, nearest first. These are no import of any file, so they give no import edge.
- `absolutize` — rewrite `crate`, `self`, `super` and `Self` prefixes to absolute form. Paths with no such prefix are returned unchanged (still relative).
- `fn resolve_abs(&self, segs: &[String], depth: usize) -> Option<&'a Symbol>` — resolve an absolute path, following re-exports through `use` aliases and glob imports of the modules along the way.
- `fn is_opaque(&self, module: &str) -> bool` — whether a module is one whose imports and globs a path is never followed through.
- `fn follows(&self) -> &Follows` — the segments that follow each prefix of the paths the resolver knows.
- `fn build_glob_index(&self, globs: &[Vec<String>]) -> GlobIndex` — index the glob targets of `module`: which first segments each can provide, itself and through the globs it has in turn. A target that cannot be told is `open`.
- `fn glob_successors(&self, target: &[String]) -> &[Vec<String>]` — the globs of the module a glob target names, with each target once.
- `fn provided(&self, target: &[String]) -> Rc<Comp>` — the component of globs that the target `target` is in. The graph below the target is split into components once (Tarjan's algorithm, iterative), and each component is kept for every target in it.
- `fn finish_component(&self, members: &HashSet<&[String]>)` — record the component of globs that is made of the targets `members`, which lead to components that are recorded already.
- `fn glob_positions(&self, module: &str, first: &str, globs: &[Vec<String>]) -> Vec<usize>` — the positions, ascending, of the glob targets of `module` that can resolve a path that starts with `first`: every other target gives nothing, so the search skips it.
- `lookup` — resolve a path as written at a use site inside `module`.
- `lookup_from` — `Self::lookup`, then the scopes enclosing `from`: an item declared inside a function is visible to the code around it.
- `pub fn with_crates(mut self, crates: &'a [CrateInfo]) -> Self` — tell the resolver which crates each Cargo package depends on, so that a name never matches a method in a crate the caller cannot reach.
- `pub fn resolve(&self, files: &[(String, ParsedFile)]) -> Resolved` — build every edge for the repository.

And 8 more items.

## Depends on

- [[Resolve Module]] — uses `BareKey`, `COMMON_CSHARP_METHODS`, `COMMON_C_METHODS`, `COMMON_GO_METHODS`
- [[Model Module]] — uses `Edge`, `EdgeKind`, `file_node`
- [[Language]] — uses `Language`, `from_path`, `is_c_family`
- [[SymbolKind]] — uses `SymbolKind`, `is_type`
- [[cw-parse]] — uses `enter`
- [[C Module]] — uses `NAMESPACE_ATTR`
- [[Kotlin Module]] — uses `EXTENSION_ATTR`
- [[Confidence]] — uses `Confidence`

## Used by

- [[Scan Module]] — from `scan_repo`

## Tested by

32 tests inline in `crates/cw-parse/src/resolve.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/contracts.rs`, `crates/cw-wiki/tests/coverage.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/gitintel.rs`, `crates/cw-wiki/tests/health.rs`
- and 4 more

```sh
cargo test -p cw-parse --lib resolve::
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

The tests inside `crates/cw-parse/src/resolve.rs` hold the glob search of the `Resolver`, and the scan tests in `crates/cw-parse/src/scan.rs` write small repositories to a temporary folder, run `scan_repo` and look at the edges. The `cw-wiki` tests scan fixtures too but check the wiki they produce.

The inline tests hold one promise: the glob index never changes an answer. Barrels, chains, diamonds, cycles, aliases and opaque Go, Kotlin and C# namespaces give the same result with the index as with a visit of every glob target. The search stops six globs away. A name the module defines beats its globs. A colon in a segment, or an ambiguous path, never hides an answer. With no room left for names, the resolver falls back to testing each target and answers the same. Work stays small: a barrel's names cost a few steps each, and a target that many modules glob is stored once.

The scan tests hold in place:

- A call through a `pub use` re-export reaches its target with High confidence. Implements, References, file Imports and Declares edges appear.
- A call edge keeps the place of the first call.
- A bare method name matches only in a crate the caller depends on, and never across languages.
- Per language: Python roots, TypeScript aliases and pnpm packages, Java and Kotlin in one package, C# namespaces, Go modules, and C and C++ header pairs, including a name that two headers declare, which stays unbound.
- A scan run twice gives equal results.

Left unprotected: the confidence ladder is checked only where a fixture hits it. The rule that tests, benches and examples are separate crates, Rust visibility in `by_bare_name`, and the drop of a self-calling edge have no named test. A failing scan test tells you an edge moved, not which lookup step moved it.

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
