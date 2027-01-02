---
tags: [core, cl-wiki, module]
---

# Backstage Module

> Behind the scenes: the folders of the wiki about code that is no part of the product.

## What it does

Tests, benchmarks, examples and the tools of the maintainers are code like any other to the scan, and stood between the features.

The rule reads the paths of the files a note describes, in every language the same way (`is_backstage_path`). A folder of `01-Core` is behind the scenes when each note in it that describes code describes only such files; a folder in which one note does not stays with the code, as a whole. A note about tests of a unit says nothing either way and goes where its folder goes, and so does the flow of a program.

A tool of the maintainers often lies among the packages of the product. Of the programs, and of them alone, the name is read too (`is_tool`).

No rule gets every folder right: `eval_cli` looks like a product. A person moves a folder in the app, and the choice is a line of `.codelore/backstage.txt`, which is committed with the wiki, so that it holds for everybody who reads it. No note moves: this says only where a list shows it.

## Source

- `crates/cl-wiki/src/backstage.rs` — module `cl_wiki::backstage`

## How it works

1. `main_program` in [[Units Module]] calls `is_backstage_path`. `is_backstage_path` calls `is_test_file` in [[Detect Module]], then `without_package`.
2. `list_notes` in [[Query Module]] calls `Backstage::of`. `Backstage::of` calls `leading_flow` in [[Query Module]], then `Backstage::seen`.
3. `behind` in [[Sync Module]] calls `Backstage::seen`. `Backstage::seen` calls `folder_of`, then `within`, then `is_backstage_path`, then `is_tool`, then `chosen`. `chosen` calls `file`.
4. `place_folder` in [[Notes Module (api)]] calls `place`. `place` calls `VaultMeta::load` in [[VaultMeta]], then `within`, then `folder_of`, then `Error::not_found` in [[Error]], then `Backstage::of`, then `file`, and 1 more. `file` calls `VaultMeta::dir` in [[VaultMeta]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `const SAVED: &str` — the file of a person's choices, beside the vault's manifest.
- `const BEHIND: &str` — how a line of it starts: what the folder after it is.
- `const ANYWHERE: [&str; 16]` — folders, by name in lower case, whose files are never the product, wherever they are. Test folders are `units::is_test_file`'s.
- `const AT_THE_TOP: [&str; 12]` — folders that hold tools of the maintainers at the top of a repository. Deeper down the same name is a part of the product: an agent's `tools`.
- `const ENDINGS: [&str; 13]` — how the name of a package ends, after `_`, `-` or `.`, when all of it is such code: `editor_benchmarks`, `Core.Tests`, `grid-example`.
- `const TOOLS: [&str; 14]` — what the name of a program ends with, before a `cli`, when the people who build the product run it and not those who use it: `theme_importer`, `eval_cli`.
- `fn is_tool(name: &str, app: &str, units: &[&str], programs: &[&str]) -> bool` — whether the program `name` is a tool of the maintainers: by the end of its name, or as the command line of one other package that is no program, as `extension_cli` beside `extension`. `app` is the program a newcomer means; what begins as it does (`shop-cli` beside `shop-app`) is the product's.
- `pub fn is_backstage_path(path: &str) -> bool` — whether the file at the repository path `path` is a test, a benchmark, an example, a fixture or a tool of the maintainers, by its path.
- `fn without_package<'a, 'f>(folders: &'f [&'a str]) -> &'f [&'a str]` — `folders` up to the package that Java and Kotlin spell out in folders: a project starts as `com.example`, and its code is no example.
- `fn folder_of(path: &str) -> &str` — the folder a vault path is in.
- `fn within(folder: &str, outer: &str) -> bool` — whether `folder` is `outer` or lies in it.
- `pub struct Backstage` — which notes of a vault are behind the scenes.
- `pub(crate) struct Seen<'a>` — what the rule reads of a note: of one in a vault, or of one a sync plans.
- `const FLOW: &str` — how the id of the flow of a program starts; the unit's name follows.
- `fn file(vault: &Path) -> PathBuf` — private function, returns `PathBuf`; called by `Backstage::seen`, `chosen`, `place`.
- `fn chosen(vault: &Path) -> BTreeMap<String, bool>` — the choices on file. A line that is none is left out.
- `pub fn place(vault: &Path, folder: &str, behind: bool) -> Result<()>` — put the folder `folder` of the vault, with all in it, behind the scenes or back with the code. A choice the rule makes anyway leaves no line, so that the rule goes on deciding when the code changes.

And 1 more private item with no comment.

## Depends on

- [[VaultMeta]] — uses `VaultMeta`, `dir`, `load`
- [[Zones Module]] — uses `ZONE_ARCHITECTURE`, `ZONE_CORE`
- [[Error]] — uses `io`, `not_found`
- [[Error Module]] — uses `Result`
- [[Query Module]] — uses `leading_flow`
- [[Detect Module]] — uses `is_test_file`
- [[NoteEntry]] — uses `NoteEntry`
- [[NoteKind]] — uses `NoteKind`

## Used by

- [[Notes Module (api)]] — from `place_folder`
- [[Sync Module]] — from `behind`
- [[Query Module]] — from `list_notes`
- [[Units Module]] — from `main_program`

## Tested by

5 tests inline in `crates/cl-wiki/src/backstage.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/submit.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/links.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`

```sh
cargo test -p cl-wiki --lib backstage::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## See also

- [[_index]]
- [[cl-wiki]]
