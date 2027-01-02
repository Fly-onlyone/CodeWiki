---
tags: [core, cl-wiki]
---

# RenderCtx

> Holds everything needed to write the rule-made part of every planned note: the repository lookup tables (Repo), the Plan Module result, the note registry and the repository name.

## What it does

Holds everything needed to write the rule-made part of every planned note: the repository lookup tables ([[Repo]]), the [[Plan Module]] result, the note registry and the repository name. It also precomputes a one-line summary for every note, and which notes depend on which. The generator builds one `RenderCtx` per run and calls `render` for each planned note.

## Source

- `crates/cl-wiki/src/render.rs` — definition of `RenderCtx`

## How it works

`new` walks all dependency edges. When both ends have an owner note and the owners differ, it records the link in two maps: `depends_on` (with symbol names) and `used_by` (the reverse). It leaves out an edge that rests on an equal method name alone (`Joined` in [[Analyze Module]]) and an edge that starts in test code, since a test is no user of the code it tests. It also works out which tests reach each module, type and crate note, groups the planned notes by folder once (`Dirs`), and stores the `summary` of every planned note.

Some tables are built only when first asked and then reused, because a pass for each note would grow with notes times symbols. `functions_of` groups the functions and methods outside test code by the note that owns them. `entry_points` and the table of notes that cover each source file work the same way.

`link` turns a note id into a wikilink. It returns `None` unless the note is planned in this run (or adopted). The registry may still hold notes from older runs that are about to be deleted, and linking to those would leave dead links.

`render` builds a `Doc` and calls the renderer for the note's subject. Crate, module and type notes share one shape: What it does, Source, How it works from the explain walk (see [[Explain Module]]), Items, Depends on, Used by, Tested by, See also. Flow notes carry a Mermaid diagram. Integration notes list who imports the package. Pattern notes show a code skeleton. The operations note lists commands read from the build files. Suite notes and the Testing guide come from [[Test Notes Module]]. Workflow notes and the push-to-release guide come from the workflow view. `render_index` and `render_home` write the maps by hand.

## Items

Declared as `pub struct RenderCtx<'a>`.

Members:

- `new` — public method, returns `Self`; called by `generate_with`.
- `pub(crate) fn functions_of(&self, id: &str) -> &[&'a Symbol]` — the functions and methods outside test code that the note `id` documents, in the order of the facts.
- `pub(crate) fn entry_points(&self) -> &std::collections::HashSet<&'a str>` — the symbols programs start at, of every unit.
- `pub fn link(&self, id: &str) -> Option<String>` — wikilink to the note with `id`, or `None` when it is not in the vault.
- `fn name(&self, id: &str) -> String` — private method, returns `String`; called by `RenderCtx::hand_zone_section`, `RenderCtx::job_lines`, `RenderCtx::listed_files`, `RenderCtx::new` and 9 more.
- `fn unit_language(&self, unit: &Unit) -> String` — the language a unit is called after: the one with more files. A Gradle or Maven module that holds both Java and Kotlin is named for both, the larger first (`Kotlin and Java`, and Kotlin on a tie).
- `fn composition(&self) -> (Vec<String>, Vec<String>)` — the languages of the repository and how many units each has, the language with the most source files first.
- `fn entry_label(&self, entry: &str) -> String` — how a reader names the entry point `entry`: `main` in Rust, the file for a script or for the top-level statements of a C# file, `Class.main` in Java.
- `fn dep_bullets(&self, map: &NoteDeps, id: &str, verb: &str) -> String` — bullets for a note-level dependency map.
- `pub fn render(&self, note: &Planned) -> String` — public method, returns `String`.

And 1 more private item with no comment.

## Depends on

- [[cl-wiki]] — uses `MAX_LISTED`, `render_crate`, `render_crate_flow`, `render_home`
- [[Render Module]] — uses `HandZone`, `MAX_NAMES`, `NoteDeps`, `finish`
- [[Filemap Module]] — uses `folder_sections`, `unit`, `unit_sections`
- [[Analyze Module]] — uses `DEPENDENCY_KINDS`, `of`
- [[Render Module (render)]] — uses `Dirs`, `new`
- [[Test Notes Module]] — uses `Tested`, `tested`
- [[Language]] — uses `Language`, `from_path`
- [[Registry]] — uses `Registry`, `by_id`

## Used by

- [[cl-wiki]] — from `file_link`, `hand_zone_section`, `job_lines`, `listed_files`
- [[Explain Module]] — from `callers_sentence`, `facts`, `items`, `text`
- [[Generate Module]] — from `Pass`, `generate_with`
- [[Sync Module]] — from `behind`, `render_drafts`

## Tested by

6 tests in `crates/cl-wiki/src/render/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib render::tests::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

An inline test of the render module builds a `RenderCtx` for a repository in several languages. It checks that the cached functions of each note, and the entry points, are the ones a pass over all symbols finds. The other inline tests pin text helpers.

The rest of `RenderCtx` is held by the suites that run the generator on fixture repositories:

- notes pass the vault linter, every link resolves, and a second run writes nothing, also when the line ends differ;
- a module note shows its calls in source order and its items with their comments;
- notes of tested code carry a `Tested by` section, and a crate with no tests of its own says whether tests of another crate lie within three steps;
- suite, Testing and workflow notes are rendered, and the file cap of a suite note holds;
- a package note leaves its test files out of its module count.

The pipeline suites also hold what happens when rules render a note an agent explained. The agent's sections and pictures stay to the letter while the facts follow the code, and the note is marked behind when its sources change. A dead link of an agent's is mended into plain words. A note that moves with its code, or with its renamed package, keeps its explanation and takes a name no other note has. A note of gone code is kept until git can bring it back. A note its owner edited gets a proposal, not an overwrite.

Left unprotected: summaries are checked only where a fixture quotes them. The cap on bullets and symbol names in dependency lists and the warning text of startup flows have no test I found.

## Gotchas

- Summaries are computed in `new`, before any note is rendered. A summary that needs a link would see only the plan, not rendered text.
- `dep_bullets` shows at most 8 notes and 4 symbol names each. Linked notes that are not planned are skipped without a trace.
- Startup flow notes warn that calls through trait objects, macros or untyped values may be missing. The diagram only follows resolved calls.
- The operations note gives standard Cargo commands for Rust. Other languages get commands only when a build file was read.
- `hand_zones` is set by the caller after `new`. Without it the home note lists no hand-written folders.
- The tests of each note are worked out once in `new`. A test file the scan did not see does not reach any note.
- The functions of a note, the entry points and the notes that cover each file are built on first use and then kept for the run. A `RenderCtx` is meant to live for one run; it does not follow later changes to the facts.

## See also

- [[_index]]
- [[Render Module]]
