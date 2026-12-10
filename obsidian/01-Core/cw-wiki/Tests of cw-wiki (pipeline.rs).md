---
tags: [core, cw-wiki, test-suite]
---

# Tests of cw-wiki (pipeline.rs)

> Tests of the `cw-wiki` crate in `crates/cw-wiki/tests/pipeline.rs`: 127 tests.

## What it protects

This suite guards the whole wiki generation pipeline, from scanning a repository to the notes on disk. It checks that a first run writes a linked vault, that a second run changes nothing, that a source change regenerates only the notes it affects, and that a note a person edited gets a proposal and is never overwritten. It also guards what happens to notes when code moves or goes away: an explanation follows its subject, hand-written notes about deleted code wait in one retire proposal, nothing is deleted before the deletion is committed, and links to retired notes become plain words.

The report of a run is checked here too: its lint warnings are broken down by rule, and a report saved before that breakdown still reads.

Further tests check that Python, TypeScript, Java, Kotlin, C#, Go, C, C++ and mixed repositories each get a full vault, with the right build and test commands. Others guard the notes about tests (suite notes, the Testing note, `Tested by`, and when an explanation counts as behind or incomplete) and the notes about CI (one note per workflow file, the guide from push to release, workflow files that do not parse, and size limits). A last group checks that odd file, folder and workflow names never fail the vault linter.

These are end to end tests against small fixture repositories.

## Source

- `crates/cw-wiki/tests/pipeline.rs` — test file

## How it works

Each test builds a fixture repository in a temporary folder with the `write` helper. The basic fixture is a small Rust workspace with an engine crate and a command line crate. Other helpers build a hand-written vault, a Go ledger, C and C++ projects, a React project, a pnpm workspace, a C# solution, a repository with tests, and one with workflows (`ci_fixture`: the tested repository plus two workflow files, a local action and a script).

The `run` helper does what a sync does: `scan_repo`, then `analyze`, then `generate` with a commit name. `run_settled` runs twice. It checks that the first run links every note and that every note passes the strict vault lint, and that the second run writes nothing. A test reads the written notes back and checks their text, the manifest and the registry under the vault.

Tests about moves and deletions change the files and run again. Tests about git state make a real repository in the temporary folder with the `git` helper. Proposals are read through the vault's proposal functions. Tests about explanations send text through the explanations module before they change code.

Run one test alone by adding its name to the command in `Tests`.

## Tests

- `crates/cw-wiki/tests/pipeline.rs` — 127 tests: `first_run_writes_a_linked_vault`, `the_report_breaks_the_lint_warnings_down_by_rule`, `a_link_by_folder_path_opens_its_note`, `a_listed_note_whose_file_is_gone_is_not_found`, `second_run_changes_nothing`, `source_change_regenerates_only_affected_notes`, `human_edited_notes_get_a_proposal_not_an_overwrite`, `existing_vault_is_adopted_without_changes`, `a_type_that_moves_between_crates_keeps_the_vault_consistent`, `an_explanation_follows_its_subject_to_a_new_place`, `a_move_with_two_possible_ends_carries_nothing`, `git_names_the_end_of_a_move_among_several`, `a_moved_note_keeps_a_name_that_is_unique_in_the_vault`, `hand_written_notes_about_deleted_code_wait_in_one_retire_proposal`, `a_note_about_a_placeholder_in_a_folder_that_is_gone_waits_to_be_retired`, `a_placeholder_whose_folder_deletion_is_not_committed_waits`, `a_note_whose_links_all_lead_nowhere_waits_to_be_retired`, `notes_with_a_live_link_or_no_judgeable_link_stay_unjudged`, `a_hand_written_note_follows_a_file_that_moved`, `approving_a_retire_proposal_deletes_all_but_the_notes_left_out`, `approving_what_waits_decides_a_sync_an_agent_and_a_retire_proposal`, `a_batch_decision_by_a_reviewer_records_who_decided`, `rejecting_a_retire_proposal_keeps_every_note_as_history`, `a_note_changed_after_the_proposal_is_not_deleted_by_it`, `a_file_that_comes_back_takes_its_note_out_of_the_proposal`, `the_home_note_reaches_every_folder_of_hand_written_notes`, `a_wiki_synced_in_a_linked_worktree_keeps_the_name_of_its_repository`, `a_repository_without_code_gets_a_home_note_that_names_no_crates`, `a_proposal_that_waits_for_a_note_of_something_gone_cannot_be_approved`, `links_to_retired_notes_become_plain_words_and_their_attachments_go`, `a_dead_link_of_the_agents_is_mended_in_a_note_whose_facts_did_not_change`, `a_sync_unlinks_what_it_removes_in_the_notes_of_their_owner`, `folders_a_run_leaves_empty_are_removed`, `duplicate_names_in_an_existing_vault_do_not_abort`, `a_note_nobody_wrote_in_goes_with_its_subject_at_once`, `without_git_written_work_outlives_its_subject`, `written_work_waits_until_the_deletion_is_committed`, `committed_written_work_goes_once_the_deletion_is_committed`, `a_note_git_cannot_bring_back_stays`, `a_python_package_gets_a_full_vault` and 87 more. Run: `cargo test -p cw-wiki --test pipeline`.

## Protects

- [[Actions Module]]
- [[Analyze Module]]
- [[C Module]]
- [[Cdeps Module]]
- [[Cfamily Module]]
- [[Ci Module (render)]]
- [[Cmake]]
- [[Cmake Module]]
- [[Commands Module]]
- [[Community Module]]
- [[Confidence]]
- [[Counts]]
- [[CPlan]]
- [[Csharp Module]]
- [[Doctext Module]]
- [[Explain Module]]
- [[Explanation Module]]
- [[Explanations Module]]
- [[Filemap Module]]
- [[Generate Module]]
- and 64 more

## Gotchas

- The file is very large and the tests are slow compared with unit tests, because each runs a full scan and generation, and `run_settled` runs it twice.
- Many tests assert on exact note text, so a change in the wording of a rendered section fails many at once even if the behaviour is right.
- The tests that involve deletions and moves need `git` on the path and depend on its behaviour about committed and uncommitted removals.
- A failure in a shared fixture, such as a changed sample file, can break unrelated tests, since many share the same fixture.
- The workflow tests write fixture workflow files into the temporary folder only. Nothing runs them, so a test never shows that a workflow works on a real runner.

## See also

- [[_index]]
- [[cw-wiki]]
- [[Testing]]
