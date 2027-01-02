---
tags: [core, cl-wiki, test-suite]
---

# Tests of cl-wiki (explanations.rs)

> Tests of the `cl-wiki` crate in `crates/cl-wiki/tests/explanations.rs` and the files it holds as modules: 6 files, 42 tests.

## Source

- `crates/cl-wiki/tests/explanations.rs` — test file
- `crates/cl-wiki/tests/explanations/tests_section.rs` — test file
- `crates/cl-wiki/tests/explanations/submit.rs` — test file
- `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs` — test file
- `crates/cl-wiki/tests/explanations/opening.rs` — test file
- `crates/cl-wiki/tests/explanations/queue.rs` — test file

## Tests

- `crates/cl-wiki/tests/explanations/tests_section.rs` — 16 tests: `an_explained_tested_note_without_the_section_about_its_tests_waits_as_incomplete`, `no_count_of_incomplete_notes_is_written_when_there_is_none`, `a_hand_edited_incomplete_note_does_not_wait`, `behind_comes_first_then_never_explained_then_incomplete`, `a_brief_gives_the_section_about_tests_only_for_a_tested_note`, `the_section_about_tests_is_refused_for_a_note_no_test_reaches`, `the_section_about_tests_alone_completes_an_incomplete_note`, `a_file_that_is_gone_is_said_so_and_naming_it_in_read_clears_the_note`, `the_answer_names_changed_and_gone_files_and_tells_the_writer_to_get_the_brief`, `an_over_limit_source_of_the_note_that_is_gone_turns_a_submit_back_to_a_sync`, `a_tests_section_the_note_lost_does_not_keep_the_carried_files`, `more_carried_files_than_a_submit_can_name_are_cleared_by_sending_every_section`, `a_section_sent_alone_keeps_what_the_other_sections_were_written_from`, `a_partial_submit_that_leaves_the_note_behind_says_so_and_the_queue_agrees`, `a_submission_that_writes_every_recorded_section_again_replaces_what_it_was_written_from`, `a_note_behind_the_code_that_lacks_the_section_about_tests_waits_as_behind`. Run: `cargo test -p cl-wiki --test explanations`.
- `crates/cl-wiki/tests/explanations/submit.rs` — 9 tests: `a_submission_is_woven_into_the_note_and_recorded`, `a_submission_whose_record_cannot_be_saved_leaves_the_note_as_it_was`, `a_note_that_is_behind_comes_first_and_is_cleared_by_writing_again`, `a_sync_counts_as_waiting_only_what_the_queue_lists`, `a_submission_with_faults_writes_nothing_and_names_each`, `a_command_block_in_run_it_locally_of_a_workflow_note_is_accepted`, `a_code_block_in_how_it_works_of_the_guide_from_push_to_release_is_refused`, `a_submission_against_an_older_note_or_older_facts_is_turned_back`, `a_sync_that_changes_no_fact_still_lets_the_note_be_written`. Run: `cargo test -p cl-wiki --test explanations`.
- `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs` — 7 tests: `a_file_with_crlf_line_endings_holds_up_no_note`, `an_explanation_recorded_from_raw_bytes_is_behind_only_when_they_change`, `a_sync_renews_a_raw_byte_hash_so_another_checkout_agrees`, `pictures_follow_the_sections_that_are_sent`, `the_diagram_of_a_flow_stays_above_the_agents_words`, `a_note_its_owner_edited_gets_a_proposal_and_is_not_written`, `a_fault_the_owner_wrote_is_not_held_against_the_agent`. Run: `cargo test -p cl-wiki --test explanations`.
- `crates/cl-wiki/tests/explanations/opening.rs` — 6 tests: `an_explanation_gives_a_note_its_sentence_and_changes_no_other_line`, `a_vault_explained_before_gets_its_sentences_at_the_next_sync`, `a_note_its_owner_changed_keeps_its_sentence`, `a_sync_puts_a_sentence_right_that_a_new_explanation_left_wrong`, `a_proposal_does_not_take_a_good_sentence_from_its_owner`, `each_sentence_that_says_only_the_kind_gives_way_to_an_explanation`. Run: `cargo test -p cl-wiki --test explanations`.
- `crates/cl-wiki/tests/explanations/queue.rs` — 4 tests: `the_queue_lists_what_waits_and_counts_all_of_it`, `a_brief_says_which_sections_are_the_agents`, `claimed_notes_are_left_out_of_the_queue_and_counted`, `every_lists_all_waiting_notes_and_marks_the_claimed`. Run: `cargo test -p cl-wiki --test explanations`.

## Protects

- [[Actions Module]]
- [[Backstage Module]]
- [[Commands Module]]
- [[Counts]]
- [[CrateInfo]]
- [[Discover Module]]
- [[Explanations Module]]
- [[Git]]
- [[Gone]]
- [[Gone Module]]
- [[Graph]]
- [[Graph Module]]
- [[Hash Module]]
- [[Job]]
- [[Label]]
- [[Lifecycle Module]]
- [[Manifest Module]]
- [[Metrics Module]]
- [[Note Module]]
- [[NoteEntry]]
- and 23 more

## See also

- [[_index]]
- [[cl-wiki]]
- [[Testing]]
