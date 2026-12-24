---
tags: [core, cl-wiki]
---

# Planned

> `Planned` struct defined in `cl_wiki::plan`.

## Source

- `crates/cl-wiki/src/plan.rs` — definition of `Planned`

## Items

Declared as `pub struct Planned`.

## Depends on

- [[Plan Module]] — uses `Subject`
- [[NoteKind]] — uses `NoteKind`

## Used by

- [[cl-wiki]] — from `input_of`, `reading_path`, `render_crate`, `render_crate_flow`
- [[Stages Module]] — from `build_note`, `crate_flow_note`, `file_notes`, `home_note`
- [[Moves Module]] — from `End`, `Namesakes`, `carry_moves`, `end_of`
- [[Sync Module]] — from `carry`, `describe_packages`, `freeze_names`, `hand_zones`
- [[Plan Module]] — from `Plan`, `plan`
- [[Render Module (render)]] — from `Dirs`, `in_dir`
- [[Generate Module]] — from `NoteInput`
- [[Adopt Module]] — from `planned_path`

## Tested by

2 tests inline in `crates/cl-wiki/src/plan.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib plan::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## See also

- [[_index]]
- [[Plan Module]]
