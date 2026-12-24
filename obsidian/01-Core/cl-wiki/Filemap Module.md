---
tags: [core, cl-wiki, module]
---

# Filemap Module

> The file-level map: units and folders for source files of a language CodeLore has no parser for.

## What it does

Gives a repository a wiki even where CodeLore has no parser for its language. For each source file whose language `Language::file_level_name` names, it knows only the folder, the language and the number of lines. So the notes say only what is always true: what a folder holds and how big it is. When a language later gets a parser, it leaves this map by itself, because `file_level_name` stops naming it. No list of languages lives here.

The map has two kinds of note. A unit is the counterpart of a crate or a package. A folder note covers a large enough folder. Ids are `unit:<name>` and `dir:<repo-relative folder>`. Notes an agent explained are pinned: their unit or folder is not dropped or cut while it still holds a file.

## Source

- `crates/cl-wiki/src/filemap.rs` — module `cl_wiki::filemap`

## How it works

`build` filters the repository's files to the file-level languages and groups them by `unit_dir`. A file at `<container>/<project>/...`, with a container such as `src`, `apps` or `tests`, belongs to the unit `<container>/<project>`. Every other file belongs to the root unit. A unit with fewer than `MIN_UNIT_FILES` files folds into the root unit. Next to parsed code, the root unit must also reach that size, so a few scripts beside a Rust workspace get no notes.

`candidates` judges the folders of a unit from the deepest up. A folder gets a note when its own files, plus those rolled up from folders below that got none, number at least `MIN_FOLDER_FILES`. A smaller folder passes its files to its parent. `build` keeps at most `MAX_FOLDER_NOTES` folders, largest in lines first, using `cut` from [[Zones Module]]. Notes an agent explained (the `pinned` ids) are never cut while they still hold a file. `holder` finds the nearest folder with a note for a file.

`unit_sections` and `folder_sections` write the note text, and `unit_summary` and `folder_summary` write the one-line summaries. `FileMap::home_summary` writes the sentence on the home note. Every path in them goes through `path_span`, so a folder or file name with a backtick or another odd character cannot break the note or the lint.

The wording helpers `count`, `join_and`, `path_span`, `title_case` and `title_safe` come from [[Words Module]]; the `01-Core` folder name is `ZONE_CORE` from [[Zones Module]].

## Items

- `pub const MIN_UNIT_FILES: usize` — fewer files than this and a unit folds into the repository's own.
- `pub const MIN_FOLDER_FILES: usize` — fewer files than this and a folder rolls up into the one above it.
- `pub const MAX_FOLDER_NOTES: usize` — the most folders that get a note, as many as a module ranking allows.
- `pub(crate) const MAX_FILES_LISTED: usize` — files named in a note's list; the rest are counted.
- `pub struct SourceFile` — A source file of a language without a parser.
- [[Tally]] — files, lines, folders and languages of a set of source files.
- `pub struct FileUnit` — the unit of a repository that is not mapped by a parser.
- `pub struct Folder` — A folder with a note.
- `pub struct FileMap` — every unit and folder with a note, and the totals of the repository.
- `fn parent_dir(path: &str) -> &str` — private function, returns `&str`; called by `Tally::add`, `candidates`, `place_files`.
- `fn unit_dir(path: &str) -> String` — the unit folder of a file: `src/App` for `src/App/Views/Main.axaml`.
- `fn key_of(dir: &str) -> String` — the key of the unit made of the files in `dir`.
- `build` — build the file-level map of a repository. `taken_slugs` are the lowercase folders under `01-Core` that parsed units already use; `has_mapped` says whether the repository has such units; `pinned` holds the ids of the notes an agent explained.
- `fn holds(total: &Tally) -> String` — what a set of files holds: `Holds 3 source files with 60 lines in 1 folder: 2 in AXAML, 1 in C#.`.
- `pub type Link<'a> = &'a dyn Fn(&str) -> Option<String>` — links by note id; `None` when the note is not in the vault.
- `pub fn unit_summary(unit: &FileUnit) -> String` — One-sentence summary of a unit's note.
- `pub fn folder_summary(map: &FileMap, folder: &Folder) -> String` — One-sentence summary of a folder's note.
- `fn folder_bullet(folder: &Folder, link: Link) -> Option<String>` — private function, returns `Option<String>`; called by `folder_sections`, `unit_sections`.
- `pub fn unit_sections(map: &FileMap, unit: &FileUnit, link: Link) -> Vec<(&'static str, String)>` — the sections rules write for a unit's note, in order.
- `pub fn folder_sections(map: &FileMap, folder: &Folder, link: Link) -> Vec<(&'static str, String)>` — the sections rules write for a folder's note, in order.

And 23 more items.

## Depends on

- [[Tally]] — uses `Tally`, `add`, `folders`, `language_names`
- [[Words Module]] — uses `count`, `join_and`, `path_span`, `title_case`
- [[Zones Module]] — uses `ZONE_CORE`, `cut`
- [[Units Module]] — uses `slug`
- [[Language]] — uses `file_level_name`
- [[RepoFacts]] — uses `RepoFacts`

## Used by

- [[cl-wiki]] — from `render_suite`, `summary`, `summary_home`
- [[Tally]] — from `add`, `language_names`
- [[Plan Module]] — from `Plan`
- [[Stages Module]] — from `file_notes`
- [[Suites Module]] — from `OWN_NOTE_TESTS`
- [[RenderCtx]] — from `render`

## Tested by

7 tests inline in `crates/cl-wiki/src/filemap.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib filemap::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline unit tests hold how the map is cut: projects under a container folder become units, a small unit folds into the root unit (and a repository that also has parsed code needs a root of three files), folders roll their files up until they hold enough for a note, a folder with a note below another is its child, folders with the same name are told apart by their place, and the folder limit cuts the smallest folder but never a pinned one. They also hold the wording of the language sentences and the home note's sentence about parsers.

The pipeline tests in `crates/cl-wiki/tests/pipeline/unmapped.rs` build Swift, AXAML, Ruby and SQL fixtures and check the map end to end. A repository without a parser gets unit and folder notes that list files with language and line count, and no links between code. The notes of a folder cite that folder's files. A mixed repository keeps its parsed notes unchanged and gains file-level ones, and a few stray files beside parsed code get none. Small folders list their files in the note above. An explained folder note survives when the limit would drop it. A repository with no code in any mapped language keeps its own home sentence, and a second sync writes nothing.

The other suites that list this module use languages with parsers, so they only show that such repositories get no file-level notes.

Left unprotected: the wording of the one-line summaries of units and folders, the file lists cut at the listing limit with their closing line, the pinned unit that survives with fewer files than the minimum, and what happens when a language gains a parser after notes exist for its files.

## Gotchas

- A folder note id names the place only, so a change in a neighbour never renames it.
- Unit slugs must not clash with folders parsed units already use; `unique` adds `-2`, `-3` and so on, ignoring case, and a clash with a parsed unit falls back to the unit's path, then to a name ending in `-files`.
- A note lists at most 40 files (`MAX_FILES_LISTED`), the largest by lines, and ends with a line that counts the smaller files left out. It cites at most 10 source files, or 5 for a unit that holds no file itself.
- A file with no lines read shows its size in bytes, or `empty`.
- At most 300 folders get a note (`MAX_FOLDER_NOTES`); the smallest in lines go first, except those an agent explained. Their files fall to the nearest note above.
- Folders of one name get a suffix from their place, so two `models` folders have distinct note names.

## See also

- [[_index]]
- [[cl-wiki]]
