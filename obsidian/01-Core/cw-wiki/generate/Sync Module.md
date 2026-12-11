---
tags: [core, cw-wiki, module]
---

# Sync Module

> The stages of a run around the write step: names, notes by hand, drafts, removals and the closing records.

## Source

- `crates/cw-wiki/src/generate/sync.rs` — module `cw_wiki::generate::sync`

## How it works

1. `generate_with` in [[Generate Module]] calls `covered_files`.
2. `generate_with` in [[Generate Module]] calls `pinned_ids`.
3. `generate_with` in [[Generate Module]] calls `freeze_names`. `freeze_names` calls `planned_path` in [[Adopt Module]], then `sanitize_name` in [[Registry Module]].
4. `generate_with` in [[Generate Module]] calls `hand_zones`.
5. `generate_with` in [[Generate Module]] calls `reserve_paths`. `reserve_paths` calls `Registry::new` in [[Registry]], then `planned_path` in [[Adopt Module]].

2 more entry points: `planned_ids`, `drop_unexplained_pictures`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) struct Run<'a>` — what a run of `super::generate_with` carries from stage to stage, apart from the vault's manifest, which each stage is given.
- `pub(super) fn covered_files(meta: &VaultMeta) -> HashMap<String, String>` — files documented by adopted notes get no new module or type notes: each maps to the id of the note that documents it.
- `pub(super) fn pinned_ids(meta: &VaultMeta) -> HashSet<String>` — A note an agent explained keeps its place while its subject exists.
- `pub(super) fn freeze_names(meta: &mut VaultMeta, notes: &[Planned])` — freeze names. Existing notes keep their paths; a planned note that collides with an adopted note by path or name takes over its entry.
- `pub(super) fn hand_zones(meta: &VaultMeta, notes: &[Planned]) -> BTreeMap<String, HandZone>` — the folders of the notes written by hand, for the home note. A note that waits to be retired is on its way out and is not counted.
- `reserve_paths` — the registry of every note of the vault with the names the planned notes reserve, and the vault path of each planned note by id. The titles follow the reserved file names so `# Title` matches the link.
- `pub(super) fn planned_ids(plan: &Plan) -> HashSet<&str>` — the ids of the planned notes.
- `pub(super) fn drop_unexplained_pictures(vault: &Path, meta: &mut VaultMeta) -> Result<()>` — A picture explains what a note says, and rules cannot tell what a thing is for: they draw none. Only an agent that explained a note gives it pictures, in `<Note>.openui` beside it. A picture file of a note no agent explained is one that rules drew before; it goes.

## Depends on

- [[Gone Module]] — uses `Left`, `after_removal`, `cited`, `dangling`
- [[Generate Module]] — uses `KeptGone`, `TEMPLATE_VERSION`, `lint_breakdown`, `write_note`
- [[Proposal Module]] — uses `Retired`, `create_retire`, `list`, `supersede`
- [[VaultMeta]] — uses `VaultMeta`, `live_notes`, `registry`, `save`
- [[Registry]] — uses `Registry`, `new`, `reserve`
- [[Lint Module]] — uses `link_resolution_rate`, `lint`
- [[Registry Module]] — uses `RegistryEntry`, `sanitize_name`
- [[Adopt Module]] — uses `planned_path`, `read_optional`

## Used by

- [[Generate Module]] — from `generate_with`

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
