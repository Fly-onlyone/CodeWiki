---
tags: [core, cl-wiki, module]
---

# Zones Module

> The folders of the vault, one for each kind of note, and the rule that limits how many notes of a kind the planner keeps.

## What it does

Names the top folders of the vault, one for each kind of note, and holds the rule that caps how many notes of a kind the planner keeps. The planner, the renderer and the file-level map all need these names, so they live in a module of their own and none of those has to import another for them.

## Source

- `crates/cl-wiki/src/zones.rs` — module `cl_wiki::zones`

## How it works

The five `ZONE_*` constants are the folder names: `00-Architecture` for the crate dependency flow and the startup flows, `01-Core` for a folder per unit (its suite notes sit there too), `03-Integrations` for the outside packages used most, `04-Patterns` for conventions, and `05-Operations` for build, test and run: the build note, the Testing guide, the workflow notes and the guide from push to release. The planner puts each note in one of them. The renderer matches on them to write the home note and each note's summary.

`cut` is the cap. The planner sorts candidates by rank and calls `cut` with a limit. `cut` keeps the first `limit` items and, behind them, every item for which the `pinned` test is true. A pinned item is one whose note an agent already explained. So a limit drops the least important notes, never an explained one.

## Items

- `pub const ZONE_ARCHITECTURE: &str` — the crate dependency flow and the startup flows.
- `pub const ZONE_CORE: &str` — A folder for each unit: its modules, types and folders.
- `pub const ZONE_INTEGRATIONS: &str` — the outside packages the code uses most.
- `pub const ZONE_PATTERNS: &str` — conventions to follow when adding code.
- `pub const ZONE_OPERATIONS: &str` — how to build, test and run the project.
- `pub(crate) fn cut<T>(ranked: &mut Vec<T>, limit: usize, pinned: impl Fn(&T) -> bool)` — keep the first `limit` of `ranked`, and behind them every one that is pinned: a limit drops the least important notes, never an explained one.

## Used by

- [[Stages Module]] — from `build_note`, `crate_flow_note`, `file_notes`, `index_notes`
- [[cl-wiki]] — from `render_home`, `summary_index`
- [[Filemap Module]] — from `choose_folders`, `make_folders`
- [[Plan Module]] — from `module_dir`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

This module has no test of its own. The pipeline tests build whole vaults from fixture repositories and read the notes by path, so they hold the folder names in place. The first run reads `01-Core/engine/OrderBook.md`, `00-Architecture/Crate Dependency Flow.md` and the home note's architecture heading. The explained-note tests read `03-Integrations/serde.md` and unit notes under `01-Core`. The test-suite tests read `05-Operations/Testing.md` and check that the operations map and the home note name it. The JavaScript and Python tests read units under `01-Core`, outside packages under `03-Integrations` and `05-Operations/Build and Test.md`. The move tests assert that a note changes its folder under `01-Core` from one crate to another, and that a startup flow under `00-Architecture` takes the new name of its program. A renamed constant would move these paths and the tests would fail.

The pipeline tests also protect the pinned part of `cut`: when a crate holds more types than the limit of notes, the explained note for the twelfth type keeps its place while a note nobody explained is removed, and the choice does not change on a later run. The inline tests of the file map do the same for folder notes.

The agent-docs suite reads a folder name back through the routing table of the briefing. The health suite writes a hand-made note under `04-Patterns` and reads `01-Core/shapes/shapes.md`, so it depends on the same paths. The decisions suite reads a module note under `01-Core` and a record under `07-Decisions`.

Left unprotected: the text of the constants beyond what a path assertion shows, and `cut` with a limit of zero, with nothing pinned, or with a list that is not ranked.

## Gotchas

- `cut` expects `ranked` to be in order already. It counts places from the start and does not sort.
- Pinned items past the limit stay, so a kind can hold more notes than its limit.
- The folder numbers skip `02`. The names are part of every note's path, so renaming one moves notes.
- `cut` is `pub(crate)`. The constants are public.

## See also

- [[_index]]
- [[cl-wiki]]
