---
tags: [core, cl-wiki, module]
---

# Stages Module

> The stages of `super::plan`: each decides one kind of note and adds it to the list, in the order the notes were first made, so that no name a note reserved earlier can change.

## What it does

`plan` decides which notes the wiki will have. It does this in stages, and each stage in this module decides one kind of note and appends it to the list: units, modules, types, flows, integrations, patterns, build, unmapped files, test suites, workflows, folder maps and the home note. The order matters, because a note reserves its file name when it is first made. Later stages must not change a name an earlier one reserved.

## Source

- `crates/cl-wiki/src/plan/stages.rs` — module `cl_wiki::plan::stages`

## How it works

`Pins::of` splits the ids of explained notes by prefix (`mod:`, `type:`, `integration:`, `pattern:`). A pinned subject stays in the plan even when ranking would drop it.

`unit_notes` makes one note per unit, sourced from its manifests and its root file, or its five largest modules when it has no root. `module_notes` picks modules that define something: for Rust, nested ones that are not small private inline modules; for other languages, enough items or enough descendants. Files that adopted notes cover are skipped. They are ranked, cut to a cap with pinned ones kept, then sorted by name. `type_notes` works per unit: the top quarter by rank, plus types with three or more children or two or more implementors, cut to a cap. `owners` records which note documents each symbol.

The remaining stages add flows, integrations, patterns, the build note, file-level notes for unmapped languages, suites, the testing guide, workflow notes, folder index notes and the home note. Suites, the testing guide and workflows come late so that a repository without tests or workflows keeps every earlier name.

## Items

- `pub(super) struct Pins<'a>` — the ids of the notes an agent explained, by the kind of note.
- `pub(super) fn unit_notes(repo: &Repo, notes: &mut Vec<Planned>)` — A note for each unit.
- `module_notes` — modules: everything below a crate root that defines something.
- `type_notes` — key types per crate.
- `owners` — ownership: which note documents each symbol.
- `pub(super) fn crate_flow_note(repo: &Repo, notes: &mut Vec<Planned>)` — the flow of dependencies between the units.
- `startup_flow_notes` — the startup flow of each entry point of each unit.
- `pub(super) fn integration_notes(repo: &Repo, pins: &Pins, notes: &mut Vec<Planned>)` — integrations: external crates used widely enough to matter.
- `pub(super) fn pattern_notes(repo: &Repo, pins: &Pins, notes: &mut Vec<Planned>)` — patterns: traits implemented by several types.
- `pub(super) fn build_note(repo: &Repo, notes: &mut Vec<Planned>)` — how to build and test the repository.
- `file_notes` — source no parser maps: a note for each unit and each folder that holds enough of it. They come last among the content notes, so that no name a note above has reserved can change.
- `pub(super) fn suite_notes(repo: &Repo, notes: &mut Vec<Planned>) -> Vec<Suite>` — test suites: a note for each group of test files, beside the notes of its unit. They come after the notes above, so that a repository with tests keeps every name it had before they got notes.
- `pub(super) fn testing_note(repo: &Repo, notes: &mut Vec<Planned>)` — the guide to the tests, for a repository that has some: detected by the test map, or scripts and notes of tests beside them.
- `pub(super) fn workflow_notes(repo: &Repo, notes: &mut Vec<Planned>)` — the workflows of continuous integration: a note for each file and a guide from push to release. They come after the notes above, so that a repository without workflow files keeps every note it had.
- `pub(super) fn index_notes(notes: &mut Vec<Planned>)` — map notes: one per folder that holds notes, plus every ancestor folder.
- `pub(super) fn home_note(notes: &mut Vec<Planned>)` — the home note.

## Depends on

- [[Plan Module]] — uses `MAX_FLOWS_PER_UNIT`, `MAX_INTEGRATIONS`, `MAX_MODULE_NOTES`, `MAX_PATTERNS`
- [[Zones Module]] — uses `ZONE_ARCHITECTURE`, `ZONE_CORE`, `ZONE_INTEGRATIONS`, `ZONE_OPERATIONS`
- [[Repo]] — uses `Repo`, `children_of`, `descendants`, `subtree_rank`
- [[Suites Module]] — uses `Suite`, `runner_configs`, `scripted_tests`, `suites`
- [[Language]] — uses `from_path`, `has_symbol_support`, `is_c_family`
- [[Filemap Module]] — uses `FileMap`, `build`
- [[Words Module]] — uses `title_case`, `title_safe`
- [[Unit]] — uses `Unit`, `is_rust`

## Used by

- [[Plan Module]] — from `plan`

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

The pipeline tests run full plans over fixture repositories in many languages and read the notes that come out. An explained note keeps its place when ranking would drop it (the pinned ids), also a type that gets a new id because its file became the library's root. Workspaces give one unit for each package, and a Python project without `__init__.py` files is one unit. A test file is no module of its package. A package with a `tests/` folder has one suite note, and Go tests beside the code get one of their own. A repository without tests has no testing note. A large test file split into module files keeps its suite note, and an explained suite note the plan drops waits to be retired.

The move tests plan a type or module in a new crate or under a renamed package. They show the plan's output only through where notes end up.

The health test plans a small two-crate fixture and reads the unit note, so it shows that a unit note exists and carries its crate comment. It checks nothing about ranking.

The ranking cut-offs and caps are not pinned by name, so a changed threshold is noticed only when a fixture happens to cross it.

## Gotchas

- Stage order protects names. Inserting a new kind of note before an existing stage can rename notes in existing vaults. That is why file notes, suites, the testing guide and workflows come last among the content notes.
- A pinned note is exempt from the caps, so explained notes can push a list past its cap.
- Files covered by adopted notes get no module or type note, and their symbols belong to the adopted note.
- A startup flow is drawn only when the entry reaches at least two messages. The unit's one declared entry carries the unit's name; past the per-unit limit only a pinned flow is still drawn.
- The testing note exists only when the test map counts tests or scripted tests exist.

## See also

- [[_index]]
- [[cl-wiki]]
