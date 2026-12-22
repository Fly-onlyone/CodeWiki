---
tags: [core, cl-wiki, module]
---

# Health Module

> Code health: dead code, documentation drift and per-file health scores.

## What it does

This module finds three kinds of trouble: code nothing uses, notes that no longer match the code, and files that are too big or too tangled. It reads CodeLore's own index, not a compiler, so names are matched without full type information. Each dead-code finding therefore says how sure it is. The results feed the app, the API and the CI check.

## Source

- `crates/cl-wiki/src/health.rs` — module `cl_wiki::health`

## How it works

`dead_code` marks a symbol as referenced when it has an incoming call, reference or implement edge. A type is alive when any of its methods is used. It skips modules, impls, macros, entry points (`main`, Go `main` and `init`, a C# `Main`, Kotlin overrides and operators, C loader entries), generated code, items declared inside a function body, trait items, public methods of types that implement a trait, test and build-script code, and API: public in a library crate, an exported Go name outside `internal`, or what a C or C++ header declares.

What remains gets a `Certainty` from `unused_because`. It is `Likely` only when the symbol is Rust, private, has no attribute that could register it, and no other method of its crate shares its name. A method with a shared name is `Possible`, because a call `.read(..)` on a receiver of unknown type may mean any of them and the resolver then records none. Everything else is `Possible`, with the reason in words.

`doc_drift` goes through every note. A note whose subject is gone gets one `SubjectGone` finding and is checked no further. Other notes can report a cited source that is gone, a source that changed since a hand-edited note was reviewed, a wikilink that matches no note, and a backticked path that is not in the repository.

The dead-path check depends on who wrote the note. A generated note no agent explained is skipped. A generated note an agent explained is checked only in the sections the agent wrote. Any other note is checked whole.

`file_health` starts each file at 10 and subtracts penalties for long files and functions, large types, high fan-out, mutual dependency, many parameters, undocumented or wide API, and dead code. The lowest score is 1. Mutual dependency ignores `Confidence::Low` edges.

## Items

- `pub enum Certainty` — how sure the index is that a symbol is unused.
- `pub struct DeadSymbol` — A symbol that nothing references, with where it is and why it is listed. `lines` is its length in lines.
- `pub(crate) const PASSIVE_ATTRS: [&str; 13]` — attributes that only describe an item and never make it reachable.
- `fn is_test_symbol(symbol: &Symbol, build_scripts: &HashSet<String>) -> bool` — test code, and code only the build runs: a symbol of a crate's build script, one of `build_scripts`.
- `fn is_csharp_main(symbol: &Symbol) -> bool` — A C# program's `Main`, which the runtime calls.
- `fn is_local_item(symbol: &Symbol, by_name: &HashMap<&str, &Symbol>) -> bool` — true for an item declared inside a function or method body, at any depth (a struct local to a function, or a method of one): the index does not follow the uses of local items.
- `fn shared_method_names(symbols: &[Symbol]) -> HashSet<(&str, &str)>` — the Rust method names that two or more methods of one crate share, as `(crate, name)`. A call by such a name on a receiver of unknown type (`env.read(path)`) may mean any of them, and the resolver then records none, so the index cannot say that one of them is never called.
- `pub fn dead_code(index: &Index) -> Result<Vec<DeadSymbol>>` — symbols nothing refers to. Reported: functions, methods, types, constants and statics with no incoming call, reference or implementation edge. Skipped: entry points, tests and build scripts, items local to a function, trait items and trait-impl methods (reached by dynamic dispatch), enum and struct members, and anything public in a library crate (it is API).
- `pub enum DriftKind` — what is wrong with the note, as `Drift` reports it.
- `pub struct Drift` — one way a note has drifted from the repository. `note` is the note, `detail` says what is missing or changed.
- `pub struct DocReport` — how much of the code the notes cover, and where they have drifted.
- `fn fenced_out(text: &str) -> impl Iterator<Item = &str>` — the lines of a note's text that stand outside its fenced code blocks.
- `fn folders_of(files: &[cl_core::FileRecord]) -> HashSet<&str>` — every folder that holds one of `files`, at any depth.
- `fn gone_detail(why: Gone) -> &'static str` — what a note of something gone says about why it is still in the vault.
- `pub fn doc_drift(root: &Path, index: &Index) -> Result<DocReport>` — where the documentation no longer matches the code.
- `pub struct Finding` — one thing a detector found in a file.
- `pub struct FileHealth` — the health of one source file: its score and the findings that lowered it.
- `pub(crate) const MANY_METHODS: usize` — internal constant; used by `extract_types`, `large_type`.
- `fn fan_out(path: &str, graph: &FileGraph) -> Vec<Finding>` — `high-fan-out` and `mutual-dependency`: a file that depends on many others, and one that depends on a file that depends back on it.
- `pub fn file_health(index: &Index) -> Result<Vec<FileHealth>>` — health score for every source file with symbol support, worst first.

And 22 more items.

## Depends on

- [[Index]] — uses `Index`, `crates`, `edges`, `files`
- [[Detect Module]] — uses `is_csharp_test_attribute`, `is_kotlin_entry`, `is_test_file`
- [[Language]] — uses `from_path`, `has_symbol_support`, `is_c_family`
- [[Model Module]] — uses `Edge`, `FileRecord`
- [[Kotlin Module]] — uses `EXTENSION_ATTR`, `KOTEST_ATTR`
- [[Rustscan Module]] — uses `build_script`, `is_test_path`
- [[VaultMeta]] — uses `load`, `registry`
- [[cl-core]] — uses `VAULT_DIR`

## Used by

- [[cl-wiki]] — from `a_cycle_is_two_sibling_files_not_a_module_and_its_parent`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `checks_only_the_agents_sections_of_an_explained_note`, `finds_dead_code_without_false_alarms`
- [[Analysis Module (api)]] — from `dead_code`, `doc_drift`, `file_health`
- [[Refactor Module]] — from `extract_types`, `move_functions`, `split_files`
- [[Analysis Module]] — from `dead_code`, `doc_drift`, `health`
- [[Ci Module]] — from `check`

## Tested by

4 tests inline in `crates/cl-wiki/src/health.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`

```sh
cargo test -p cl-wiki --lib health::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test test_files
```

## What the tests protect

Inline tests hold the small readers of the module: the count of parameters without receivers or nested commas (also for Go, C# and Python signatures), which backticked spans look like repository paths, how a span is read from the repository root, and that fenced lines of a note are skipped.

The tests in their own files run the three analyses on fixture repositories:

- dead code: unused private items are found as `Likely` and used ones are not; a private item used through a receiver, a macro, a constant or a private trait called through `&dyn` stays alive; items local to a function are never reported; a method whose name another method of its crate shares is at most `Possible`;
- test files and a crate's build script are neither dead nor risky code, while an unused function in a module whose name merely ends in `build` is still `Likely`; the security scan finds nothing in test folders;
- unit tests kept in a separate file credit their module and run with it;
- file health: a file gets a score with reasons for what lowered it, and the worst file comes first;
- a cycle means two sibling files that use each other, not a module with its parent, and not a guessed low-confidence edge;
- documentation drift: coverage is counted, and dead paths, broken links and changed sources are reported;
- an explained note is checked only in the sections the agent wrote, and a note that waits to be retired gives one `SubjectGone` finding.

The briefing tests reach the module through the flow that decides what an agent is told.

Unprotected: the `Likely` and `Possible` split for languages other than Rust, the entry points of Go, C#, Kotlin and C, the thresholds of each penalty in a score, and the `MissingSource` kind.

## Gotchas

- Only Rust symbols can be `Likely` dead. Other languages are `Possible`, because reflection and decorators are invisible to the index.
- A Rust method that shares its name with another method of the same crate is never `Likely`, even if unused: the index cannot tell which one a call meant.
- Items declared inside a function are never reported.
- A module and the file that declares it with `mod` do not count as a mutual dependency.
- A generated note that no agent explained is not checked for dead paths: it copies source comments, where paths are often examples, and the next sync rewrites it. Once an agent explains it, only the agent's sections are checked.
- A source change counts as drift only for hand-edited notes. Generated notes are rewritten on sync.
- A backticked path is only checked when its first folder exists in the repository or vault. Paths that exist but are ignored by the scan, such as build output, are not flagged either.
- An import specifier such as "./util/text" is read from the repository root, so it is no path unless its folder exists there.
- A note of something gone never adds sources to the coverage count, since its sources are skipped.

## See also

- [[_index]]
- [[cl-wiki]]
