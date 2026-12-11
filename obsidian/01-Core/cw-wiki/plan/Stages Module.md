---
tags: [core, cw-wiki, module]
---

# Stages Module

> The stages of `super::plan`: each decides one kind of note and adds it to the list, in the order the notes were first made, so that no name a note reserved earlier can change.

## Source

- `crates/cw-wiki/src/plan/stages.rs` — module `cw_wiki::plan::stages`

## How it works

1. `plan` in [[Plan Module]] calls `Pins::of`.
2. `plan` in [[Plan Module]] calls `unit_notes`. `unit_notes` calls `title_safe` in [[Words Module]].
3. `plan` in [[Plan Module]] calls `module_notes`. `module_notes` calls `cut` in [[Zones Module]], then `module_dir`, then `module_title`, then `files_of` (all in [[Plan Module]]).
4. `plan` in [[Plan Module]] calls `type_notes`. `type_notes` calls `cut` in [[Zones Module]], then `enclosing_module`, then `module_dir`, then `files_of` (all in [[Plan Module]]).
5. `plan` in [[Plan Module]] calls `owners`.

11 more entry points: `crate_flow_note`, `startup_flow_notes`, `integration_notes`, `pattern_notes`, `build_note`, `file_notes`, and 5 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[cw-wiki]]
