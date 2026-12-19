---
tags: [core, cw-parse, module]
---

# C Module (resolve)

> How C and C++ code is resolved: modules, includes and the names a file sees.

## What it does

C and C++ have no import paths: a file sees a name only if a header it includes declares it. This module holds the resolver's side of that. It records which C modules exist and which includes link them, tells how many includes away a module sees another, and resolves a name written in a C module to the nearest header that declares it. It also answers a method call on a receiver of unknown type (`c_bare_name`) without scanning every symbol of that name.

## Source

- `crates/cw-parse/src/resolve/c.rs` — module `cw_parse::resolve::c`

## How it works

`see_c_modules` runs once. It collects the C-family modules and namespaces, then turns each glob use between two C modules into an include edge. Modules get numbers in `Includes`, with sorted lists of what each includes and what includes it.

`c_depth(module, home)` answers how far `module` sees `home`: 0 for itself, 1 for a direct include, 2 for anything further (the walk stops after eight includes), or none. A header nothing includes is answered at once. Otherwise `c_depth_of` keeps a `Walk` per asking module and goes one level deeper only when the question is not yet answered, on the cheaper side: the parents of `home`, or the frontier. Walks live in `Walks`; past about a million modules held, `shed` drops the oldest but the one in use. Answers never change, only the cost.

`c_bare_name` answers a call on a receiver of unknown type. On the first ask of a name, `c_bare_index` groups its C and C++ symbols once into a `CBareIndex`, by declaring module. A call then costs its own module's symbols plus the fewer of two sides, chosen in `c_seen_of`: the headers that declare the name, or the modules the caller's finished walk met (`Walks::ended`). It stops once two symbols of the caller's folder are seen. `Met` counts them: one symbol seen in all gives Medium, one in the caller's folder gives Low. A private call, or a folder name ending in a colon, falls back to `scan_bare_name`, the reference the tests compare with.

`c_home` finds a symbol's module. `c_sees` says a symbol is visible when it is in the same module, or is public and within sight. `lookup_c` tries the enclosing scopes first, then every symbol of the name, picks the nearest header, and gives nothing when two headers at the same distance declare it.

## Items

- `pub(super) struct CBareIndex<'a>` — the C and C++ symbols one bare name may mean, grouped as `Resolver::scan_bare_name` narrows them for a caller.
- `struct Met<'a>` — how many symbols were met, and the first of them.
- `const C_INCLUDE_DEPTH: u8` — how many includes deep a module sees: the walk stops there.
- `const C_WALK_ROOM: usize` — the walks the kept walks may hold together, in modules met. Past it the oldest are dropped: the questions of one file all come from one module.
- `fn walk_room() -> usize` — private function, returns `usize`; called by `Resolver::c_depth_of`.
- `pub(super) struct Includes` — the modules of C and C++ code by number, and what each includes.
- `pub(super) struct Walk` — A walk through includes from one module, as far as questions took it.
- `pub(super) struct Walks` — the walks kept, oldest first.

## Depends on

- [[Symbol]] — uses `Symbol`

## Used by

- [[cw-parse]] — from `c_bare_index`, `c_bare_name`, `c_depth_of`, `c_seen_of`
- [[Resolve Module]] — from `the_walk_one_question_at_a_time_sees_what_the_whole_walk_sees`
- [[Resolver]] — from `Resolver`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/contracts.rs`, `crates/cw-wiki/tests/coverage.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/gitintel.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`
- and 9 more

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test contracts
cargo test -p cw-wiki --test coverage
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test gitintel
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests in `crates/cw-parse/src/resolve/tests/growth.rs` hold these promises. Sources behind an umbrella header cost a few includes each, not the square of the repository. A header nothing includes costs nothing to ask about. The one-question-at-a-time walk gives the same depth as a full walk over chains, cycles and hubs, also after the kept walks are dropped. The tie rule, nearest header, private names and the depth limit give the same answers with a very small walk room as with a large one. A C++ method name that every class declares costs what the caller sees, not every symbol of the name. The grouped bare-name answer equals the scanned one, for C and C++, with walks kept and with almost no room, and both ways through `c_seen_of` are exercised. The `cw-wiki` tests only run the resolver in whole-repository runs. Unprotected: namespace stripping in `lookup_c`, constructors through `c_callee`, and the real limit of 2^20 modules, which tests replace with a small value.

## Gotchas

- `c_depth` caps its answer at 2, so near and far are told apart only as 1 and 2, but the walk itself goes up to eight includes.
- Two headers at the same distance that declare the same name give no answer, by design.
- A dropped walk is simply started again, so answers stay the same.
- `c_bare_name` must keep giving what `scan_bare_name` gives. Change one and you must change the other, or the grouped test fails.
- The grouped index is cached per name for the life of the resolver, built with the `accept` filter of the first call.
- `WALK_ROOM` and the step and scan counters exist only in tests.

## See also

- [[_index]]
- [[cw-parse]]
