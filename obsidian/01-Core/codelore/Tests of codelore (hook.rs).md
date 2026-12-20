---
tags: [core, codelore, test-suite]
---

# Tests of codelore (hook.rs)

> Tests of the `codelore` crate in `crates/codelore/tests/hook.rs` and the files it holds as modules: 5 files, 66 tests.

## What it protects

These tests run the real `codelore hook` command the way Claude Code and Codex run it, and hold the promises a hook makes to an agent:

- **It never fails.** Bad arguments, broken JSON, a broken manifest, an unreadable list or state folder: the exit status is success and nothing is printed.
- **The session briefing** is facts or an order, by case. A fresh Claude Code session is told to launch `codelore:note-writer`, a Codex session to use the `write-notes` skill, and a session of the old plugin gets the old names plus a one-line notice of the rename. Resumed, compacted, forked and plan-mode sessions, the auto-explain switch off, and linked worktrees get the facts only.
- **Folders closed to agents** (`agents-off.json`) get no briefing, card or order, also through a parent, a child or a broken list.
- **Cards before an edit:** the first edit of a file quotes its note once per agent and session, at most 2000 characters and three cards in a call, then one line each after fifteen. The first search gets a reminder of the search tools once.
- **Other projects:** a file in another project with a wiki gets a facts-only briefing once, never an order. A path on another machine is never looked up.
- **End of a turn:** one sync order for each commit of code, never twice, never for ignored files, uncommitted changes or a first wiki.
- **The backend** is asked for importers within a short budget, is never started by a hook, and a backend on another machine is never called.
- **The log** holds numbers and no text.

## Source

- `crates/codelore/tests/hook.rs` — test file
- `crates/codelore/tests/hook/cards.rs` — test file
- `crates/codelore/tests/hook/other_project.rs` — test file
- `crates/codelore/tests/hook/worktree_backend.rs` — test file
- `crates/codelore/tests/hook/turn_end.rs` — test file

## How it works

The helpers live in `crates/codelore/tests/hook.rs`; the four modules in `crates/codelore/tests/hook/` use them through `use super::*`.

`bin()` builds the binary's command with every CodeLore variable removed from the environment (`remove_own_in`, with a scratch roots folder), so the machine's settings never leak in. Each test gets its own temporary data folder through `CODELORE_DATA_DIR`. `hook_run` writes the JSON input to a temporary file and gives that file to the hook as standard input, then requires success and an empty standard error. A file is used and not a pipe because the hook gives its input one second from its own start, and a pipe write delayed on a loaded machine could miss it.

Projects are made two ways: `project_with_wiki` runs `codelore init` on a tiny crate, and `hand_made(n)` writes `n` notes and a `notes.jsonl` by hand, so card text is known exactly. `project_in_git` also commits and syncs, for the turn-end tests.

The backend is a stand-in: `stand_in_backend` is a thread on a local port that answers the health check, the project list and the file context, or accepts connections and never answers. `backend.json` or `remote.json` in the data folder names it.

Run one test with `cargo test -p codelore --test hook <name>`.

## Tests

- `crates/codelore/tests/hook.rs` — 19 tests: `briefs_an_agent_in_a_repository_without_a_wiki`, `briefs_from_a_subfolder_of_a_repository_with_a_wiki`, `never_fails_and_prints_nothing_on_an_error`, `a_listed_project_gets_no_briefing`, `a_listed_parent_silences_a_subfolder`, `a_listed_vault_root_silences_the_hook`, `a_project_that_holds_a_listed_folder_gets_no_briefing`, `a_vault_root_that_holds_a_listed_folder_silences_the_hook`, `a_broken_list_silences_the_hook`, `an_unlisted_project_still_gets_its_briefing`, `a_fresh_claude_code_session_is_ordered_to_launch_the_agent`, `a_session_of_the_old_plugin_is_ordered_to_launch_its_agent`, `a_fresh_codex_session_is_ordered_to_use_the_skill`, `a_session_started_through_the_old_name_is_told_of_the_renamed_plugin`, `other_sessions_get_the_facts`, `the_switch_off_gives_the_facts`, `a_linked_worktree_gets_the_facts`, `a_worktree_inside_the_checkout_with_no_vault_gets_the_facts`, `an_open_stdin_does_not_hold_the_session`. Run: `cargo test -p codelore --test hook`.
- `crates/codelore/tests/hook/cards.rs` — 18 tests: `the_first_edit_of_a_file_speaks_and_the_next_is_silent`, `a_subagent_gets_its_own_card_for_the_same_file`, `a_file_with_no_note_is_kept_as_such_and_a_file_of_the_vault_is_not_read`, `a_project_without_a_wiki_gets_no_card_and_no_reminder_and_keeps_nothing`, `a_search_outside_the_sessions_project_gets_no_reminder`, `at_most_three_cards_in_one_call_and_the_rest_wait_for_their_next_edit`, `after_fifteen_cards_an_agent_gets_one_line_for_each_new_file`, `a_note_older_than_its_file_says_so_and_still_gives_what_it_has`, `the_other_notes_that_cite_the_file_are_named_and_the_smallest_note_speaks`, `a_note_with_generated_facts_only_still_gives_what_it_has`, `a_codex_patch_gets_the_cards_of_its_files_read_against_its_cwd`, `the_first_search_of_an_agent_gets_the_reminder_once_on_both_hosts`, `the_reminder_names_the_old_plugins_tools_when_the_old_plugin_runs_the_hook`, `the_switch_off_silences_cards_and_reminders_but_not_the_other_project`, `a_kept_folder_and_input_without_a_session_get_no_card`, `a_state_that_cannot_be_kept_says_nothing`, `a_log_that_cannot_be_written_does_not_change_the_answer`, `the_log_has_numbers_and_no_text_and_the_stats_command_totals_it`. Run: `cargo test -p codelore --test hook`.
- `crates/codelore/tests/hook/other_project.rs` — 14 tests: `a_file_in_another_project_with_a_wiki_briefs_once`, `a_session_with_no_wiki_of_its_own_is_told_too`, `a_file_in_the_sessions_own_project_is_silent`, `a_folder_without_a_wiki_is_silent`, `a_kept_folder_is_silent`, `a_subagent_is_briefed_apart_from_the_main_agent`, `a_shell_tool_with_no_path_works_where_it_runs`, `input_that_is_no_tool_call_is_silent`, `a_linked_worktree_of_another_project_is_silent`, `a_session_in_a_linked_worktree_is_not_told_about_its_main_checkout`, `a_vault_with_no_notes_is_no_wiki`, `the_text_for_another_project_holds_no_order_to_sync_or_write`, `a_write_with_a_long_text_is_briefed_and_one_beyond_the_cap_is_silent`, `a_path_on_another_machine_is_never_looked_up`. Run: `cargo test -p codelore --test hook`.
- `crates/codelore/tests/hook/worktree_backend.rs` — 10 tests: `a_file_in_a_linked_worktree_gets_its_card_from_the_worktrees_own_vault`, `a_worktree_nested_in_the_checkout_gets_its_own_cards_and_leaves_the_checkout_unsearched`, `a_backend_that_runs_adds_who_imports_the_file`, `a_backend_that_does_not_answer_costs_its_budget_and_the_card_still_comes`, `no_backend_gives_the_note_part_and_starts_none`, `a_backend_named_on_this_machine_is_asked_and_one_on_another_is_never_called`, `a_saved_backend_on_another_machine_is_never_called`, `a_saved_backend_on_this_machine_is_asked`, `codex_finds_the_sessions_project_in_its_input`, `parallel_edits_of_one_agent_keep_every_card_they_give`. Run: `cargo test -p codelore --test hook`.
- `crates/codelore/tests/hook/turn_end.rs` — 5 tests: `the_end_of_a_turn_orders_one_sync_for_each_commit`, `the_end_of_a_turn_orders_nothing_for_what_a_sync_would_not_read`, `the_end_of_a_turn_is_silent_whenever_an_order_must_not_be_given`, `the_end_of_a_turn_never_orders_a_first_wiki`, `an_order_at_the_start_of_a_session_is_not_repeated_at_the_end_of_a_turn`. Run: `cargo test -p codelore --test hook`.

## Protects

- [[Actions Module]]
- [[Commands Module]]
- [[Discover Module]]
- [[Env Module]]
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

- Tests that check the backend's answer set `CODELORE_HOOK_BACKEND_MS` to 10 seconds. The default wait of 300 ms is missed on a busy machine and the card then comes without the importers.
- The timing tests compare the hook's own logged milliseconds, not the process time, because starting the program can take seconds on a loaded machine. `warm_up` runs the binary once first.
- The bounds are loose on purpose: the unreachable-host test allows 15 seconds, and the open-stdin test allows 30 seconds, so a failure there means a hang or a real lookup, not a slow machine.
- `assert_no_backend_started` sleeps a second, so a few tests are slow.
- Worktree tests call `git` and need it installed.
- `a_saved_backend_on_this_machine_is_asked` runs on Windows only, because it stores the token with DPAPI.
- The stand-in listens on IPv4 only, so a test must not name `localhost`.
- The test of a very long write feeds the hook through a real pipe from a writer thread, on purpose, to check that the hook reads the input to its end.

## See also

- [[_index]]
- [[codelore]]
- [[Testing]]
