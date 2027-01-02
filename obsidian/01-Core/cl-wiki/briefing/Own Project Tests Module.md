---
tags: [core, cl-wiki, module]
---

# Own Project Tests Module

> This is the unit test module for the briefing code that works on a project's own wiki: the edit and search detection of the Edit Module and the card text of the Card Module.

## What it does

This is the unit test module for the briefing code that works on a project's own wiki: the edit and search detection of the [[Edit Module]] and the card text of the [[Card Module]]. It holds only tests and their helpers, and no production code.

## Source

- `crates/cl-wiki/src/briefing/own_project_tests.rs` — module `cl_wiki::briefing::own_project_tests`

## How it works

Helpers build the inputs. `call` makes a hook input from a tool name and its input. `note` makes a `NoteEntry` with given sources, and `ids` lists the ids a choice picked. `card` makes a `Card` from text, other notes and importers. `project_with_notes` writes a vault in a temporary folder with a note that cites a source file and a crate note that cites it too, with a given hash. The tests then call the public functions of the two modules and compare the result. Run one test with `cargo test -p cl-wiki --lib briefing::own_project_tests::` followed by its name.

## Items

- `fn call(tool: &str, tool_input: serde_json::Value) -> serde_json::Value` — private function, returns `serde_json::Value`; called by `a_search_is_a_search_tool_or_a_command_that_starts_with_one`, `each_host_has_its_own_tools_that_edit`.
- `fn a_file_is_read_against_the_call_and_never_on_another_machine()` — private function.
- `fn note(id: &str, path: &str, sources: &[&str]) -> NoteEntry` — private function, returns `NoteEntry`; called by `a_long_card_is_cut_at_the_cap_tested_by_first_then_gotchas`, `a_note_of_the_whole_file_speaks_before_one_of_some_of_its_symbols`, `a_tie_goes_to_a_module_then_a_type_then_a_crate_then_the_path`, `maps_and_notes_of_what_is_gone_do_not_count` and 3 more.
- `fn ids<'a>(chosen: &(&'a NoteEntry, Vec<&'a NoteEntry>)) -> Vec<&'a str>` — private function, returns `Vec<&'a str>`; called by `a_note_of_the_whole_file_speaks_before_one_of_some_of_its_symbols`, `a_tie_goes_to_a_module_then_a_type_then_a_crate_then_the_path`, `maps_and_notes_of_what_is_gone_do_not_count`, `the_note_with_the_fewest_sources_speaks_and_the_others_are_named`.
- `const NOTE: &str` — private constant; used by `a_card_starts_with_the_label_and_holds_what_the_note_says`, `a_note_cannot_pass_for_another_card_or_for_the_hooks_own_lines`, `a_note_that_differs_from_its_file_says_so_right_after_the_label`, `one_line_names_the_note_and_the_first_sentence` and 2 more.
- `fn card<'a>(text: &'a str, others: &'a [String], importers: Option<&'a Importers>) -> Card<'a>` — private function, returns `Card<'a>`; called by `a_card_starts_with_the_label_and_holds_what_the_note_says`, `a_long_card_is_cut_at_the_cap_tested_by_first_then_gotchas`, `a_note_cannot_pass_for_another_card_or_for_the_hooks_own_lines`, `a_note_that_differs_from_its_file_says_so_right_after_the_label` and 3 more.
- `fn a_card_starts_with_the_label_and_holds_what_the_note_says()` — private function.
- `fn project_with_notes(root: &Path, hash: &str)` — A vault in `root` with one note `Serve Module` that cites `src/serve.rs` as it is now, and one crate note that cites it too.

And 20 more private items with no comment.

## Depends on

- [[Edit Module]] — uses `choose_note`, `edit_paths`, `file_note`, `is_search`
- [[Card Module]] — uses `CARD_LIMIT`, `Card`, `IMPORTERS_LISTED`, `Importers`
- [[cl-core]] — uses `VAULT_DIR`
- [[Hash Module]] — uses `source_hash`
- [[Briefing Module]] — uses `legacy_notice`
- [[NoteEntry]] — uses `NoteEntry`
- [[SourceRef]] — uses `SourceRef`
- [[VaultMeta]] — uses `save`

## Tested by

22 tests inline in `crates/cl-wiki/src/briefing/own_project_tests.rs`.

```sh
cargo test -p cl-wiki --lib briefing::own_project_tests::
```

## What the tests protect

These tests hold in place: patch parsing; which tools edit for each host; which commands count as a search; the search reminder, also for the plugin from before the rename; the notice that tells an old session about the renamed plugin; path resolution that never looks at another machine; which note is chosen for a file; the card layout, with the label first, what the note says, a line when the note is older than the file, and facts-only notes; the cut order at the cap, `Tested by` first and the label never cut; protection against a note that mimics the hook's lines; the one-line form of a card; the importers from the backend; and what a vault gives for a file: a note, a stale note, an empty hash that is never stale, no note, and an error for a damaged notes file. They do not exercise the hook through a real agent.

## Gotchas

- The tests that touch the vault write to a temporary folder and hash real files, so they depend on the file hash function; a change of hashing breaks the stale tests.
- The note text used is a fixed constant; changing a card section name in the code changes these results.
- Several asserts compare whole sentences, such as the label and the notice for the renamed plugin, so a change of wording in the code fails them on purpose.

## See also

- [[_index]]
- [[cl-wiki]]
