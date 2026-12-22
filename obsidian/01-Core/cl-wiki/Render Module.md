---
tags: [core, cl-wiki, module]
---

# Render Module

> Rendering of planned notes into Markdown in the vault's house style.

## What it does

Turns each planned note into Markdown, with no model involved. Every sentence comes from structural facts (symbols, edges, manifests) and from doc comments in the code. The result is the factual skeleton of a note: source, items, dependencies. Agents later add the explanation sections on top. The note layout produced here is the contract the vault linter enforces. The module holds the small text helpers and the `Doc` builder; the main work is in [[RenderCtx]].

## Source

- `crates/cl-wiki/src/render.rs` — module `cl_wiki::render`

## How it works

`RenderCtx::render` makes a `Doc` from the note's front matter, title and one-line summary. It then picks a renderer by the note's subject: crate, module, type, crate flow, startup flow, integration, pattern, operations, a file unit or folder, a test suite, the Testing guide, a CI workflow, or the push-to-release guide. Each renderer adds named sections to the `Doc`. A section with an empty body is dropped. `Doc::finish` joins them through the vault's own note layout. Map notes (`_index`) and the home note return early: they are built by hand and skip `Doc`.

The larger parts live in child modules. `crate_note` renders crates, modules and types. `flows` renders the architecture flows. `index` renders the operations note, each folder's map and the home note, with links to hand-written folders (`HandZone`). Its `Dirs` type groups the planned notes by folder once, with the map notes of the folders below each folder and a count of the notes below it, so the map of each folder is not a scan of every note. `summary` writes the one-sentence summary each note opens with, and reads the same `Dirs` for the count of a folder's notes. `explain` writes the walk-through of calls and the item lists (see [[Explain Module]]). `test_notes` works out which tests reach each note (see [[Test Notes Module]]). `ci` writes the workflow notes (see [[Ci Module (render)]]). `integration` writes integration notes.

`RenderCtx::new` builds the note-level dependency maps from the index's edges. It skips edges inside one note and edges from a Go test file.

Folder names come from the `ZONE_*` constants of [[Zones Module]]. `join_and` and `count` come from [[Words Module]].

The helpers that stay in `crates/cl-wiki/src/render.rs` are small: `zone_label`, `language_name`, `unit_noun`, `external_noun`, `build_role`, `lower_first`, and `cpp_override`, `csharp_override` and `kotlin_override`, which write the stub a type needs to take on an interface member.

## Items

- `const MAX_HAND_NOTES: usize` — notes the home note names of a folder of hand-written notes that has no map note of its own.
- `type NoteDeps = HashMap<String, BTreeMap<String, BTreeSet<String>>>` — Note-level dependency edges: note id -> other note id -> symbol names.
- `pub struct HandZone` — A top folder of the vault that holds notes their owner wrote by hand.
- [[RenderCtx]] — struct
- `struct Doc` — accumulates a note's sections; empty ones are dropped.
- `fn front(tags: &[String]) -> String` — private function, returns `String`; called by `Doc::new`, `RenderCtx::render_home`, `RenderCtx::render_index`.
- `fn zone_label(segment: &str) -> &str` — `01-Core` -> `Core`; other folder names are kept.
- `fn top_children<'a>(repo: &Repo<'a>, parent: &str, limit: usize) -> Vec<&'a Symbol>` — private function, returns `Vec<&'a Symbol>`; called by `RenderCtx::summary_symbol`.
- `fn language_name(language: Language) -> &'static str` — private function, returns `&'static str`; called by `RenderCtx::composition`, `RenderCtx::unit_language`.
- `fn unit_noun(language: Language) -> &'static str` — what one unit of a language is called.
- `fn external_noun(files: &BTreeSet<&str>) -> &'static str` — `crate` when only Rust files import the dependency, else `package`.
- `fn implementation_files(symbol: &Symbol) -> Vec<&str>` — the files, besides the header a symbol stands in, that define what the header declares (C and C++).
- `fn cpp_override(signature: &str) -> String` — A member of a C++ interface as the override a class that takes it on writes: `virtual` goes, `override` comes, and a pure virtual's `= 0` goes.
- `fn csharp_override(signature: &str) -> String` — A C# member as a stub in a type that extends or implements it: an interface member has no modifier and becomes public, an abstract or virtual one is overridden.
- `fn kotlin_type_parameters(signature: &str, name: &str) -> Vec<String>` — the names of the type parameters a Kotlin declaration lists after its name: `T` and `R` for `interface Mapper<in T, out R : Any> : Base<T>`.
- `fn kotlin_override(signature: &str) -> String` — A Kotlin member as a stub in a type that extends or implements it: what let it be overridden is replaced by `override`.
- `fn build_role(path: &str) -> &'static str` — what a build file outside Cargo is for.
- `pub(crate) fn lower_first(text: &str) -> String` — lowercase the first letter unless the text starts with code or an acronym.
- `fn starts_with_language_unit(text: &str) -> bool` — true for the sentence of a unit that starts with the name of its language and that name is an ordinary word: `Go module `app` with 3 packages.` keeps its capital, a sentence that starts with "Go to" does not. (`C`, `C++` and `C#` are never lowered, whatever follows.).
- `const PROPER_NOUNS: [&str; 18]` — product and technology names that keep their capital at the start of a list item.

And 3 more items.

Submodules: [[Ci Module (render)]], [[Explain Module]], [[Render Module (render)]], [[Integration Module]], [[Test Notes Module]].

## Depends on

- [[Repo]] — uses `Repo`, `at`, `children_of`, `subtree_rank`
- [[RenderCtx]] — uses `entry_points`, `functions_of`, `new`
- [[Plan Module]] — uses `Planned`, `plan`
- [[Language]] — uses `Language`, `from_path`
- [[C Module]] — uses `IMPL_ATTR`
- [[Scan Module]] — uses `scan_repo`
- [[Note Module]] — uses `join`
- [[Words Module]] — uses `join_and`

## Used by

- [[cl-wiki]] — from `hand_zone_section`, `render_crate`, `render_crate_flow`, `render_home`
- [[RenderCtx]] — from `RenderCtx`, `composition`, `dep_bullets`, `link`
- [[Integration Module]] — from `cpp_skeleton`, `csharp_skeleton`, `kotlin_skeleton`
- [[Sync Module]] — from `hand_zones`
- [[Explain Module]] — from `items`

## Tested by

6 tests inline in `crates/cl-wiki/src/render.rs`.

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

The inline tests pin the small text helpers on hand-made strings: the lowercasing of a summary's first letter (code, acronyms and product names keep their capital) and the override stubs for C++, C# and Kotlin members. A test beside `Dirs` checks that its folder tables agree with a pass over all notes.

The larger suites reach this module through a full generation of fixture repositories, and hold the notes it produces:

- a module note opens with the first sentence as its summary, then the rest of the comment under `What it does`;
- `How it works` lists calls in source order, and `Items` lists every item with signature and comment, counts private items with no comment, and stops at twenty;
- an integration note says what is imported and at which version each build file asks for it;
- the `Build and Test` note keeps its whole text, for a repository with every kind of build file and for a plain Cargo workspace;
- a suite note, a `Tested by` section and the `Testing` note carry the facts about tests, and the map of a folder lists the suite;
- rules draw no pictures, and every note splits into its sections and joins back to itself;
- a note that moved to a new place is rendered under a name no other note has, and the text an agent wrote in it is kept.

The health, decisions and agent-docs suites use the generated vault as a fixture and say little about wording.

Left unprotected: the exact sentences of summaries and bullets are checked only where a fixture quotes them. The cap of eight hand-written names per folder in the home note, the reading path and the language-specific wording have no test of their own.

## Gotchas

- `lower_first` keeps the capital for code, acronyms, CamelCase words, one-letter words, the names in `PROPER_NOUNS`, and a sentence that starts with the name of a language unit (`Go module ...`). A new product name must be added to that list, or it will be lowered mid-list.
- `zone_label` only strips a two-digit prefix. `cl-core` stays as it is.
- `Doc::section` keeps empty sections until `finish`, which drops them. Do not rely on a heading being there.
- Hand-written notes listed in the home note are capped at 8 names per folder (`MAX_HAND_NOTES`), and the rest are counted. A hand-written folder that a section of the home note already links is not listed again.
- The operations note prints the commands of every build file in a fixed order and wording that other tools read: a pipeline test pins its whole text for a repository with every build file kind and for a plain Cargo workspace. Change the wording and that test fails by design.
- The home note links a folder only when its map note exists in the registry. A folder with no map is silently left out.

## See also

- [[_index]]
- [[cl-wiki]]
