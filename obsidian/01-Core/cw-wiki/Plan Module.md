---
tags: [core, cw-wiki, module]
---

# Plan Module

> Concept selection: decide which notes a repository gets.

## What it does

Decides which wiki notes a repository gets. The vault is a set of curated concept notes, not one page per file, so something must pick the crates, modules, types, flows, integrations and patterns worth a note. `plan` does this from structural facts only (symbols, edges, ranks, manifests). It uses no model, so the same facts always give the same plan. The note generator calls it, and the renderer reads the resulting `Plan`.

## Source

- `crates/cw-wiki/src/plan.rs` — module `cw_wiki::plan`

## How it works

`Repo::new` or `Repo::at` builds lookup tables over the scanned facts: symbols by name, children by parent, callers and callees, implementors, and page rank. `Repo::at` also reads the manifests and builds the test map, which `Repo::new` leaves empty.

`plan` then adds notes in this order:

1. One crate note per unit.
2. Module notes for modules that define something. In Rust, a private inline module needs 3 or more items. Outside Rust every file is a module, so it needs 3 items or 5 nested symbols. Tests and files covered by an adopted note are skipped. The best 300 by rank are kept.
3. Type notes: per unit, the public types in the top quarter by rank, plus any with 3 or more children or 2 or more implementors, at most 12.
4. Ownership: each symbol is mapped to the nearest enclosing note, falling back to its crate note.
5. A dependency flow for 2 or more units, and up to 3 startup flows per unit.
6. Integrations (at most 15), patterns (at most 10), a build note, and notes for source no parser maps.
7. Test notes: one suite note per group of test files, in the folder of its unit. When the repository has tests or scripts of tests, one `Testing` operations note.
8. One `_index` map per folder, then the home note.

Test notes come after the others so a repository keeps every name it had before. Folders come from the `ZONE_*` constants of [[Zones Module]].

`pinned` holds the notes an agent explained. Every limit goes through `cut`, which keeps pinned notes past the limit.

`startup_messages` walks calls breadth-first from an entry point, to depth 4, keeping only calls that cross between note owners. It stops at 14 messages and drops a flow with fewer than 2.

## Items

- `const MAX_SUITE_SOURCES: usize` — files a suite note cites, those with the most tests.
- `const MAX_FLOWS_PER_UNIT: usize` — startup flows drawn for one unit with several entry points.
- `const MIN_MODULE_ITEMS: usize` — outside Rust every file is a module, so only those that hold this many items, or this many symbols counting nested ones, get a note.
- `pub struct FlowMessage` — one step of a startup flow: `from` note calls into `to` note.
- `pub enum Subject` — public enum; used by `Planned`.
- `pub struct Planned` — public struct; used by `Doc::new`, `Plan`, `RenderCtx::render`, `RenderCtx::render_crate` and 16 more.
- `pub struct Plan` — public struct; used by `RenderCtx`, `RenderCtx::new`, `generate_with`, `plan` and 1 more.
- [[Repo]] — lookup tables over the scanned facts.
- `fn is_dotnet_build_file(path: &str) -> bool` — A file that builds or configures a .NET solution: the solution itself, the files every project below a folder takes, the SDK pin.
- `fn module_title(module: &Symbol) -> String` — title of the note about `module`. A TypeScript `index` file is named after its folder.
- `fn is_test_path(qualified: &str) -> bool` — private function, returns `bool`; called by `Repo::is_test`.
- `fn module_dir(unit: &Unit, module: &str) -> String` — vault folder for notes about `module` and the types it defines.
- `fn files_of(symbol: &Symbol) -> Vec<String>` — the file a symbol stands in and, for C and C++ code, the files that define what a header declares: a change in either changes the note.
- `fn enclosing_module<'a>(repo: &Repo<'a>, symbol: &'a Symbol) -> &'a str` — nearest enclosing module of a symbol (itself when it is a module).
- `pub fn plan(repo: &Repo, covered: &HashMap<String, String>, pinned: &HashSet<String>) -> Plan` — select notes. `covered` maps source files already documented by adopted notes to the id of the adopted note; those files get no new module or type notes. `pinned` holds the ids of the notes a coding agent explained. Which modules, types, integrations and patterns get a note is a ranking with limits, and a ranking moves when other code changes. A pinned note keeps its place for as long as what it describes exists, so that an explanation is lost only with its subject.
- `fn startup_messages(repo: &Repo, owner: &HashMap<String, String>, entry: &str) -> Vec<FlowMessage>` — follow calls outward from an entry point and keep those that cross from one note into another.

And 7 more private items with no comment.

## Depends on

- [[Repo]] — uses `Repo`, `calls_from`, `children_of`, `descendants`
- [[Zones Module]] — uses `ZONE_ARCHITECTURE`, `ZONE_CORE`, `ZONE_INTEGRATIONS`, `ZONE_OPERATIONS`
- [[Suites Module]] — uses `Suite`, `runner_configs`, `scripted_tests`, `suites`
- [[Language]] — uses `from_path`, `has_symbol_support`, `is_c_family`
- [[Filemap Module]] — uses `FileMap`, `build`
- [[Unit]] — uses `Unit`, `is_rust`
- [[Units]] — uses `all_rust`, `index_of`
- [[C Module]] — uses `IMPL_ATTR`

## Used by

- [[RenderCtx]] — from `RenderCtx`, `new`, `render`, `render_crate`
- [[Generate Module]] — from `carry_moves`, `follow_units`, `generate_with`, `planned_path`
- [[cw-wiki]] — from `render_suite`, `render_testing`
- [[Render Module]] — from `new`
- [[Test Notes Module]] — from `tested`
- [[Repo]] — from `is_test`

## Tested by

1 test inline in `crates/cw-wiki/src/plan.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-wiki --lib plan::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline test pins `is_test_path`: whole path segments such as `tests` and `benches` mark a test, a similar name does not.

The other tests reach `plan` only through a full generation of fixture repositories. They hold what a reader sees of it: which crates, modules, types, flows, integrations and patterns get notes, that suite and Testing notes appear for a repository with tests, that notes an agent explained stay in the plan, and that a second run of an unchanged repository plans the same notes under the same names.

Left unprotected: no test aims at the numeric caps (300 modules, 12 types per crate, 15 integrations, 10 patterns) or at the cut rule that drops the rest, and the depth and message limits of startup flows are checked only on small fixtures. The rules for C and C++ header files and .NET build files are exercised only where a fixture happens to use them.

## Gotchas

- Ownership is computed before flows. `startup_messages` needs `owner`, so a symbol with no owner is invisible to a flow.
- Files in `covered` get no module or type notes, and their symbols belong to the adopted note.
- Each selection is sorted by rank, cut to a cap, then sorted again by name. Caps such as 300 modules and 12 types per crate silently drop the rest, except pinned notes.
- A private type is planned only when an agent explained it already.
- `is_test_path` matches whole path segments (`tests`, `test`, `benches`, `examples`), so `testing_tools` is not a test.
- A unit's first declared entry carries the unit's name. Later entries are named after themselves.
- A startup flow beyond the three per unit is drawn only if it is pinned.
- A C or C++ note also cites the files that implement what a header declares.
- A repository read from facts alone (`Repo::new`) has no test map, so it plans no suite notes.

## See also

- [[_index]]
- [[cw-wiki]]
