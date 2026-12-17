---
tags: [core, codewiki, test-suite]
---

# Tests of codewiki (hook.rs)

> Tests of the `codewiki` crate in `crates/codewiki/tests/hook.rs` and the files it holds as modules: 5 files, 63 tests.

## What it protects

These are end to end tests of the `codewiki hook` commands, run as the real binary the way Claude Code and Codex run it. They guard four promises.

- A hook never fails and never breaks a session. Bad arguments, a broken manifest, a broken list of closed folders, a stdin that stays open or holds bad JSON all end in exit code 0, and in silence where silence is right.
- A folder closed to coding agents, a parent of one, or a folder that holds one gets no output.
- The briefing and the end-of-turn order follow the rules: a fresh session is ordered to launch the note writer (or use the skill on Codex), other sessions get plain facts, linked worktrees never get an order, and an order to sync comes once for each commit and only for changes a sync would read.
- The tool-use hook gives a card (the wiki's note about a file) once for each file, agent and session, caps the cards per call, stays silent for other projects, kept folders and files with no note, and never calls a backend that belongs to another machine.

The tests do not check the exact wording of every briefing, nor the hook on a real agent host.

## Source

- `crates/codewiki/tests/hook.rs` — test file
- `crates/codewiki/tests/hook/cards.rs` — test file
- `crates/codewiki/tests/hook/other_project.rs` — test file
- `crates/codewiki/tests/hook/worktree_backend.rs` — test file
- `crates/codewiki/tests/hook/turn_end.rs` — test file

## How it works

`crates/codewiki/tests/hook.rs` holds the helpers and includes the four other files as modules. Each test makes its own temporary project folder and its own data folder, and passes the data folder in `CODEWIKI_DATA_DIR`. The developer's real settings and closed-folder list are never read. `bin()` removes `CODEWIKI_URL`, `CODEWIKI_TOKEN` and `CODEWIKI_HOOK_BACKEND_MS`, and the helpers remove `CLAUDE_PROJECT_DIR`, so the machine's environment cannot leak in.

Three kinds of project are built. `project_with_wiki` runs `codewiki init` on a tiny crate. `project_in_git` also commits, syncs and commits again, so the wiki is current. `hand_made` writes notes and a `notes.jsonl` by hand, with no scan, which is fast and exact for card tests. Helpers like `hook_with_stdin`, `tool_use` and `hook_run` pipe a host's JSON into the hook and return what it printed. `stand_in_backend` is a small TCP server on a local port that answers health, project list and file context, or accepts connections and never answers.

`card_with` is the helper for tests that need a backend's answer. It sets the hook's wait for the backend to ten seconds (`BACKEND_WAIT`), so a busy machine cannot make the stand-in miss the default 300 ms. A stand-in that answers does so in a few milliseconds, and one that fails ends the wait at once, so the long wait costs nothing. The test of a backend that does not answer keeps the default wait, because it measures that cost.

To run one test alone, pass its name: `cargo test -p codewiki --test hook <name>`.

## Tests

- `crates/codewiki/tests/hook.rs` — 17 tests: `briefs_an_agent_in_a_repository_without_a_wiki`, `briefs_from_a_subfolder_of_a_repository_with_a_wiki`, `never_fails_and_prints_nothing_on_an_error`, `a_listed_project_gets_no_briefing`, `a_listed_parent_silences_a_subfolder`, `a_listed_vault_root_silences_the_hook`, `a_project_that_holds_a_listed_folder_gets_no_briefing`, `a_vault_root_that_holds_a_listed_folder_silences_the_hook`, `a_broken_list_silences_the_hook`, `an_unlisted_project_still_gets_its_briefing`, `a_fresh_claude_code_session_is_ordered_to_launch_the_agent`, `a_fresh_codex_session_is_ordered_to_use_the_skill`, `other_sessions_get_the_facts`, `the_switch_off_gives_the_facts`, `a_linked_worktree_gets_the_facts`, `a_worktree_inside_the_checkout_with_no_vault_gets_the_facts`, `an_open_stdin_does_not_hold_the_session`. Run: `cargo test -p codewiki --test hook`.
- `crates/codewiki/tests/hook/cards.rs` — 17 tests: `the_first_edit_of_a_file_speaks_and_the_next_is_silent`, `a_subagent_gets_its_own_card_for_the_same_file`, `a_file_with_no_note_is_kept_as_such_and_a_file_of_the_vault_is_not_read`, `a_project_without_a_wiki_gets_no_card_and_no_reminder_and_keeps_nothing`, `a_search_outside_the_sessions_project_gets_no_reminder`, `at_most_three_cards_in_one_call_and_the_rest_wait_for_their_next_edit`, `after_fifteen_cards_an_agent_gets_one_line_for_each_new_file`, `a_note_older_than_its_file_says_so_and_still_gives_what_it_has`, `the_other_notes_that_cite_the_file_are_named_and_the_smallest_note_speaks`, `a_note_with_generated_facts_only_still_gives_what_it_has`, `a_codex_patch_gets_the_cards_of_its_files_read_against_its_cwd`, `the_first_search_of_an_agent_gets_the_reminder_once_on_both_hosts`, `the_switch_off_silences_cards_and_reminders_but_not_the_other_project`, `a_kept_folder_and_input_without_a_session_get_no_card`, `a_state_that_cannot_be_kept_says_nothing`, `a_log_that_cannot_be_written_does_not_change_the_answer`, `the_log_has_numbers_and_no_text_and_the_stats_command_totals_it`. Run: `cargo test -p codewiki --test hook`.
- `crates/codewiki/tests/hook/other_project.rs` — 14 tests: `a_file_in_another_project_with_a_wiki_briefs_once`, `a_session_with_no_wiki_of_its_own_is_told_too`, `a_file_in_the_sessions_own_project_is_silent`, `a_folder_without_a_wiki_is_silent`, `a_kept_folder_is_silent`, `a_subagent_is_briefed_apart_from_the_main_agent`, `a_shell_tool_with_no_path_works_where_it_runs`, `input_that_is_no_tool_call_is_silent`, `a_linked_worktree_of_another_project_is_silent`, `a_session_in_a_linked_worktree_is_not_told_about_its_main_checkout`, `a_vault_with_no_notes_is_no_wiki`, `the_text_for_another_project_holds_no_order_to_sync_or_write`, `a_write_with_a_long_text_is_briefed_and_one_beyond_the_cap_is_silent`, `a_path_on_another_machine_is_never_looked_up`. Run: `cargo test -p codewiki --test hook`.
- `crates/codewiki/tests/hook/worktree_backend.rs` — 10 tests: `a_file_in_a_linked_worktree_gets_its_card_from_the_worktrees_own_vault`, `a_worktree_nested_in_the_checkout_gets_its_own_cards_and_leaves_the_checkout_unsearched`, `a_backend_that_runs_adds_who_imports_the_file`, `a_backend_that_does_not_answer_costs_its_budget_and_the_card_still_comes`, `no_backend_gives_the_note_part_and_starts_none`, `a_backend_named_on_this_machine_is_asked_and_one_on_another_is_never_called`, `a_saved_backend_on_another_machine_is_never_called`, `a_saved_backend_on_this_machine_is_asked`, `codex_finds_the_sessions_project_in_its_input`, `parallel_edits_of_one_agent_keep_every_card_they_give`. Run: `cargo test -p codewiki --test hook`.
- `crates/codewiki/tests/hook/turn_end.rs` — 5 tests: `the_end_of_a_turn_orders_one_sync_for_each_commit`, `the_end_of_a_turn_orders_nothing_for_what_a_sync_would_not_read`, `the_end_of_a_turn_is_silent_whenever_an_order_must_not_be_given`, `the_end_of_a_turn_never_orders_a_first_wiki`, `an_order_at_the_start_of_a_session_is_not_repeated_at_the_end_of_a_turn`. Run: `cargo test -p codewiki --test hook`.

## Protects

- [[Actions Module]]
- [[Commands Module]]
- [[Discover Module]]
- [[Hash Module]]
- [[Job]]
- [[Key]]
- [[Label]]
- [[Platform Module]]
- [[Pm Module]]
- [[Resolved]]
- [[Secret Module]]
- [[Settings]]
- [[Settings Module (cw-core)]]
- [[Trigger]]
- [[Unit]]
- [[Units]]
- [[Units Module]]
- [[Workflow]]
- [[Workflows Module]]

## Gotchas

- Git must be installed. Many tests make repositories, commits and linked worktrees, with a fixed author.
- Some tests wait on purpose: `assert_no_backend_started` sleeps a second, and the open-stdin test allows 30 seconds, because the hook gives stdin one second and a loaded machine builds slowly.
- `warm_up` runs the binary once before timed tests, since the first run of a fresh build can be slow.
- The default wait for the backend is 300 ms and a loaded machine can miss it. Tests that check the importers therefore go through `card_with`, which sets `CODEWIKI_HOOK_BACKEND_MS`, and run once. Do not run the binary directly in such a test without that variable, or the test depends on the machine's load again.
- The test that a silent backend costs only its budget compares the hook's own clock in its log with a run with no backend, so starting the program does not count.
- The address `ANOTHER_MACHINE` is in a range kept for documentation; nothing answers there, so a test that wrongly calls it would wait out the long wait instead of failing cleanly.
- Tests that read the hook's log file or the kept-session files depend on exact file names in the data folder, so renaming those files breaks them.

## See also

- [[_index]]
- [[codewiki]]
- [[Testing]]
