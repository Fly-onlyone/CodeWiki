---
tags: [core, cl-parse, module]
---

# Lookup Module

> Resolving a path written at a use site, and a name that has no path.

## What it does

This module answers one question for the resolver: what does the name written at this use site mean? `Resolver::lookup` takes a path as written, the module it was written in and the enclosing type, and returns the symbol it names. `lookup_from` adds the scopes around the call, so an item declared inside a function is seen by the code around it. When no path works, `by_bare_name` falls back to the bare name alone, as for a method call on a receiver whose type is unknown. It sends Rust and C-family callers to a grouped lookup, and the rest to a cached scan.

## Source

- `crates/cl-parse/src/resolve/lookup.rs` — module `cl_parse::resolve::lookup`

## How it works

`lookup` first sends C and C++ modules to `lookup_c` (see [[C Module (resolve)]]). Otherwise it makes an absolute path with `absolutize`. A path that starts with `crate`, `self`, `super` or `Self` is resolved at once with `resolve_abs`. A C# module goes to `lookup_csharp`, which tries direct symbol lookups: the alias, the current namespace, a crate name, then the `using`s and enclosing namespaces that `glob_positions` says can hold the name. Other languages build candidates in order: the import target of the first segment, the path under the current module, and the path as a crate name. The first that resolves wins. If none does, the globs of the module are tried, again only at the positions `glob_positions` suggests.

`lookup_from` calls `lookup`, then walks outward from `from` toward the module. It skips class bodies, because a bare name inside a method never means a sibling member. C# classes are the exception, for partial types, but a constructor never matches.

`by_bare_name` is the fallback by name. Rust goes to `rust_bare_name`, and C and C++ go to `c_bare_name`. Other languages use `scan_bare_name`, with the answer cached per name, language, crate and `private_here`, since it does not depend on the caller's module.

`rust_bare_name` builds a `BareIndex` once for each name, grouping the symbols that `accept` takes: all, by crate and by declaring module. A call reads only the group of its own module and the groups for the crate and for all. A name that only one method has is taken (medium confidence) if the caller can see it. Next, one method in the caller's crate is taken (low). Last, one in the caller's own module is taken (low). With `private_here`, only a private method of the caller's module counts. `scan_bare_name` stays as the plain reference with the same rules.

## Items

- `pub(super) struct BareIndex<'a>` — the Rust symbols one bare name may mean, grouped as `Resolver::scan_bare_name` narrows them for a caller.

## Depends on

- [[Resolve Module]] — uses `home_module`, `same_language`
- [[Language]] — uses `from_path`
- [[Symbol]] — uses `Symbol`

## Used by

- [[cl-parse]] — from `rust_bare_name`
- [[Resolver]] — from `Resolver`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/gitintel.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`
- and 10 more

```sh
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

The tests in `crates/cl-parse/src/resolve/tests.rs` hold the promise that the grouped bare-name lookup gives exactly the answer of the plain scan. One test compares `scan_bare_name` and `by_bare_name`, the second ask coming from the cache, across several languages, several modules (some with extra colons), many names and both values of `private_here`. The cases include private, public and crate-wide methods, a crate the caller cannot reach, a function that `accept` rejects, and a symbol in an integration test. A test in `crates/cl-parse/src/resolve/tests/growth.rs` does the same for C and C++ callers, with walks kept and with almost no room for them.

Other tests count work: a TypeScript method name that every class declares is scanned once, and a Rust or C++ one costs about the caller's own module per call, not every symbol. A C# test counts the namespaces tried for each name and checks that the index gives the same answers as trying all of them.

Many tests also run `lookup`, `lookup_from` and `resolve_abs` with every glob visited and with the index, and require equal answers. That covers the glob fallback of `lookup`.

The `cl-wiki` integration tests run the resolver end to end and say little about this module in particular.

Unprotected: the exact confidence for each tie, and the walk outward in `lookup_from` beyond the equal-answers check. The work counts are upper bounds, so a slow but within-limit regression passes.

## Gotchas

- A crate name that ends with a colon (such as `b:`) is sent to `scan_bare_name`. The groups use the text before the first `::`, so they cannot answer for it.
- `BareIndex` is built with the first `accept` that asks for a name and then kept. `accept` must be the same for every call, or the cache gives a wrong answer.
- A name never matches a symbol in another language, Java and Kotlin included.
- Counters such as `bare_scanned` and `glob_steps` exist only under `cfg(test)`.

## See also

- [[_index]]
- [[cl-parse]]
