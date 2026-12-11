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

`add` is private and counts one file: it adds one to the files, adds its lines, records the file's folder in a set, and adds one to its language. `folders` returns the size of that set. `languages` sorts the counts largest first, ties by name. `language_names` writes the readable list through `names_up_to`: at most three names, then "and N other languages", for example `Lua, Ruby, SQL, and 2 other languages`. The pluralising (`count`) and the list joining (`join_and`) come from [[Words Module]].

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

`Tally` has no test of its own. It is reached through the inline tests of the file map, which build units and folders from small lists of files and check the sentences made from the totals, and through the pipeline tests that generate whole notes for repositories of unparsed languages, such as a Swift and AXAML repository, a flat one with two unmapped languages, and small folders that roll up into their parent. There the totals show up as the file, line, folder and language counts in the notes' text, and the language list is checked in its cut form, such as two named languages or a named few and "other languages".

Through them the tests hold that a language list is ordered by file count and then by name, and that a folder counts once.

Left unprotected: no test counts lines or folders for a tally alone, and the exact cut at three names is checked only where a fixture reaches it. The other suites that list this note (explanations, health, decisions, agent docs) only run the whole generator, and would not tell a wrong total from a wrong sentence.

## Gotchas

- Only [[Filemap Module]] can add files, because `add` is private.
- A folder counts once however many files it holds.
- The folder set is keyed by each file's own folder, not its parents.

## See also

- [[_index]]
- [[Filemap Module]]
