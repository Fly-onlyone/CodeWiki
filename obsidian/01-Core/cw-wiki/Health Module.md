---
tags: [core, cw-wiki, module]
---

# Health Module

> Code health: dead code, documentation drift and per-file health scores.

## What it does

This module finds three kinds of trouble: code nothing uses, notes that no longer match the code, and files that are too big or too tangled. It reads CodeWiki's own index, not a compiler, so names are matched without full type information. Each dead-code finding therefore says how sure it is. The results feed the app, the API and the CI check.

## Source

- `crates/cw-wiki/src/health.rs` — module `cw_wiki::health`

## How it works

`dead_code` marks a symbol as referenced when it has an incoming call, reference or implement edge. A type is alive when any of its methods is used. It skips modules, impls, macros, entry points (`main`, Go `main` and `init`, a C# `Main`, Kotlin overrides and operators, C loader entries such as `DllMain`), symbols marked `GENERATED_ATTR` (generated code is nobody's to delete), all items of a trait, public methods of types that implement a trait, and API: public in a library crate, an exported Go name outside `internal`, or what a C or C++ header declares. `is_test_symbol` counts an item marked `CFG_TEST_ATTR` (`#[cfg(test)]`) as a test. What remains is `Likely` only when the symbol is Rust, private and has no attribute that could register it. Otherwise it is `Possible`, with the reason in words.

`doc_drift` goes through every note. A note whose subject is gone gets one `SubjectGone` finding and is checked no further. Other notes can report a cited source that is gone, a source that changed since a hand-edited note was reviewed, a wikilink that matches no note, and a backticked path that is not in the repository.

The dead-path check depends on who wrote the note. A generated note no agent explained is skipped. A generated note an agent explained is checked only in the sections the agent wrote. Any other note is checked whole. `repo_path` reads a span from the repository root: a leading `./` goes, and a span with `..` names no path.

`file_health` starts each source file at 10 and subtracts penalties for long files and functions, large types, high fan-out, mutual dependency, many parameters, undocumented or wide API, and dead code. The lowest score is 1. Mutual dependency uses only edges above `Confidence::Low`, so one guess does not tangle two files. Fan-out counts every edge.

## Items

- `pub enum Certainty` — how sure the index is that a symbol is unused.
- `pub struct DeadSymbol` — A symbol that nothing references, with where it is and why it is listed. `lines` is its length in lines.
- `pub(crate) const PASSIVE_ATTRS: [&str; 13]` — attributes that only describe an item and never make it reachable.
- `fn is_kotlin_dispatch(symbol: &Symbol) -> bool` — A Kotlin member the language reaches by itself: one that overrides, which the supertype's callers reach, and an operator, which an expression calls.
- `fn is_go_entry_point(symbol: &Symbol) -> bool` — the functions the Go runtime calls: `main`, and each `init`.
- `fn is_go_api(symbol: &Symbol, by_name: &HashMap<&str, &Symbol>) -> bool` — an exported Go name outside `package main` and outside an `internal` folder is the package's API, which code outside the repository may use.
- `fn is_csharp_main(symbol: &Symbol) -> bool` — A C# program's `Main`, which the runtime calls.
- `pub fn dead_code(index: &Index) -> Result<Vec<DeadSymbol>>` — symbols nothing refers to. Reported: functions, methods, types, constants and statics with no incoming call, reference or implementation edge. Skipped: entry points, tests, trait items and trait-impl methods (reached by dynamic dispatch), enum and struct members, and anything public in a library crate (it is API).
- `pub enum DriftKind` — what is wrong with the note, as `Drift` reports it.
- `pub struct Drift` — one way a note has drifted from the repository. `note` is the note, `detail` says what is missing or changed.
- `pub struct DocReport` — how much of the code the notes cover, and where they have drifted.
- `fn fenced_out(text: &str) -> impl Iterator<Item = &str>` — the lines of a note's text that stand outside its fenced code blocks.
- `fn repo_path(span: &str) -> Option<&str>` — the repository path a backticked span names, read from the repository root as `gone::path_in` reads it: a leading `./` goes, and a span that climbs out with `..` names none. An import specifier (`./util/text`) is then no path of the repository unless its folder is one.
- `fn looks_like_path(span: &str) -> bool` — does a backticked span look like a repo path (`src/a.rs`, `crates/cw-core/`)?
- `pub fn doc_drift(root: &Path, index: &Index) -> Result<DocReport>` — where the documentation no longer matches the code.
- `pub struct Finding` — one thing a detector found in a file.
- `pub struct FileHealth` — the health of one source file: its score and the findings that lowered it.
- `pub(crate) const MANY_METHODS: usize` — internal constant; used by `extract_types`, `file_health`.
- `fn parameter_count(signature: &str) -> usize` — number of parameters in a function signature, not counting a receiver. Counts top-level commas of the first parenthesised group, so generic arguments and nested tuples do not inflate it.
- `pub fn file_health(index: &Index) -> Result<Vec<FileHealth>>` — health score for every source file with symbol support, worst first.

And 10 more items.

## Depends on

- [[Index]] — uses `Index`, `crates`, `edges`, `files`
- [[Units Module]] — uses `is_csharp_test_attribute`, `is_kotlin_entry`, `is_test_file`
- [[Language]] — uses `from_path`, `has_symbol_support`, `is_c_family`
- [[Kotlin Module]] — uses `EXTENSION_ATTR`, `KOTEST_ATTR`
- [[VaultMeta]] — uses `load`, `registry`
- [[cw-core]] — uses `VAULT_DIR`
- [[Error Module]] — uses `Result`
- [[Model Module]] — uses `FileRecord`

## Used by

- [[cw-wiki]] — from `a_cycle_is_two_sibling_files_not_a_module_and_its_parent`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `checks_only_the_agents_sections_of_an_explained_note`, `finds_dead_code_without_false_alarms`
- [[Api Module]] — from `dead_code`, `doc_drift`, `file_health`
- [[Refactor Module]] — from `extract_types`, `move_functions`, `split_files`
- [[codewiki]] — from `run`
- [[Ci Module]] — from `check`

## Tested by

4 tests inline in `crates/cw-wiki/src/health.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/health.rs`

```sh
cargo test -p cw-wiki --lib health::
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test health
```

## What the tests protect

Inline tests hold the small readers of the module: the count of parameters without receivers or nested commas, which backticked spans look like repository paths, how a span is read from the repository root, and that fenced lines of a note are skipped.

The tests in their own file run the three analyses on fixture repositories:

- dead code: unused private items are found and used ones are not, with no false alarms; a private item used through a receiver or a constant stays alive;
- file health: a file gets a score with reasons for what lowered it;
- a cycle means two sibling files that use each other, and not a module with its parent;
- documentation drift: coverage is counted, and drift of the kinds the module names is reported;
- an explained note is checked only in the sections the agent wrote, and a note that waits to be retired is no note of the wiki.

The briefing tests reach the module through the flow that decides what an agent is told.

Unprotected: the `Likely` and `Possible` split for languages other than Rust, and the entry points of Go, C#, Kotlin and C, have little or no case here. The thresholds of each penalty in a score, the rule that a source change counts only for hand-edited notes, and an import specifier that must not read as a path are not asserted one by one. Pass or fail of whole runs says little about the exact scores.

## Gotchas

- Only Rust symbols can be `Likely` dead. Other languages are `Possible`, because reflection and decorators are invisible to the index.
- A module and the file that declares it with `mod` do not count as a mutual dependency.
- A generated note that no agent explained is not checked for dead paths: it copies source comments, where paths are often examples, and the next sync rewrites it. Once an agent explains it, only the agent's sections are checked.
- A source change counts as drift only for hand-edited notes. Generated notes are rewritten on sync.
- A backticked path is only checked when its first folder exists in the repository or vault. Paths that exist but are ignored by the scan, such as build output, are not flagged either.
- An import specifier such as "./util/text" is read from the repository root, so it is no path unless its folder exists there.
- A note of something gone never adds sources to the coverage count, since its sources are skipped.

## See also

- [[_index]]
- [[cw-wiki]]
