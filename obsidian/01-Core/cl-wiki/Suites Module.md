---
tags: [core, cl-wiki, module]
---

# Suites Module

> Suites: the groups of test files that get a note of their own.

## What it does

A wiki that explains tests needs to decide which test files share a note. This module makes that decision. A test file kept apart from the code belongs to one unit and, inside it, to the outermost test folder it stands in (`tests`, `__tests__`, a C# `*.Tests` project), or to the tests beside the unit's code, such as Go's `_test.go` files. A test file with many tests in a folder of other test files gets a suite of its own. Source files that only hold inline tests belong to no suite.

Everything here is pure: the test map and the units go in, the suites come out. `suite_for` works from suite ids alone, so a caller with a manifest and no sync can name the suite of a test file.

## Source

- `crates/cl-wiki/src/suites.rs` — module `cl_wiki::suites`

## How it works

`suites` first works out which unit each test file reaches, with `direct_units`. Files of one Go package share one list of direct tests (`FileTests.direct` is a shared slice, told apart by its address), so the list is counted once for all of them. Those counts become `reaches`, from test file to unit.

`unit_of_test` picks the unit of each test file: the unit that holds the file, else the unit whose folder is the deepest one holding it, else the unit that holds most of the files the test depends on. `test_folder` finds the outermost folder named for tests below the unit's own folder; the unit's folder itself never counts. Files of one folder form a group. Inside a group, `target_of` joins a Rust file under `tests/<stem>/` to the target `<stem>.rs` or `<stem>/main.rs`. When the group holds more than one target, a target with at least `OWN_NOTE_TESTS` tests gets a suite of one file, and the rest form the folder's suite. `main_suite` marks the suite that carries the unit's name, and `title_safe` keeps odd marks in names out of the title.

`name_notes` fills the note path of each test file with `suite_for`, which prefers the suite of the file or its target, then the deepest folder suite, then the deepest suite beside the code.

`scripted_tests` finds scripts and notes whose name holds a whole test word, and `runner_configs` finds test runner configuration files; each list is cut at `MAX_SCRIPTED`. `scripted_tests` skips the repository's own vault and any folder holding a vault manifest under either name of the meta folder, `.codelore` or the older `.codewiki`, so a nested vault made by an older release is left out too.

## Items

- `pub const OWN_NOTE_TESTS: usize` — tests in one target that earn it a suite of its own when its folder holds other test files: the point where a note's list of files is cut.
- `pub(crate) const TITLE: &str` — how the title of a suite starts; the name of its unit's package follows.
- `pub enum Place` — where the tests of a suite stand.
- `pub struct Suite` — A group of test files with a note of its own.
- `const CSHARP_TEST_PROJECTS: [&str; 4]` — how the folder of a C# test project ends, as `units::is_test_file` reads it: `Core.Tests`.
- `suites` — the suites of a repository, by id. `paths` are the repository's files (repository-relative, with forward slashes): the file that roots a Rust test target may hold no test itself, and is no test file then.
- `fn target_of(path: &str, folder: &str, exists: &HashSet<&str>) -> String` — the file that roots the test target of the test file `path` in the test folder `folder`. In a folder named `tests`, a Rust file under `<stem>/` belongs to the target `<stem>.rs`, else `<stem>/main.rs`, when that file is among `exists`: cargo builds it as a module of that target (`mod x;`, `#[path = "<stem>/x.rs"]`). Any other file is a target of its own. `target_folder` reads the same rule back.
- `fn target_folder(file: &str) -> Option<&str>` — the folder whose files belong to the test target rooted at `file`, as `target_of` groups them: `tests/<stem>` for `tests/<stem>.rs` and for `tests/<stem>/main.rs`. None for a file that roots no Rust target.
- `type UnitCounts = BTreeMap<usize, usize>` — how many units count each one for a test file's direct reach.
- `fn direct_units<'a>(map: &'a TestMap, units: &Units) -> HashMap<&'a str, UnitCounts>` — the units of the source files each test file depends on directly, with how many of those files each unit holds. Source files that share their list of direct tests (every file of a Go package) are counted once for the list: a count for each pair of a file and a test grows with files times tests.
- `fn unit_of_test(units: &Units, path: &str, reached: Option<&UnitCounts>) -> Option<usize>` — the unit a test file belongs to: the unit that holds it, else the unit whose folder is the deepest one that holds it, else the unit that holds most of the files it depends on directly (`reached`: how many of those files each unit holds).
- `pub(crate) fn unit_of_file(units: &Units, path: &str) -> Option<usize>` — index of the unit that holds the file `path`: the unit it is a file of, else the unit whose folder is the deepest one that holds it.
- `fn test_folder(path: &str, unit_dir: &str) -> Option<String>` — the test folder of a test file: the outermost folder that holds it and is named for tests (JVM `src/test` among them) or is a C# test project. When the file stands in the unit's folder `unit_dir`, only folders strictly below it count: the unit's own folder is never its test folder, whatever its name (`crates/testing`, a package folder `e2e`).
- `fn within(path: &str, dir: &str) -> bool` — whether the folder `dir` holds `path`; the root holds everything.
- `pub fn suite_for<'a>(path: &str, ids: impl IntoIterator<Item = &'a str>) -> Option<&'a str>` — the id among `ids` of the suite that covers the test file `path`: the suite of the file itself or of the test target it is a module of, else the deepest folder suite that holds it, else the deepest suite of tests beside the code whose unit holds it. `path` is repository-relative; a path written with backslashes is read with forward slashes, as the ids and the scan write them.
- `name_notes` — fill in `TestFile::note` and `ImpactedTestFile::note` with the vault path of the suite note that covers each file, as the manifest `meta` records it. A file of inline tests is covered by none.
- `pub(crate) const MAX_SCRIPTED: usize` — scripted or manual test files a note cites, and, counted apart, runner configuration files it cites: each kind is cut at this many.
- `scripted_tests` — scripts and notes of tests that the test map does not list, among the repository's `paths` (repository-relative, with forward slashes, as the scan writes them): a script or a note whose name, or the name of one of whose folders, holds a whole word of `TEST_WORDS`. The first `MAX_SCRIPTED` by path. The scan leaves out the repository's own vault, the folder `obsidian` at the root. Notes of another vault inside the repository, such as a nested project's, are no tests either: a file in a folder that holds a vault's manifest is left out. A plain folder named `obsidian` elsewhere is ordinary content.
- `fn words(name: &str) -> Vec<&str>` — the words of a name: its parts between `-`, `_` and `.`, split again where the case changes (`ReleaseQA` is `Release` and `QA`, `E2ETests` is `E2E` and `Tests`).
- `pub(crate) fn runner_configs<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<String>` — the configuration files of test runners among the repository's `paths`: Jest, Vitest, Playwright and Cypress by name anywhere, `pytest.ini` and `tox.ini`, and at the root `conftest.py` and `.config/nextest.toml`. The first `MAX_SCRIPTED` by path.

And 9 more items.

## Depends on

- [[Testmap Module]] — uses `ImpactedTestFile`, `TestFile`, `TestMap`
- [[Units]] — uses `Units`, `index_of_file`
- [[cl-core]] — uses `VAULT_DIR`
- [[Vault Meta Module]] — uses `NAMES`
- [[Filemap Module]] — uses `MAX_FILES_LISTED`
- [[Words Module]] — uses `title_safe`
- [[VaultMeta]] — uses `VaultMeta`
- [[TestKind]] — uses `TestKind`

## Used by

- [[cl-wiki]] — from `file_link`, `protects`, `suite`
- [[Analysis Module (api)]] — from `impacted_tests`, `test_map`
- [[Stages Module]] — from `suite_notes`, `testing_note`
- [[Commands Module]] — from `python_tests`
- [[Moves Module]] — from `names_no_package`
- [[Plan Module]] — from `Plan`
- [[Test Notes Module]] — from `tested`
- [[Testing Module]] — from `impacted_tests`

## Tested by

22 tests in `crates/cl-wiki/src/suites/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`
- and 7 more

```sh
cargo test -p cl-wiki --lib suites::tests::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The tests inside the module pin down how files are grouped: which folder or unit a test file belongs to, which suite covers a file, which suite carries the unit's name, that a Rust test target split into module files keeps one suite, that a file of forty tests among others gets its own suite while one alone in its folder is not split, how names are split into words, a path with backslashes finding its suite, and which scripts and runner configurations are found and in what order. The repository's own vault and a nested vault's notes are left out, and a plain folder named `obsidian` is ordinary content.

The pipeline tests run a whole sync and show:

- a Python package with a `tests` folder has one suite, and Go tests beside the code get a suite whose name changes when a folder of tests joins them;
- a suite note lists at most 40 files and says how many more, and has no such line at exactly 40;
- a test target split into module files keeps its suite note and its explanation, and the crate's own suite then lists the other files only;
- a suite whose plan is dropped, because one test less joins it to its folder's suite, waits in a retire proposal instead of being deleted;
- a listed file that stops reaching a note does not make an explained note behind, but an own source in a folder named `testing` still does.

The moves and removals tests run the module only as part of a sync, and say nothing about suites. The health suite builds on it only by indexing.

What they leave open: layouts of other languages than the samples use, and odd nesting of test folders, are checked only where a sample has them.

## Gotchas

- The unit's own folder is never its test folder, even when it is named `tests` or `e2e`. Only folders strictly below it count.
- Paths are read with forward slashes; `suite_for` converts backslashes, but ids and the scan always use forward slashes.
- A file of inline tests is covered by no suite, so its `note` stays empty.
- A suite of one file exists only when the group has more than one target. A big file alone in its folder stays in the folder's suite.
- A test file in no unit joins a folder suite it stands in, if there is one; otherwise it has no suite.
- When looking for scripted tests, the repository's own vault and every folder with a vault manifest are skipped, whether the vault's meta folder is `.codelore` or the legacy `.codewiki`. A plain folder named `obsidian` elsewhere counts as normal content.
- Ties between suites go to the first id.
- `suites` reads only the `direct` lists of the test map. The `indirect` names (cut at 8) and `indirect_total` play no part, so the cut of the map does not change the suites.
- Equal lists are told apart by address, not content. A map built by hand with separate copies of one list gives the same suites, only with more counting.

## See also

- [[_index]]
- [[cl-wiki]]
