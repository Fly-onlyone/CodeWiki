---
tags: [core, codelore, test-suite]
---

# Tests of codelore

> Tests of the `codelore` crate in `crates/codelore/tests`: 9 files, 43 tests.

## What it protects

These are the tests of the `codelore` crate outside the hook suite, in nine files. Most run the real `codelore` binary against a throwaway repository; two read the repository's own files.

- **Plugins** (`plugins.rs`): the Claude Code and Codex plugins and their marketplaces stay in step with the code. Versions follow the workspace. Both plugins start the same MCP server and set short hook timeouts. The skills and agents name only tools, arguments and answers the bridge really has, and state the limits the backend enforces (300 words, claim time, batch size). The picture reference matches the drawing library.
- **Agents** (`agents.rs`): `codelore agents off`, `on`, `list` and `status` keep folders away from coding agents, with exact messages and exit codes, and a broken list is reported and left untouched.
- **Proposals** (`proposals_cli.rs`): an update queues a proposal for a hand-edited note; approve applies it, reject keeps the owner's text, and the mode "approve everything" applies it at once. Approving a retire proposal deletes its notes except those named by `--keep`.
- **Vault migration** (`migrate_vault.rs`): the old meta folder is renamed, and nothing is renamed when both exist.
- **Serve lock** (`serve_lock.rs`): a second `serve` on the same data folder is refused; after the holder crashes the next one goes on.
- **Tests command, search, folder roots, no engine**: suite notes appear in `tests` and `impacted-tests` output; a search keeps notes beside many symbol hits; a started program moves only the old folders of its own roots; `Cargo.lock` holds no model engine crate.

## Source

- `crates/codelore/tests/plugins.rs` — test file
- `crates/codelore/tests/agents.rs` — test file
- `crates/codelore/tests/proposals_cli.rs` — test file
- `crates/codelore/tests/migrate_vault.rs` — test file
- `crates/codelore/tests/serve_lock.rs` — test file
- `crates/codelore/tests/tests_command.rs` — test file
- `crates/codelore/tests/folder_roots.rs` — test file
- `crates/codelore/tests/no_engine.rs` — test file
- `crates/codelore/tests/search_command.rs` — test file

## How it works

Every file that starts the binary defines the same small helper: it takes `Command::new(env!("CARGO_BIN_EXE_codelore"))`, passes it through `cl_core::env::remove_own_in` with a scratch roots folder under the target's temporary folder, and sets `CODELORE_DATA_DIR` to a fresh temporary folder. So the machine's settings, folders and variables are never read or moved.

Repository tests write a tiny crate into a temporary folder and run `codelore update` first. The proposals tests then edit a note by hand and change a source, so the next update queues a proposal; the retire test also builds a git history that deletes the files two notes describe.

`serve_lock.rs` starts this test program itself again with `--exact hold_the_lock --ignored`: that helper takes the lock and sleeps, and the test kills it to simulate a crash. `plugins.rs` reads files under `plugins/`, the marketplaces, the bridge's sources and `cl-wiki` sources as text and checks them against constants from the code.

Run one file with `cargo test -p codelore --test <file>`.

## Tests

- `crates/codelore/tests/plugins.rs` — 20 tests: `plugin_versions_follow_the_workspace`, `both_plugins_start_the_same_server_and_hook`, `every_hook_of_the_plugins_has_a_short_timeout`, `the_sync_order_follows_what_a_sync_answers`, `codex_manifest_points_at_files_that_exist`, `every_marketplace_lists_a_plugin_that_exists`, `the_legacy_texts_name_the_old_plugin_and_the_renamed_one`, `repository_marketplace_checks_out_only_the_plugin`, `codex_skills_are_named_after_their_folders`, `note_style_skill_follows_the_lint`, `claude_skills_are_named_after_their_folders`, `write_notes_skills_follow_the_tools_and_the_limits`, `the_claude_readme_names_the_notes_about_ci`, `using_codelore_skills_name_the_tools_the_bridge_has`, `skills_stop_at_the_agents_refusal`, `picture_reference_follows_the_library`, `note_writer_agent_claims_and_names_its_model`, `batch_and_claim_texts_follow_the_backend`, `proposal_reviewer_agent_decides_through_the_review_tools`, `both_plugins_carry_the_review_policy_and_the_bridge_refusals`. Run: `cargo test -p codelore --test plugins`.
- `crates/codelore/tests/agents.rs` — 9 tests: `off_lists_a_folder_and_status_sees_it`, `off_twice_names_the_entry`, `on_removes_it`, `on_a_child_of_a_parent_entry_exits_1`, `status_says_when_a_folder_holds_a_listed_one`, `on_says_when_a_parent_entry_still_covers_the_folder`, `a_failed_write_says_what_failed`, `list_is_empty_at_first`, `a_broken_list_is_reported_and_left_alone`. Run: `cargo test -p codelore --test agents`.
- `crates/codelore/tests/proposals_cli.rs` — 5 tests: `an_update_queues_the_proposal_and_approve_applies_it`, `reject_leaves_the_note_as_its_owner_wrote_it`, `approve_everything_approves_what_an_update_queues`, `approving_a_retire_proposal_deletes_its_notes_except_those_kept`, `approve_says_in_its_help_what_a_retire_proposal_deletes`. Run: `cargo test -p codelore --test proposals_cli`.
- `crates/codelore/tests/migrate_vault.rs` — 2 tests: `the_old_meta_folder_is_renamed_in_the_named_repository`, `both_meta_folders_are_refused`. Run: `cargo test -p codelore --test migrate_vault`.
- `crates/codelore/tests/serve_lock.rs` — 2 tests: `hold_the_lock`, `a_second_serve_is_refused_while_the_first_holds_the_lock`. Run: `cargo test -p codelore --test serve_lock`.
- `crates/codelore/tests/tests_command.rs` — 2 tests: `tests_and_impacted_tests_carry_the_suite_note`, `without_a_vault_the_text_and_the_json_carry_no_note`. Run: `cargo test -p codelore --test tests_command`.
- `crates/codelore/tests/folder_roots.rs` — 1 test: `a_started_program_moves_only_the_folders_of_its_own_roots`. Run: `cargo test -p codelore --test folder_roots`.
- `crates/codelore/tests/no_engine.rs` — 1 test: `the_workspace_carries_no_model_engine`. Run: `cargo test -p codelore --test no_engine`.
- `crates/codelore/tests/search_command.rs` — 1 test: `a_search_lists_notes_beside_the_many_symbols_that_match`. Run: `cargo test -p codelore --test search_command`.

## Protects

- [[Agents Off Module]]
- [[Backend Lock Module]]
- [[Briefing Module]]
- [[Card Module]]
- [[Edit Module]]
- [[Env Module]]
- [[Eval Module]]
- [[Hook Briefed Module]]
- [[Kept]]
- [[Kind]]
- [[Lexer Module]]
- [[Library]]
- [[Lint Module]]
- [[Local Module]]
- [[Node]]
- [[Parser Module]]
- [[Paths Module]]
- [[Picture]]
- [[Proposal Review Module]]
- [[Started]]
- and 3 more

## Gotchas

- `plugins.rs` reads the whole repository, including the bridge's sources, so editing a skill, agent or hook text can fail it without any code change. Fix the text, not the test.
- One plugins test asks `git` for the tag `v0.10.0`; in a checkout without the tag it quietly skips that part.
- `folder_roots.rs` runs on Windows only.
- The serve lock tests start a second process, wait up to 30 or 60 seconds, and need a free loopback port. `hold_the_lock` shows as ignored in the test list on purpose; it is a helper, not a test.
- The proposals and retire tests need `git`.
- The marketplaces still carry the name `codewiki` on purpose, and the tests check that.

## See also

- [[_index]]
- [[codelore]]
- [[Testing]]
