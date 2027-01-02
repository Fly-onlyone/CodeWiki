---
tags: [core, cl-wiki, test-suite]
---

# Tests of cl-wiki (pipeline.rs)

> Tests of the `cl-wiki` crate in `crates/cl-wiki/tests/pipeline.rs` and the files it holds as modules: 12 files, 157 tests.

## What it protects

This suite guards the whole wiki generation pipeline, from scanning a repository to the notes on disk. These are end to end tests on fixture repositories. A first run writes a linked vault, a second run changes nothing, a source change regenerates only the notes it affects, and a note a person edited gets a proposal and is never overwritten.

It guards what happens to notes when code moves or goes away. An explanation follows its subject to a new crate and is marked behind. After a package or program is renamed, its crate, module, suite and startup flow notes take the new name. A subject that only gets a new id in the same file is no move. A move with two possible ends carries nothing. A note nobody wrote in goes with its subject; written work waits until the deletion is committed.

Hand-written notes about deleted code, or whose links all lead nowhere, wait in one retire proposal. An approval that cannot delete anything says so and keeps the proposal waiting. Links to retired notes become plain words.

Links between notes are honest: an equal method name alone makes no user, and a test is no user of the code it tests. A hand-written note with the name of a crate never stops a sync.

Python, TypeScript, Java, Kotlin, C#, Go, C, C++ and mixed repositories each get a vault with the right build and test commands, and all notes name one Python test runner. A package's module count leaves test files out. A language without a parser is mapped at file level. Further tests guard the notes about tests and CI workflows. Odd names must never fail the vault linter.

## Source

- `crates/cl-wiki/tests/pipeline.rs` — test file
- `crates/cl-wiki/tests/pipeline/workflows.rs` — test file
- `crates/cl-wiki/tests/pipeline/moves_and_gone.rs` — test file
- `crates/cl-wiki/tests/pipeline/retire.rs` — test file
- `crates/cl-wiki/tests/pipeline/test_suites.rs` — test file
- `crates/cl-wiki/tests/pipeline/explained.rs` — test file
- `crates/cl-wiki/tests/pipeline/testing_notes.rs` — test file
- `crates/cl-wiki/tests/pipeline/js_python_units.rs` — test file
- `crates/cl-wiki/tests/pipeline/unmapped.rs` — test file
- `crates/cl-wiki/tests/pipeline/languages_a.rs` — test file

## How it works

Each test builds a fixture repository in a temporary folder with the `write` helper. The basic fixture is a small Rust workspace with an engine crate and a command line crate. Other helpers build a hand-written vault with a git history (`hand_written`), C and C++ projects, a React project, a pnpm workspace, a C# solution, a repository with tests, and one with workflows (`ci_fixture`: the tested repository plus two workflow files, a local action and a script). `named_repo` builds a repository of a chosen name from a list of files.

The `run` helper does what a sync does: `scan_repo`, then `analyze`, then `generate` with a commit name. `run_settled` runs twice. It checks that the first run links every note, that every note passes the strict vault lint, and that the second run writes nothing. A test reads the written notes back and checks their text, the manifest and the registry under the vault.

Tests about moves and deletions change the files and run again. Tests about git state make a real repository with the `git` and `commit_all` helpers. Proposals are read through the vault's proposal functions and decided through the explanations module. The `explain` helper does by hand what a submission does: it weaves the agent's sections into the note and records them, before a test changes code.

Run one test alone by adding its name to the command in `Tests`.

## Tests

- `crates/cl-wiki/tests/pipeline.rs` — 8 tests: `first_run_writes_a_linked_vault`, `the_report_breaks_the_lint_warnings_down_by_rule`, `a_link_by_folder_path_opens_its_note`, `a_listed_note_whose_file_is_gone_is_not_found`, `second_run_changes_nothing`, `source_change_regenerates_only_affected_notes`, `human_edited_notes_get_a_proposal_not_an_overwrite`, `existing_vault_is_adopted_without_changes`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/workflows.rs` — 27 tests: `a_workflow_file_gets_a_note_with_its_triggers_jobs_and_links`, `a_workflow_file_that_does_not_parse_still_gets_its_note`, `nothing_a_workflow_file_says_can_fail_the_lint`, `a_workflow_file_with_thousands_of_names_gets_a_short_note`, `a_script_with_a_note_of_its_own_links_to_that_note`, `the_guide_draws_at_most_thirty_nodes_and_counts_the_rest`, `events_that_start_the_same_workflows_are_one_node_of_the_guide`, `events_with_different_sets_stay_nodes_of_their_own_in_the_guide`, `two_workflow_files_with_one_cleaned_title_get_two_notes`, `a_local_action_a_workflow_uses_is_a_source_of_its_note`, `the_guide_cites_dependabot_and_the_actions_no_workflow_uses`, `a_repository_without_workflow_files_has_no_notes_about_them`, `the_workflow_notes_wait_for_an_agent_and_name_its_sections`, `line_ends_change_no_workflow_note`, `a_yaml_file_is_a_workflow_and_a_file_in_a_subfolder_is_not`, `a_script_links_to_the_note_of_its_folder_or_its_unit`, `a_source_file_whose_name_holds_a_backtick_does_not_fail_the_lint`, `a_folder_named_with_marks_gets_a_note_the_lint_and_its_links_accept`, `a_workflow_with_a_long_working_folder_and_many_commands_renders`, `a_workflow_with_an_empty_name_is_not_called_empty`, `a_workflow_file_whose_name_holds_a_backtick_does_not_fail_the_lint_in_build_and_test`, `source_and_test_files_with_odd_names_do_not_fail_the_lint`, `a_unit_whose_folder_name_holds_a_backtick_syncs_clean`, `a_workflow_note_lists_at_most_thirty_jobs_and_twenty_steps`, `the_guide_cites_the_ten_workflow_files_with_the_most_jobs`, `a_job_that_calls_a_workflow_that_cannot_be_read_links_to_its_note`, `what_a_workflow_file_holds_is_shown_as_it_is_and_never_too_long`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/moves_and_gone.rs` — 23 tests: `a_type_that_moves_between_crates_keeps_the_vault_consistent`, `an_explanation_follows_its_subject_to_a_new_place`, `a_move_with_two_possible_ends_carries_nothing`, `a_subject_with_a_new_id_in_the_same_file_did_not_move`, `a_module_whose_file_stays_is_not_the_new_one_of_its_name`, `git_names_the_end_of_a_move_among_several`, `a_moved_note_keeps_a_name_that_is_unique_in_the_vault`, `a_moved_note_named_after_its_old_package_takes_the_new_name`, `a_note_an_older_sync_carried_takes_its_new_folders_name`, `a_note_nobody_wrote_in_goes_with_its_subject_at_once`, `without_git_written_work_outlives_its_subject`, `written_work_waits_until_the_deletion_is_committed`, `committed_written_work_goes_once_the_deletion_is_committed`, `a_note_git_cannot_bring_back_stays`, `an_explained_crate_note_follows_its_crate_to_a_new_name`, `a_crate_note_its_owner_edited_follows_the_renamed_crate`, `a_crate_note_follows_the_files_git_saw_move`, `a_renamed_crate_whose_name_is_taken_is_told_apart_by_its_folder`, `the_note_of_a_removed_crate_does_not_go_to_a_new_one`, `a_manifest_of_several_packages_tells_no_rename`, `a_note_whose_code_is_gone_waits_for_no_agent`, `an_explained_startup_flow_follows_the_renamed_program`, `the_startup_flow_of_a_removed_program_does_not_go_to_a_new_one`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/retire.rs` — 22 tests: `hand_written_notes_about_deleted_code_wait_in_one_retire_proposal`, `a_note_about_a_placeholder_in_a_folder_that_is_gone_waits_to_be_retired`, `a_placeholder_whose_folder_deletion_is_not_committed_waits`, `a_note_whose_links_all_lead_nowhere_waits_to_be_retired`, `notes_with_a_live_link_or_no_judgeable_link_stay_unjudged`, `a_hand_written_note_follows_a_file_that_moved`, `an_approval_that_deletes_nothing_says_so_and_waits_on`, `approving_a_retire_proposal_deletes_all_but_the_notes_left_out`, `approving_what_waits_decides_a_sync_an_agent_and_a_retire_proposal`, `a_batch_decision_by_a_reviewer_records_who_decided`, `rejecting_a_retire_proposal_keeps_every_note_as_history`, `a_note_changed_after_the_proposal_is_not_deleted_by_it`, `a_file_that_comes_back_takes_its_note_out_of_the_proposal`, `the_home_note_reaches_every_folder_of_hand_written_notes`, `a_wiki_synced_in_a_linked_worktree_keeps_the_name_of_its_repository`, `a_repository_without_code_gets_a_home_note_that_names_no_crates`, `a_proposal_that_waits_for_a_note_of_something_gone_cannot_be_approved`, `links_to_retired_notes_become_plain_words_and_their_attachments_go`, `a_dead_link_of_the_agents_is_mended_in_a_note_whose_facts_did_not_change`, `a_sync_unlinks_what_it_removes_in_the_notes_of_their_owner`, `folders_a_run_leaves_empty_are_removed`, `duplicate_names_in_an_existing_vault_do_not_abort`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/test_suites.rs` — 16 tests: `a_crate_with_no_tests_of_its_own_says_how_near_the_tests_of_others_are`, `a_listed_file_of_examples_that_leaves_the_list_no_longer_makes_the_note_behind`, `an_own_source_in_a_folder_named_testing_stays_a_reason_for_behind`, `the_testing_note_tells_how_to_run_the_tests_and_what_they_miss`, `a_python_package_with_a_tests_folder_has_one_suite`, `a_suite_note_lists_at_most_the_listed_file_cap_of_files`, `a_suite_note_at_the_listed_file_cap_has_no_more_line`, `go_tests_beside_the_code_get_a_suite_note`, `line_ends_change_no_test_fact`, `a_second_sync_of_a_tested_repository_writes_nothing`, `a_test_target_split_into_module_files_keeps_its_suite_note`, `an_explained_note_the_plan_drops_waits_in_a_retire_proposal`, `a_suite_takes_the_new_name_of_its_renamed_package`, `a_suite_an_older_sync_left_with_the_old_package_name_is_named_anew`, `a_suite_keeps_its_name_when_the_new_one_is_taken`, `a_suite_keeps_its_name_while_the_package_in_it_exists`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/explained.rs` — 14 tests: `a_module_note_explains_before_it_lists`, `an_integration_note_says_what_is_taken_and_at_which_version`, `rules_draw_no_picture_and_remove_the_ones_they_drew_before`, `every_explainable_note_splits_and_joins_to_itself`, `a_run_counts_the_notes_no_agent_has_explained`, `a_code_change_refreshes_the_facts_and_keeps_the_explanation`, `a_change_the_rules_do_not_show_still_marks_the_explanation_behind`, `a_new_way_of_writing_the_facts_keeps_the_explanation`, `an_explained_note_that_is_deleted_is_written_by_rules_again`, `an_explained_note_changed_by_hand_gets_a_proposal_with_the_explanation`, `an_input_change_the_note_does_not_show_queues_no_proposal`, `a_link_of_the_agents_to_a_note_that_is_gone_becomes_plain_words`, `text_of_a_section_the_kind_lost_moves_and_its_picture_goes`, `an_explained_note_keeps_its_place_when_the_ranking_would_drop_it`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/testing_notes.rs` — 13 tests: `the_build_and_test_note_keeps_its_text`, `a_workspace_of_one_package_is_counted_in_the_singular`, `a_folder_of_tests_gets_a_suite_note_beside_its_unit`, `a_code_note_names_the_file_its_tests_are_in`, `a_code_note_lists_the_tests_that_reach_it`, `what_the_tests_protect_goes_with_the_tests`, `a_change_to_a_listed_test_file_puts_the_explanation_behind`, `a_source_gone_from_an_untested_note_still_puts_its_explanation_behind`, `a_source_file_gone_from_an_untested_crate_note_puts_its_explanation_behind`, `a_test_file_the_note_stops_listing_leaves_what_its_explanation_is_written_from`, `a_test_file_that_becomes_listed_puts_a_written_tests_section_behind`, `a_test_file_that_becomes_listed_leaves_an_explanation_without_the_tests_section_incomplete`, `suite_notes_and_the_testing_note_wait_as_never_explained`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/js_python_units.rs` — 9 tests: `a_react_project_links_its_modules_through_the_aliases_of_its_tsconfig`, `a_pnpm_workspace_has_a_unit_for_each_package_and_pnpm_commands`, `the_installed_description_of_a_package_reads_through_node_modules`, `yarn_and_bun_projects_print_their_commands_and_locked_versions`, `a_python_src_layout_without_init_files_is_one_unit_whose_imports_resolve`, `an_explained_python_module_survives_the_change_of_its_module_path`, `notes_follow_their_unit_when_the_unit_changes_its_folder`, `every_note_names_the_runner_that_runs_the_python_tests`, `a_package_counts_its_modules_without_its_test_files`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/unmapped.rs` — 7 tests: `a_swift_axaml_repository_is_mapped_at_file_level`, `a_flat_repository_with_two_unmapped_languages_has_one_unit`, `a_mixed_repository_keeps_its_rust_notes_and_gains_file_level_ones`, `a_few_stray_files_next_to_mapped_code_get_no_notes`, `small_folders_roll_up_into_the_note_of_their_parent`, `an_explained_folder_note_keeps_its_place_when_the_ranking_would_drop_it`, `a_repository_of_documents_alone_keeps_the_old_sentence`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/languages_a.rs` — 6 tests: `a_python_package_gets_a_full_vault`, `a_typescript_package_gets_a_full_vault`, `a_mixed_repository_documents_every_language`, `a_java_module_gets_a_full_vault`, `a_kotlin_module_gets_a_full_vault`, `a_module_of_java_and_kotlin_is_one_unit`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/languages_b.rs` — 6 tests: `a_csharp_solution_gets_a_full_vault`, `csharp_notes_of_a_repository_with_a_global_namespace_file_name_it_by_its_folder`, `a_go_module_gets_a_full_vault`, `a_go_workspace_has_a_flow_between_its_modules`, `a_c_project_gets_a_full_vault`, `a_cpp_project_gets_a_full_vault`. Run: `cargo test -p cl-wiki --test pipeline`.
- `crates/cl-wiki/tests/pipeline/links.rs` — 6 tests: `an_equal_method_name_alone_makes_no_user`, `a_test_is_no_user_of_the_code_it_tests`, `the_home_note_counts_source_files_and_names_no_flow_that_is_not_there`, `the_home_note_leaves_out_the_flows_of_the_tools`, `a_hand_note_with_the_name_of_a_crate_never_stops_a_sync`, `a_hand_note_beside_a_map_stands_for_the_crate_of_its_name`. Run: `cargo test -p cl-wiki --test pipeline`.

## Protects

- [[Actions Module]]
- [[Adopt Module]]
- [[Analyze Module]]
- [[Backstage Module]]
- [[C Module]]
- [[C Module (resolve)]]
- [[Cdeps Module]]
- [[Cfamily Module]]
- [[Ci Module (render)]]
- [[Cmake]]
- [[Cmake Module]]
- [[Commands Module]]
- [[Community Module]]
- [[Comp]]
- [[Comp Module]]
- [[Confidence]]
- [[Counts]]
- [[CPlan]]
- [[Csharp Module]]
- [[Discover Module]]
- and 77 more

## Gotchas

- The tests are slow compared with unit tests, because each runs a full scan and generation, and `run_settled` runs it twice. One workflow test writes 5,000 scripts and allows two minutes.
- Many tests assert on exact note text, so a change in the wording of a rendered section fails many at once even if the behaviour is right. Notes name the product CodeLore in text such as "CodeLore could not read this file".
- The tests that involve deletions, moves and retire proposals need `git` on the path and depend on its behaviour about committed and uncommitted removals.
- A failure in a shared fixture, such as a changed sample file, can break unrelated tests, since many share the same fixture.
- The workflow tests write fixture workflow files into the temporary folder only. Nothing runs them, so a test never shows that a workflow works on a real runner.

## See also

- [[_index]]
- [[cl-wiki]]
- [[Testing]]
