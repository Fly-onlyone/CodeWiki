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

`Repo::new` or `Repo::at` builds lookup tables over the scanned facts. `Repo::at` also reads the manifests and builds the test map, which `Repo::new` leaves empty. The modules of each unit are collected once, when `module_count` or `top_modules` first asks.

`plan` then adds notes in this order:

1. One crate note per unit.
2. Module notes for modules that define something. A private inline Rust module needs 3 or more items. Outside Rust a file needs 3 items or 5 nested symbols. Tests and files covered by an adopted note are skipped. The best 300 by rank are kept.
3. Type notes: per unit, the public types in the top quarter by rank, plus any with 3 or more children or 2 or more implementors, at most 12.
4. Ownership: each symbol is mapped to the nearest enclosing note, else its crate note.
5. A dependency flow for 2 or more units, and up to 3 startup flows per unit.
6. Integrations (at most 15), patterns (at most 10), a build note, and notes for source no parser maps.
7. Test notes: one suite note per group of test files, and one `Testing` note.
8. CI notes: one per workflow file, and one `From Push to Release` guide.
9. One `_index` map per folder, then the home note.

Test and CI notes come last among the content notes so existing names stay. Folders come from the `ZONE_*` constants of [[Zones Module]].

`pinned` holds the notes an agent explained. Every limit goes through `cut`, which keeps pinned notes past the limit.

`startup_messages` walks calls breadth-first from an entry point, to depth 4, keeping calls that cross between note owners. It stops at 14 messages; a flow with fewer than 2 is dropped.

## Items

- `const MAX_SUITE_SOURCES: usize` — files a suite note cites, those with the most tests.
- `const MAX_FLOWS_PER_UNIT: usize` — startup flows drawn for one unit with several entry points.
- `const MIN_MODULE_ITEMS: usize` — outside Rust every file is a module, so only those that hold this many items, or this many symbols counting nested ones, get a note.
- `pub struct FlowMessage` — one step of a startup flow: `from` note calls into `to` note.
- `pub enum Subject` — public enum; used by `Planned`.
- `pub struct Planned` — public struct; used by `Dirs`, `Dirs::in_dir`, `Doc::new`, `NoteInput` and 47 more.
- `pub struct Plan` — public struct; used by `Dirs::new`, `Pass`, `RenderCtx`, `RenderCtx::new` and 5 more.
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

Submodules: [[Stages Module]].

## Depends on

- [[Stages Module]] — uses `build_note`, `crate_flow_note`, `file_notes`, `home_note`
- [[Repo]] — uses `Repo`, `calls_from`, `children_of`
- [[C Module]] — uses `IMPL_ATTR`
- [[Filemap Module]] — uses `FileMap`
- [[Suites Module]] — uses `Suite`
- [[Words Module]] — uses `title_case`
- [[Zones Module]] — uses `ZONE_CORE`
- [[Symbol]] — uses `Symbol`

## Used by

- [[cw-wiki]] — from `input_of`, `reading_path`, `render_crate`, `render_crate_flow`
- [[Stages Module]] — from `build_note`, `crate_flow_note`, `file_notes`, `home_note`
- [[Sync Module]] — from `carry`, `describe_packages`, `freeze_names`, `hand_zones`
- [[Generate Module]] — from `NoteInput`, `Pass`, `generate_with`
- [[Moves Module]] — from `carry_moves`, `follow_units`, `requalify_names`
- [[Render Module (render)]] — from `Dirs`, `in_dir`, `new`
- [[RenderCtx]] — from `RenderCtx`, `new`, `render`
- [[Render Module]] — from `new`, `the_functions_of_each_note_are_the_ones_a_pass_over_all_symbols_finds`

## Tested by

2 tests inline in `crates/cw-wiki/src/plan.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --lib plan::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

Two inline tests sit in `crates/cw-wiki/src/plan.rs`. One pins `is_test_path`: whole path segments such as `tests` and `benches` mark a test, a similar name does not. The other builds a repository of several units in several languages and checks that `Repo::module_count` and `Repo::top_modules`, which read a list built once, agree with a pass over all symbols for every unit.

The other tests reach `plan` only through a full generation of fixture repositories. They hold what a reader sees of it:

- which crates, modules, types, flows and integrations get notes, for Rust, React, pnpm, Python and Go fixtures;
- that a second run of an unchanged repository plans the same notes under the same names;
- that a note an agent explained keeps its place when the ranking would drop it, while a note nobody explained follows the ranking;
- that notes follow their subject when a type moves between crates or a unit changes its folder, and that a move with two possible ends carries nothing;
- that suite notes are planned per folder, per big test file and for tests beside the code, that a suite lists at most forty files, and that a test file split into modules keeps its note;
- that a crate with no tests of its own says whether tests of another crate lie within three steps;
- that an explained note whose subject is gone waits in a retire proposal.

The health, decisions and agent-docs suites use the plan only as the source of the notes they work on.

Left unprotected: the numeric caps on modules, types, integrations and patterns, and the cut rule that drops the rest. Startup flow limits are checked only on small fixtures, and the rules for C and C++ headers and .NET build files only where a fixture happens to use them.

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
- A suite note cites at most 10 files, those with the most tests.

## See also

- [[_index]]
- [[cw-wiki]]
