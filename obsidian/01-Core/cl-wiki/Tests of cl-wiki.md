---
tags: [core, cl-wiki, test-suite]
---

# Tests of cl-wiki

> Tests of the `cl-wiki` crate in `crates/cl-wiki/tests`: 22 files, 119 tests.

## What it protects

These are the tests of the wiki engine, outside the large pipeline file that has a note of its own. They guard, in groups:

- The agents' queue: what waits and in which order, claims between agents, how a submission is woven into a note, which faults refuse it, and that a note its owner edited gets a proposal instead of a write. A submission whose record cannot be saved leaves the note and its record as they were. A command block is accepted in `Run it locally` of a workflow note, and a code block in `How it works` of the push-to-release guide is refused. A file with Windows line endings holds up no note.
- What a submit remembers about the files an explanation was written from: a section sent alone keeps what the others were written from, and a gone file clears when the writer names it in `read`.
- The test map: which test files reach which source files, in seven languages, the command that runs them, and the tests a change can break. Python runs through `unittest` only when every test is in a `TestCase` class, else through pytest. The map from a scan equals the map from the index.
- The briefing a session gets: the state of the wiki, when a sync is ordered, the line about waiting notes, and the order to review proposals.
- Git facts: history across moves and deletions, what is recoverable, and which commits put the wiki behind. Only a change a sync would read does. Reading a repository never takes the lock of git's index.
- Analysis: dead code, health scores, cycles, documentation drift, hotspots, blast radius, change risk, coverage import, contracts, decisions, refactoring hints and security findings.
- The agent documents the wiki writes into a repository.

## Source

- `crates/cl-wiki/tests/briefing.rs` — test file
- `crates/cl-wiki/tests/explanations/tests_section.rs` — test file
- `crates/cl-wiki/tests/testmap/js_py.rs` — test file
- `crates/cl-wiki/tests/explanations/submit.rs` — test file
- `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs` — test file
- `crates/cl-wiki/tests/git.rs` — test file
- `crates/cl-wiki/tests/health.rs` — test file
- `crates/cl-wiki/tests/gitintel.rs` — test file
- `crates/cl-wiki/tests/security.rs` — test file
- `crates/cl-wiki/tests/explanations/queue.rs` — test file

## How it works

Each file builds its own small fixture repository in a temporary folder, writes source files, often runs `git` to make history, then calls the engine function under test (a scan and generate, the queue, the brief, the submit, the test map, the briefing) and asserts on the result or on the notes written.

The explanation tests are one test binary made of `crates/cl-wiki/tests/explanations.rs` and four files it loads as modules. It holds the shared helpers: a two-crate fixture synced once, `entry`, and `submission`, which builds a submission from the brief as it is now. The tests work through the queue functions as an agent would. The test of a failed save replaces the registry file by a folder.

The briefing tests make repositories with a given number of proposals and read the text a session would get. The test map tests build one fixture per language and check both the map and the command text; `testmap.rs` holds the fixtures and loads the language files as modules. Run one file with its command in `Tests`, and one test by adding its name.

## Tests

- `crates/cl-wiki/tests/briefing.rs` — 16 tests: `reports_a_missing_wiki_then_its_state`, `the_waiting_line_names_the_notes_that_lack_the_section_about_their_tests`, `the_line_about_waiting_notes_goes_when_none_waits`, `a_wiki_behind_the_code_with_no_note_waiting_orders_a_sync`, `a_wiki_behind_the_code_with_notes_waiting_keeps_the_batch_order`, `the_end_of_a_turn_orders_nothing_without_a_wiki_or_a_commit`, `the_waiting_line_orders_a_batch_for_each_host`, `a_folder_without_git_is_not_called_stale`, `a_linked_worktree_is_told_from_the_main_checkout`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `the_proposals_line_orders_a_review_for_each_host`, `one_proposal_is_named_in_the_singular`, `no_review_is_ordered_when_nothing_waits`, `a_review_is_ordered_only_for_proposals_no_reviewer_held`, `off_orders_no_review_and_the_other_project_is_told_none`, `a_review_is_ordered_only_for_auto_review_in_a_fresh_plain_session`. Run: `cargo test -p cl-wiki --test briefing`.
- `crates/cl-wiki/tests/explanations/tests_section.rs` — 16 tests: `an_explained_tested_note_without_the_section_about_its_tests_waits_as_incomplete`, `no_count_of_incomplete_notes_is_written_when_there_is_none`, `a_hand_edited_incomplete_note_does_not_wait`, `behind_comes_first_then_never_explained_then_incomplete`, `a_brief_gives_the_section_about_tests_only_for_a_tested_note`, `the_section_about_tests_is_refused_for_a_note_no_test_reaches`, `the_section_about_tests_alone_completes_an_incomplete_note`, `a_file_that_is_gone_is_said_so_and_naming_it_in_read_clears_the_note`, `the_answer_names_changed_and_gone_files_and_tells_the_writer_to_get_the_brief`, `an_over_limit_source_of_the_note_that_is_gone_turns_a_submit_back_to_a_sync`, `a_tests_section_the_note_lost_does_not_keep_the_carried_files`, `more_carried_files_than_a_submit_can_name_are_cleared_by_sending_every_section`, `a_section_sent_alone_keeps_what_the_other_sections_were_written_from`, `a_partial_submit_that_leaves_the_note_behind_says_so_and_the_queue_agrees`, `a_submission_that_writes_every_recorded_section_again_replaces_what_it_was_written_from`, `a_note_behind_the_code_that_lacks_the_section_about_tests_waits_as_behind`. Run: `cargo test -p cl-wiki --test explanations`.
- `crates/cl-wiki/tests/testmap/js_py.rs` — 12 tests: `maps_python_tests_and_the_pytest_command_that_runs_them`, `a_python_project_without_pytest_runs_unittest_by_module_name`, `tests_that_unittest_cannot_run_get_pytest_though_no_file_names_it`, `many_unittest_files_are_named_and_never_left_to_discovery`, `many_python_tests_run_by_file_and_then_whole`, `a_python_project_below_the_root_is_entered_first`, `maps_pnpm_workspace_tests_and_the_commands_that_run_them`, `each_manager_runs_a_test_file_its_own_way`, `node_test_runs_the_file_and_an_e2e_spec_only_follows_its_imports`, `many_js_test_files_run_whole`, `the_map_from_the_scan_is_the_map_from_the_index`, `a_test_file_carries_no_suite_note_in_its_json`. Run: `cargo test -p cl-wiki --test testmap`.
- `crates/cl-wiki/tests/explanations/submit.rs` — 9 tests: `a_submission_is_woven_into_the_note_and_recorded`, `a_submission_whose_record_cannot_be_saved_leaves_the_note_as_it_was`, `a_note_that_is_behind_comes_first_and_is_cleared_by_writing_again`, `a_sync_counts_as_waiting_only_what_the_queue_lists`, `a_submission_with_faults_writes_nothing_and_names_each`, `a_command_block_in_run_it_locally_of_a_workflow_note_is_accepted`, `a_code_block_in_how_it_works_of_the_guide_from_push_to_release_is_refused`, `a_submission_against_an_older_note_or_older_facts_is_turned_back`, `a_sync_that_changes_no_fact_still_lets_the_note_be_written`. Run: `cargo test -p cl-wiki --test explanations`.
- `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs` — 7 tests: `a_file_with_crlf_line_endings_holds_up_no_note`, `an_explanation_recorded_from_raw_bytes_is_behind_only_when_they_change`, `a_sync_renews_a_raw_byte_hash_so_another_checkout_agrees`, `pictures_follow_the_sections_that_are_sent`, `the_diagram_of_a_flow_stays_above_the_agents_words`, `a_note_its_owner_edited_gets_a_proposal_and_is_not_written`, `a_fault_the_owner_wrote_is_not_held_against_the_agent`. Run: `cargo test -p cl-wiki --test explanations`.
- `crates/cl-wiki/tests/git.rs` — 7 tests: `history_keeps_deleted_paths_and_follows_moves_to_their_end`, `a_deletion_that_is_not_committed_is_still_at_head`, `only_a_tracked_and_unchanged_note_is_recoverable`, `a_repository_inside_a_bigger_checkout_reads_its_own_paths`, `without_git_nothing_is_known_and_nothing_is_recoverable`, `only_a_change_a_sync_would_read_puts_the_wiki_behind`, `reading_the_changes_never_takes_the_lock_of_the_index`. Run: `cargo test -p cl-wiki --test git`.
- `crates/cl-wiki/tests/health.rs` — 7 tests: `finds_dead_code_without_false_alarms`, `private_items_used_through_receivers_and_constants_are_alive`, `local_items_and_methods_sharing_a_name_are_not_likely_dead`, `a_cycle_is_two_sibling_files_not_a_module_and_its_parent`, `reports_documentation_drift_and_coverage`, `checks_only_the_agents_sections_of_an_explained_note`, `scores_file_health_with_reasons`. Run: `cargo test -p cl-wiki --test health`.
- `crates/cl-wiki/tests/gitintel.rs` — 5 tests: `mines_history_and_ranks_hotspots`, `blast_radius_follows_dependents`, `file_risk_explains_itself`, `change_risk_flags_forgotten_partners_and_reads_the_working_tree`, `works_without_git_history`. Run: `cargo test -p cl-wiki --test gitintel`.
- `crates/cl-wiki/tests/security.rs` — 5 tests: `scans_source_files_and_skips_tests`, `check_reports_security_findings_as_rules`, `commands_built_from_interpolated_shell_strings`, `a_bare_command_is_the_process_one_only_where_imported`, `a_format_program_name_fires_only_when_its_first_word_is_filled_in`. Run: `cargo test -p cl-wiki --test security`.
- `crates/cl-wiki/tests/explanations/queue.rs` — 4 tests: `the_queue_lists_what_waits_and_counts_all_of_it`, `a_brief_says_which_sections_are_the_agents`, `claimed_notes_are_left_out_of_the_queue_and_counted`, `every_lists_all_waiting_notes_and_marks_the_claimed`. Run: `cargo test -p cl-wiki --test explanations`.
- `crates/cl-wiki/tests/testmap/csharp_go.rs` — 4 tests: `maps_csharp_tests_and_the_command_that_runs_them`, `lists_the_csharp_tests_a_change_can_break`, `maps_go_tests_and_the_command_that_runs_them`, `lists_the_go_tests_a_change_can_break`. Run: `cargo test -p cl-wiki --test testmap`.
- `crates/cl-wiki/tests/testmap/near.rs` — 4 tests: `the_nearest_test_files_are_the_ones_fewest_steps_away`, `unit_tests_in_a_file_of_their_own_are_near_when_no_other_test_file_is`, `a_file_many_tests_reach_through_a_barrel_names_eight_and_counts_all`, `check_notes_each_file_no_test_reaches`. Run: `cargo test -p cl-wiki --test testmap`.
- `crates/cl-wiki/tests/contracts.rs` — 3 tests: `finds_what_a_server_provides`, `finds_what_a_client_consumes`, `matches_the_client_to_the_server`. Run: `cargo test -p cl-wiki --test contracts`.
- `crates/cl-wiki/tests/coverage.rs` — 3 tests: `imports_lcov_and_ranks_gaps_by_what_depends_on_them`, `imports_cobertura_with_the_same_numbers`, `missing_and_malformed_reports_are_errors`. Run: `cargo test -p cl-wiki --test coverage`.
- `crates/cl-wiki/tests/decisions.rs` — 3 tests: `lists_decisions_from_adr_files_and_vault_notes`, `a_decision_goes_stale_when_its_code_changes_later`, `why_gathers_decisions_rationale_and_commits`. Run: `cargo test -p cl-wiki --test decisions`.
- `crates/cl-wiki/tests/testmap/c_cpp.rs` — 3 tests: `maps_cpp_tests_and_the_command_that_runs_them`, `lists_the_cpp_tests_a_change_can_break`, `many_cpp_tests_in_one_run_run_whole`. Run: `cargo test -p cl-wiki --test testmap`.
- `crates/cl-wiki/tests/agentdocs.rs` — 2 tests: `briefing_routes_agents_to_the_wiki`, `apply_writes_both_files_and_preserves_the_authors_text`. Run: `cargo test -p cl-wiki --test agentdocs`.
- `crates/cl-wiki/tests/refactor.rs` — 2 tests: `suggests_one_refactoring_per_problem_with_evidence_and_steps`, `a_healthy_repository_gets_no_suggestions`. Run: `cargo test -p cl-wiki --test refactor`.
- `crates/cl-wiki/tests/test_files.rs` — 2 tests: `unit_tests_apart_credit_their_module_and_run_with_it`, `test_files_and_build_scripts_are_no_dead_or_risky_code`. Run: `cargo test -p cl-wiki --test test_files`.
- `crates/cl-wiki/tests/testmap.rs` — 2 tests: `maps_tests_to_the_files_they_reach`, `lists_the_tests_a_change_can_break`. Run: `cargo test -p cl-wiki --test testmap`.
- `crates/cl-wiki/tests/testmap/jvm.rs` — 2 tests: `maps_jvm_tests_and_the_command_that_runs_them`, `lists_the_jvm_tests_a_change_can_break`. Run: `cargo test -p cl-wiki --test testmap`.
- `crates/cl-wiki/tests/reembed.rs` — 1 test: `an_index_that_was_never_built_is_not_opened`. Run: `cargo test -p cl-wiki --test reembed`.

## Protects

- [[Actions Module]]
- [[Adopt Module]]
- [[Agentdocs Module]]
- [[Analyze Module]]
- [[Auto Explain Module]]
- [[Briefing Module]]
- [[C Module]]
- [[C Module (resolve)]]
- [[C Module (testmap)]]
- [[Card Module]]
- [[Cfamily Module]]
- [[Ci Module]]
- [[Ci Module (render)]]
- [[Cmake]]
- [[Cmake Module]]
- [[Commands Module]]
- [[Community Module]]
- [[Comp]]
- [[Comp Module]]
- [[Confidence]]
- and 126 more

## Gotchas

- Most files need `git` on the path; the git and git intelligence tests also depend on how git reports history, so an old or unusual git can fail them.
- Fixtures are written as strings in the tests, so a change in what a scan reads makes many fail together.
- The test map tests check command text exactly, so a changed flag or quoting fails them even if the command still works.
- Coverage tests use sample report files, not a real run of a coverage tool.
- The tests build no real language toolchain: no test here runs the commands it expects.
- The explanation files share one fixture and run as one binary, so a change to the helpers or the fixture can fail all of them at once.
- The test of a failed save needs a file system that lets a folder be made where the registry file stood.
- The test of git's index lock moves a file's time into the future and then checks that plain `git status` does rewrite the index, so a git setup that never refreshes it fails the test.
- The test that decides when the wiki is behind writes `.codeloreignore`. The ignore file is part of what a sync reads, so a change to it counts as a change.

## See also

- [[_index]]
- [[cl-wiki]]
- [[Testing]]
