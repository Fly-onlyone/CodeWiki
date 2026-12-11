---
tags: [core, cw-wiki, module]
---

# Own Project Tests Module

> Module `cw_wiki::briefing::own_project_tests` defining 27 items, including `note`, `card`, and `NOTE`.

## Source

- `crates/cw-wiki/src/briefing/own_project_tests.rs` — module `cw_wiki::briefing::own_project_tests`

## Items

- `fn call(tool: &str, tool_input: serde_json::Value) -> serde_json::Value` — private function, returns `serde_json::Value`; called by `a_search_is_a_search_tool_or_a_command_that_starts_with_one`, `each_host_has_its_own_tools_that_edit`.
- `fn a_file_is_read_against_the_call_and_never_on_another_machine()` — private function.
- `fn note(id: &str, path: &str, sources: &[&str]) -> NoteEntry` — private function, returns `NoteEntry`; called by `a_long_card_is_cut_at_the_cap_tested_by_first_then_gotchas`, `a_note_of_the_whole_file_speaks_before_one_of_some_of_its_symbols`, `a_tie_goes_to_a_module_then_a_type_then_a_crate_then_the_path`, `maps_and_notes_of_what_is_gone_do_not_count` and 3 more.
- `fn ids<'a>(chosen: &(&'a NoteEntry, Vec<&'a NoteEntry>)) -> Vec<&'a str>` — private function, returns `Vec<&'a str>`; called by `a_note_of_the_whole_file_speaks_before_one_of_some_of_its_symbols`, `a_tie_goes_to_a_module_then_a_type_then_a_crate_then_the_path`, `maps_and_notes_of_what_is_gone_do_not_count`, `the_note_with_the_fewest_sources_speaks_and_the_others_are_named`.
- `const NOTE: &str` — private constant; used by `a_card_starts_with_the_label_and_holds_what_the_note_says`, `a_note_cannot_pass_for_another_card_or_for_the_hooks_own_lines`, `a_note_that_differs_from_its_file_says_so_right_after_the_label`, `one_line_names_the_note_and_the_first_sentence` and 2 more.
- `fn card<'a>(text: &'a str, others: &'a [String], importers: Option<&'a Importers>) -> Card<'a>` — private function, returns `Card<'a>`; called by `a_card_starts_with_the_label_and_holds_what_the_note_says`, `a_long_card_is_cut_at_the_cap_tested_by_first_then_gotchas`, `a_note_cannot_pass_for_another_card_or_for_the_hooks_own_lines`, `a_note_that_differs_from_its_file_says_so_right_after_the_label` and 3 more.
- `fn a_card_starts_with_the_label_and_holds_what_the_note_says()` — private function.
- `fn project_with_notes(root: &Path, hash: &str)` — A vault in `root` with one note `Serve Module` that cites `src/serve.rs` as it is now, and one crate note that cites it too.

And 19 more private items with no comment.

## Depends on

- [[Edit Module]] — uses `choose_note`, `edit_paths`, `file_note`, `is_search`
- [[Card Module]] — uses `CARD_LIMIT`, `Card`, `IMPORTERS_LISTED`, `Importers`
- [[cw-core]] — uses `VAULT_DIR`
- [[Hash Module]] — uses `source_hash`
- [[Key]] — uses `path`
- [[NoteEntry]] — uses `NoteEntry`
- [[SourceRef]] — uses `SourceRef`
- [[VaultMeta]] — uses `save`

## Tested by

21 tests inline in `crates/cw-wiki/src/briefing/own_project_tests.rs`.

```sh
cargo test -p cw-wiki --lib briefing::own_project_tests::
```

## See also

- [[_index]]
- [[cw-wiki]]
