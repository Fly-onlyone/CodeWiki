---
tags: [core, cw-wiki]
---

# Tally

> Files, lines, folders and languages of a set of source files.

## What it does

A running total for a set of source files: how many files, how many lines, which folders hold a file, and how many files of each language. [[Filemap Module]] keeps one for the whole repository, one for each unit and one for each folder note, and builds its summary sentences from them.

## Source

- `crates/cw-wiki/src/filemap.rs` — definition of `Tally`

## How it works

`add` is private and counts one file: it adds one to the files, adds its lines, records the file's own folder (the path up to its last slash, empty for the root) in a set, and adds one to its language. `place_files` calls it for the whole repository, for the file's unit, and for the folder note that holds the file and every folder note above it, so a folder's total covers everything below, notes included.

`folders` returns the size of the set. `languages` sorts the counts largest first, ties by name. `language_names` writes the readable list through `names_up_to` with a limit of three: at most three names, then "and N other languages", for example `Lua, Ruby, SQL, and 2 other languages`. The home note's parser sentence calls `names_up_to` with a limit of six, and the `Holds ...` line of unit and folder notes lists the first five languages with their counts. The pluralising (`count`) and the list joining (`join_and`) come from [[Words Module]].

## Items

Declared as `pub struct Tally`.

Members:

- `pub fn folders(&self) -> usize` — folders that hold a file.
- `pub fn languages(&self) -> Vec<(&'static str, usize)>` — languages with their file counts, the largest first.
- `pub fn language_names(&self) -> String` — `C#`, `C# and AXAML`, `Lua, Ruby, SQL, and 2 other languages`.
- `fn names_up_to(&self, limit: usize) -> String` — the names of up to `limit` languages, the rest counted.

And 1 more private item with no comment.

## Depends on

- [[Filemap Module]] — uses `MAX_LANGUAGES_NAMED`, `SourceFile`, `parent_dir`
- [[Words Module]] — uses `count`, `join_and`

## Used by

- [[Filemap Module]] — from `FileMap`, `FileUnit`, `Folder`, `folder_summary`

## Tested by

7 tests inline in `crates/cw-wiki/src/filemap.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --lib filemap::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline tests of the file map reach `Tally` directly. `language_sentences` checks `language_names` (`Swift and AXAML`, and `Lua, Ruby, SQL, and 2 other languages`, where a tie in file count is broken by name) and `folders` (two folders for four files), and the home sentence built from them, including the six-name list. Other inline tests check totals through the map: a folder's total covers the folders with notes below it (six files in a folder that holds three itself), and a unit's total counts every file folded into it.

The pipeline tests generate whole wikis for repositories that a parser maps. The suites for explanations, health, decisions, agent docs, test suites, JavaScript and Python units, and moves (a type or package moving between crates, a note being kept or retired after its code is gone) reach `Tally` only if a fixture has files of an unmapped language. None of them asserts a total, so the moves tests say nothing about it.

Left unprotected: no test counts lines for a tally alone, and no test shows the five-language cut of the `Holds` line.

## Gotchas

- Only the file map can add files, because `add` is private.
- The folder set is keyed by each file's own folder, not its parents. A folder counts once however many files it holds, and a folder that holds only subfolders does not count.
- A file at the repository root counts as the folder with an empty name.
- The cut differs by place: three names in a note's summary, six in the home note, five counted one by one in the `Holds` line. Change the limit in one place and the others do not follow.
- A folder's total includes the folders with notes below it, but its file list does not.

## See also

- [[_index]]
- [[Filemap Module]]
