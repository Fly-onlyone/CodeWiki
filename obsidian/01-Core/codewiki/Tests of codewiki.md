---
tags: [core, codewiki, test-suite]
---

# Tests of codewiki

> Tests of the `codewiki` crate in `crates/codewiki/tests`: 6 files, 37 tests.

## What it protects

These tests guard the `codewiki` command line program and the plugin files that ship beside it. Four files run the real binary as a child process: the agents tests check the list of folders where agents are switched off, the proposals tests check that an update queues a proposal and that approve, reject and approve-everything apply or drop it (a retire proposal deletes its notes except those kept), the tests command test checks that the suite note travels with the test commands, and the no-engine test checks that the workspace holds no model engine. The session hooks have their own suite, [[Tests of codewiki (hook.rs)]]: what they print, and when they print nothing.

The plugin tests are different: they read the files in `plugins/` and check them against each other and against the code. A manifest, a hook file, a skill or an agent text cannot drift from the tools, limits and answers it names. This covers the write-notes skills of both plugins, including their part about the notes on tests, the part about CI notes, and the rule for a note that is behind because a file it was written from changed. These parts must read the same in both plugins. It also covers the Claude plugin's README, which must name the CI sections, the pictures reference, whose limits must match the picture library, and the review policy and the refusal texts, which must match the bridge.

Most of the weight is on one promise: a hook never fails a session and stays silent when it must.

What they leave open: they compare words. A skill that holds every required sentence can still be wrong about something no test names, and no test runs an agent against the plugin.

## Source

- `crates/codewiki/tests/plugins.rs` — test file
- `crates/codewiki/tests/agents.rs` — test file
- `crates/codewiki/tests/proposals_cli.rs` — test file
- `crates/codewiki/tests/tests_command.rs` — test file
- `crates/codewiki/tests/no_engine.rs` — test file
- `crates/codewiki/tests/search_command.rs` — test file

## How it works

The hook and agents tests start the binary Cargo builds for the test (`CARGO_BIN_EXE_codewiki`). Each test makes a temporary project folder and a temporary data folder, and points the program at the data folder with `CODEWIKI_DATA_DIR`. Where a wiki is needed, a helper such as `project_with_wiki` runs the program's own init command first. Some tests make a git repository or a linked worktree with a small `git` helper, and feed a hook its JSON input on standard input through `hook_with_stdin`.

The plugin tests need no process. They find the repository root, read manifests, hook files, skills and the agent text from `plugins/claude-code` and `plugins/codex`, and compare them. A skill is checked by looking for exact sentences, for the tool and argument names the bridge in `crates/codewiki-mcp/src/main.rs` really has, and for the limits that the library crates export, such as the section word cap, the queue size and the claim period. They link the library crates for this, so a renamed constant breaks the build of the test, not only its result. The match on a note kind has no catch-all arm: a new kind does not compile until it is sorted in.

To run one test alone, add its name to the command, for example `cargo test -p codewiki --test hook <name>`.

## Tests

- `crates/codewiki/tests/plugins.rs` — 19 tests: `plugin_versions_follow_the_workspace`, `both_plugins_start_the_same_server_and_hook`, `every_hook_of_the_plugins_has_a_short_timeout`, `the_sync_order_follows_what_a_sync_answers`, `codex_manifest_points_at_files_that_exist`, `every_marketplace_lists_a_plugin_that_exists`, `repository_marketplace_checks_out_only_the_plugin`, `codex_skills_are_named_after_their_folders`, `note_style_skill_follows_the_lint`, `claude_skills_are_named_after_their_folders`, `write_notes_skills_follow_the_tools_and_the_limits`, `the_claude_readme_names_the_notes_about_ci`, `using_codewiki_skills_name_the_tools_the_bridge_has`, `skills_stop_at_the_agents_refusal`, `picture_reference_follows_the_library`, `note_writer_agent_claims_and_names_its_model`, `batch_and_claim_texts_follow_the_backend`, `proposal_reviewer_agent_decides_through_the_review_tools`, `both_plugins_carry_the_review_policy_and_the_bridge_refusals`. Run: `cargo test -p codewiki --test plugins`.
- `crates/codewiki/tests/agents.rs` — 9 tests: `off_lists_a_folder_and_status_sees_it`, `off_twice_names_the_entry`, `on_removes_it`, `on_a_child_of_a_parent_entry_exits_1`, `status_says_when_a_folder_holds_a_listed_one`, `on_says_when_a_parent_entry_still_covers_the_folder`, `a_failed_write_says_what_failed`, `list_is_empty_at_first`, `a_broken_list_is_reported_and_left_alone`. Run: `cargo test -p codewiki --test agents`.
- `crates/codewiki/tests/proposals_cli.rs` — 5 tests: `an_update_queues_the_proposal_and_approve_applies_it`, `reject_leaves_the_note_as_its_owner_wrote_it`, `approve_everything_approves_what_an_update_queues`, `approving_a_retire_proposal_deletes_its_notes_except_those_kept`, `approve_says_in_its_help_what_a_retire_proposal_deletes`. Run: `cargo test -p codewiki --test proposals_cli`.
- `crates/codewiki/tests/tests_command.rs` — 2 tests: `tests_and_impacted_tests_carry_the_suite_note`, `without_a_vault_the_text_and_the_json_carry_no_note`. Run: `cargo test -p codewiki --test tests_command`.
- `crates/codewiki/tests/no_engine.rs` — 1 test: `the_workspace_carries_no_model_engine`. Run: `cargo test -p codewiki --test no_engine`.
- `crates/codewiki/tests/search_command.rs` — 1 test: `a_search_lists_notes_beside_the_many_symbols_that_match`. Run: `cargo test -p codewiki --test search_command`.

## Protects

- [[Actions Module]]
- [[Agents Off Module]]
- [[Commands Module]]
- [[Counts]]
- [[Discover Module]]
- [[Eval Module]]
- [[Explanations Module]]
- [[Git]]
- [[Gone Module]]
- [[Job]]
- [[Key]]
- [[Kind]]
- [[Label]]
- [[Lexer Module]]
- [[Library]]
- [[Lint Module]]
- [[Node]]
- [[Note Module]]
- [[NoteKind]]
- [[Parser Module]]
- and 20 more

## Gotchas

- The hook tests start many child processes and write real git repositories to temporary folders, so they are slower than unit tests and need `git` on the path.
- A plugin test fails when someone edits a skill, the agent text or a manifest without the matching change elsewhere. That is the point, but the failure then names a text, not a bug in Rust. Many checks look for one exact sentence, so rewording a skill can break them.
- Both write-notes skills must stay equal in the part about CI, and the pictures reference must be the same file in both plugins.
- The tests clear `CODEWIKI_LLM` and `CODEWIKI_EMBED` for the init step. A value set in the shell would otherwise change the result.
- The hook binary waits only 300 ms for a backend by default, which a loaded machine can miss. The hook tests that check a backend's answer set `CODEWIKI_HOOK_BACKEND_MS` to ten seconds, and the helper that builds the binary removes it otherwise. A test that needs the default must not set it.
- A silent hook proves nothing alone: several tests assert empty output, so they would also pass if the hook were broken in a way that prints nothing. The tests that expect a briefing guard against that.

## See also

- [[_index]]
- [[codewiki]]
- [[Testing]]
