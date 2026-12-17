---
tags: [core, cw-wiki, module]
---

# Zones Module

> The folders of the vault, one for each kind of note, and the rule that limits how many notes of a kind the planner keeps.

## What it does

Names the top folders of the vault, one for each kind of note, and holds the rule that caps how many notes of a kind the planner keeps. The planner, the renderer and the file-level map all need these names, so they live in a module of their own and none of those has to import another for them.

## Source

- `crates/cw-wiki/src/zones.rs` — module `cw_wiki::zones`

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
- [[cw-wiki]] — from `render_home`, `summary_index`
- [[Filemap Module]] — from `choose_folders`, `make_folders`
- [[Plan Module]] — from `module_dir`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

This module has no test of its own. The pipeline tests build whole vaults from fixture repositories and look at the paths of the notes, so they hold the folder names in place: a note lands under its zone folder (the first test reads `01-Core/engine/OrderBook.md` and the home note), JavaScript and Python units land under `01-Core`, outside packages under `03-Integrations`, and build and test guides under `05-Operations`. Pipeline tests also protect the pinned part of `cut`: an explained note keeps its place when the ranking would drop it, for a type note and for a folder note.

The health suite also depends on the zone paths: it reads `01-Core/shapes/shapes.md` and writes a hand-made note under `04-Patterns`, then checks drift on them. A renamed constant would break those paths too.

Left unprotected: the exact text of the folder constants beyond what a path assertion happens to show, and `cut` with a limit of zero, with nothing pinned, or with a list that is not ranked. A renamed constant moves every note and only the path tests would notice. The explanation, decisions and agent-docs suites only generate a wiki and check nothing about zones.

## Gotchas

- `cut` expects `ranked` to be in order already. It counts places from the start and does not sort.
- Pinned items past the limit stay, so a kind can hold more notes than its limit.
- The folder numbers skip `02`. The names are part of every note's path, so renaming one moves notes.
- `cut` is `pub(crate)`. The constants are public.

## See also

- [[_index]]
- [[cw-wiki]]
