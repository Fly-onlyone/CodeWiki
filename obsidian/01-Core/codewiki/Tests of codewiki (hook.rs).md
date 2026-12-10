---
tags: [core, codewiki, test-suite]
---

# Tests of codewiki (hook.rs)

> Tests of the `codewiki` crate in `crates/codewiki/tests/hook.rs`: 63 tests.

## Source

- `crates/codewiki/tests/hook.rs` — test file

## Tests

- `crates/codewiki/tests/hook.rs` — 63 tests: `briefs_an_agent_in_a_repository_without_a_wiki`, `briefs_from_a_subfolder_of_a_repository_with_a_wiki`, `never_fails_and_prints_nothing_on_an_error`, `a_listed_project_gets_no_briefing`, `a_listed_parent_silences_a_subfolder`, `a_listed_vault_root_silences_the_hook`, `a_project_that_holds_a_listed_folder_gets_no_briefing`, `a_vault_root_that_holds_a_listed_folder_silences_the_hook`, `a_broken_list_silences_the_hook`, `an_unlisted_project_still_gets_its_briefing`, `a_fresh_claude_code_session_is_ordered_to_launch_the_agent`, `a_fresh_codex_session_is_ordered_to_use_the_skill`, `other_sessions_get_the_facts`, `the_switch_off_gives_the_facts`, `a_linked_worktree_gets_the_facts`, `a_worktree_inside_the_checkout_with_no_vault_gets_the_facts`, `an_open_stdin_does_not_hold_the_session`, `the_end_of_a_turn_orders_one_sync_for_each_commit`, `the_end_of_a_turn_orders_nothing_for_what_a_sync_would_not_read`, `the_end_of_a_turn_is_silent_whenever_an_order_must_not_be_given`, `the_end_of_a_turn_never_orders_a_first_wiki`, `an_order_at_the_start_of_a_session_is_not_repeated_at_the_end_of_a_turn`, `a_file_in_another_project_with_a_wiki_briefs_once`, `a_session_with_no_wiki_of_its_own_is_told_too`, `a_file_in_the_sessions_own_project_is_silent`, `a_folder_without_a_wiki_is_silent`, `a_kept_folder_is_silent`, `a_subagent_is_briefed_apart_from_the_main_agent`, `a_shell_tool_with_no_path_works_where_it_runs`, `input_that_is_no_tool_call_is_silent`, `a_linked_worktree_of_another_project_is_silent`, `a_session_in_a_linked_worktree_is_not_told_about_its_main_checkout`, `a_vault_with_no_notes_is_no_wiki`, `the_text_for_another_project_holds_no_order_to_sync_or_write`, `a_write_with_a_long_text_is_briefed_and_one_beyond_the_cap_is_silent`, `a_path_on_another_machine_is_never_looked_up`, `the_first_edit_of_a_file_speaks_and_the_next_is_silent`, `a_subagent_gets_its_own_card_for_the_same_file`, `a_file_with_no_note_is_kept_as_such_and_a_file_of_the_vault_is_not_read`, `a_project_without_a_wiki_gets_no_card_and_no_reminder_and_keeps_nothing` and 23 more. Run: `cargo test -p codewiki --test hook`.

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

## See also

- [[_index]]
- [[codewiki]]
- [[Testing]]
