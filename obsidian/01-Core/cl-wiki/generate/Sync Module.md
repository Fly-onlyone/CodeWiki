---
tags: [core, cl-wiki, module]
---

# Sync Module

> The stages of a run around the write step: names, notes by hand, drafts, removals and the closing records.

## What it does

A sync run has many steps around the actual writing of notes. This module holds most of them: freezing names so old notes keep their paths, judging notes written by hand, rendering and linting drafts, removing notes whose subject is gone, and writing the closing records. `generate_with` calls them in order. The `Run` struct carries what the stages share: the repository root, the vault path, the report, the git view, the commit and the list of notes waiting to be retired.

## Source

- `crates/cl-wiki/src/generate/sync.rs` — module `cl_wiki::generate::sync`

## How it works

Before planning, small helpers read the manifest. `covered_files` maps files that adopted notes (notes written by hand) already document, so no new module or type note is made for them. `pinned_ids` lists explained notes, which keep their place while their subject exists. It uses `TypesIn`, the types each file declares: a type or pattern still declared in its file under another qualified name is pinned under the new id too. `freeze_names` lets a planned note take over an adopted note's entry when the path collides, or the name collides and the adopted note's folder has a map. Otherwise both stay and the planned note gets a free name. `reserve_paths` builds the registry and gives each planned note a path; titles follow the file names.

Then the `Run` methods: `carry` calls the three move steps of [[Moves Module]] and returns the renames. `describe_packages` asks the manifests what each outside package is. `judge_hand_notes` reads each adopted note, follows moved files when git holds the note, and decides whether it is alive, partly gone or gone. A gone note is only proposed for retirement, never deleted. `render_drafts` renders every note and lints it strictly; errors fail the run (first 20 shown), warnings are counted by rule.

`apply_renames` moves files only after the drafts are sound. `choose_leaving` and `remove_leaving` delete notes of vanished subjects, but a note with written work stays until git can restore it and the deletion is committed. An explained note then waits in the retire proposal. `drop_unexplained_pictures` removes picture files of notes no agent explained. `supersede_proposals` retires proposals that can no longer apply. `finish` repairs links, removes empty folders, writes the README, saves the manifest, computes the link rate and builds the report's summary.

## Items

- `pub(super) struct Run<'a>` — what a run of `super::generate_with` carries from stage to stage, apart from the vault's manifest, which each stage is given.
- `pub(super) fn covered_files(meta: &VaultMeta) -> HashMap<String, String>` — files documented by adopted notes get no new module or type notes: each maps to the id of the note that documents it.
- `pub(super) struct TypesIn<'a>` — the types each file declares: their qualified names, by the file and the plain name.
- `pub(super) fn pinned_ids(meta: &VaultMeta, types: &TypesIn) -> HashSet<String>` — A note an agent explained keeps its place while its subject exists. A type that is in its file under another qualified name (its library's root file is another one now) still exists: its new id is pinned as well.
- `pub(super) fn freeze_names(meta: &mut VaultMeta, notes: &[Planned])` — freeze names. Existing notes keep their paths; a planned note that collides with an adopted note by path or name takes over its entry. By name it does so only where the adopted note's folder has a map: what a planned note says links the map of its folder, and a link that leads nowhere fails the whole run. Elsewhere both stay, and the registry gives the planned note a name that is free.
- `pub(super) fn hand_zones(meta: &VaultMeta, notes: &[Planned]) -> BTreeMap<String, HandZone>` — the folders of the notes written by hand, for the home note. A note that waits to be retired is on its way out and is not counted.
- `behind` — the ids of the planned flows that are behind the scenes, by the rule and by what a person chose.
- `reserve_paths` — the registry of every note of the vault with the names the planned notes reserve, and the vault path of each planned note by id. The titles follow the reserved file names so `# Title` matches the link.
- `pub(super) fn planned_ids(plan: &Plan) -> HashSet<&str>` — the ids of the planned notes.
- `pub(super) fn drop_unexplained_pictures(vault: &Path, meta: &mut VaultMeta) -> Result<()>` — A picture explains what a note says, and rules cannot tell what a thing is for: they draw none. Only an agent that explained a note gives it pictures, in `<Note>.openui` beside it. A picture file of a note no agent explained is one that rules drew before; it goes.

## Depends on

- [[Gone Module]] — uses `Left`, `after_removal`, `cited`, `dangling`
- [[Generate Module]] — uses `KeptGone`, `TEMPLATE_VERSION`, `lint_breakdown`, `write_note`
- [[Proposal Module]] — uses `Retired`, `create_retire`, `list`, `supersede`
- [[Moves Module]] — uses `carry_moves`, `follow_units`, `movable`, `requalify_names`
- [[VaultMeta]] — uses `VaultMeta`, `live_notes`, `registry`, `save`
- [[Backstage Module]] — uses `Seen`, `hides`, `seen`
- [[Registry]] — uses `Registry`, `new`, `reserve`
- [[Lint Module]] — uses `link_resolution_rate`, `lint`

## Used by

- [[Moves Module]] — from `carry_moves`, `end_of`
- [[Generate Module]] — from `generate_with`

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

The pipeline tests run whole syncs and so reach every stage. A note nobody wrote in goes with its subject at once. Written work outlives its subject without git, waits until the deletion is committed, comes back to life if the file returns, and goes once committed. A note git cannot bring back stays. An explained note waits in one retire proposal that cites its file, and approving it deletes the note and its picture. An explained note the plan drops for another reason waits there too.

Notes that follow a moved subject or a renamed package keep what was written, and the next run writes nothing. A hand-written note with the new name of a renamed package, in a folder without a map, is left alone, and the generated note gets another name. A type whose file becomes the library's root keeps its explanation under its new id. An agent's link to a removed note becomes plain words, and the link rate stays 1.0. Rules draw no pictures and remove earlier ones. An existing hand-written vault is adopted without changes.

`crates/cl-wiki/tests/pipeline/retire.rs` holds the judging of hand-written notes: which wait for retirement, which follow a moved file, which stay unjudged, how folders and links are cleaned up, and that a waiting proposal is superseded when its note's subject goes.

The health test runs a second sync over a vault with a hand-written note. The decisions and agent-docs tests only sync as setup.

Not protected one by one: the 20-error cut in `render_drafts`, and the take-over of an adopted note by name in a folder that has a map.

## Gotchas

- A sync never deletes an explanation. An explained note whose subject is gone waits in the retire proposal.
- A planned note takes over an adopted note by name only where that note's folder has a map. A link to a missing map would fail the whole run.
- `apply_renames` runs only after drafts pass the linter, so a lint error leaves the vault untouched.
- A missing picture file during a rename is ignored.
- A hand-written note that names no path is judged by where its links lead. It stays unjudged when the links give no clear answer.
- Notes kept after their subject went are left out of the link-rate count.

## See also

- [[_index]]
- [[cl-wiki]]
