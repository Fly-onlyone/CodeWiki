---
tags: [core, cl-server, test-suite]
---

# Tests of cl-server (api.rs)

> Tests of the `cl-server` crate in `crates/cl-server/tests/api.rs` and the files it holds as modules: 8 files, 60 tests.

## What it protects

This suite guards the HTTP API of the backend as a client sees it. Every route except the health check needs the bearer token, and settings, repositories, notes, analysis, proposals, the git webhook and the status behave as documented.

It guards what the status says: an update shows only while it runs, and a call counts as a bridge call only with the right token and client name. A bridge of the old CodeWiki name, which sends its old header, is counted too. Proposals are counted per repository by id, so a proposal that replaces another is noticed, and a repository whose folder is gone drops out.

It guards what a search returns: a search of no kind answers with notes, symbols and files, and the text typed as a note's title lists that note first.

It guards the lending of waiting notes to agents: a listed note is held back from another agent, a bad agent name is refused, a saved note frees its claim, and a submission with faults keeps it. The notes revision (`notes_rev`) moves when a vault is rewritten by another program, also after a client read its list, and stays put for an untouched vault.

It guards the review of proposals: approve, reject, hold by a reviewer with a one-line reason, and a retire proposal that a reviewer cannot approve.

It guards secrets (a saved key is never shown) and refusals that change nothing: a setting the environment sets cannot be changed, also by its old `CODEWIKI_` name, and a server open beyond this machine takes no changes.

These are in-process tests of the whole router with real files in temporary folders, plus a few with a real listening socket. The embedding job is tested in `crates/cl-server/tests/embed_job.rs`.

## Source

- `crates/cl-server/tests/api.rs` — test file
- `crates/cl-server/tests/api/settings.rs` — test file
- `crates/cl-server/tests/api/repos.rs` — test file
- `crates/cl-server/tests/api/proposals.rs` — test file
- `crates/cl-server/tests/api/agents.rs` — test file
- `crates/cl-server/tests/api/review.rs` — test file
- `crates/cl-server/tests/api/analysis.rs` — test file
- `crates/cl-server/tests/api/webhook.rs` — test file

## How it works

A `Harness` makes a temporary data folder and a temporary repository with a small Rust crate in it, builds `cl_server::router` with a fixed token, a stub environment and a `Host` from the helper `host()`, and sends requests straight to the router with `tower::ServiceExt::oneshot`, no network involved. The `Host` keeps the process's embedder but replaces `configure_embedder` with a no-op, so a settings change in one test cannot change the embedder another test uses. Helpers (`get`, `post`, `put`, `call`, `call_as`, `hook`) add the token or the webhook headers and read the JSON answer; `call_as_legacy_bridge` sends the old client header. `with_config` builds a server whose settings may not be changed, or whose environment names a provider. A stand-in TCP server on a free port plays an embedding server, and `closed_port` gives an address where nothing listens. The shutdown test starts `cl_server::serve` for real and calls it over a socket. The worktree, retire and review tests run real `git` commands in a temporary folder. The claim tests register the repository, run an update so that notes wait, and then list and submit notes through the explanation routes.

Run one test alone by adding its name to the command in `Tests`.

## Tests

- `crates/cl-server/tests/api/settings.rs` — 18 tests: `settings_need_the_token_and_start_at_the_defaults`, `a_saved_setting_is_reported_and_takes_effect`, `a_saved_key_is_never_shown`, `a_change_that_cannot_be_applied_changes_nothing`, `a_setting_given_by_its_legacy_variable_counts_as_given_by_the_environment`, `a_built_in_embedder_named_by_the_environment_says_it_was_removed`, `a_setting_given_by_the_environment_cannot_be_changed`, `a_server_that_listens_beyond_this_machine_takes_no_changes`, `a_test_reports_whether_the_embedder_answers`, `the_routes_of_the_built_in_writer_are_gone`, `the_local_servers_are_offered_with_their_addresses`, `an_address_must_be_http`, `a_change_of_embedder_clears_the_model_unless_it_names_one`, `a_local_server_without_a_model_says_to_choose_one`, `the_model_list_comes_from_the_chosen_server`, `the_model_list_says_when_the_server_does_not_answer`, `the_model_list_says_plainly_that_a_refusing_server_does_not_answer`, `local_lists_no_models`. Run: `cargo test -p cl-server --test api`.
- `crates/cl-server/tests/api/repos.rs` — 15 tests: `health_is_open_and_everything_else_needs_the_token`, `shutdown_needs_the_token`, `a_bridge_of_codewiki_is_counted_by_its_old_header`, `backend_status_needs_the_token_and_counts_only_bridge_calls`, `an_update_shows_in_the_status_only_while_it_runs`, `shutdown_route_ends_serve`, `the_repository_list_says_whether_each_folder_is_there`, `a_line_from_a_newer_version_does_not_hide_the_other_notes`, `full_repository_flow`, `a_note_whose_file_is_gone_is_not_found_not_a_failure`, `test_routes_name_the_suite_note`, `test_routes_without_a_suite_note_have_no_note_key`, `a_linked_worktree_is_filed_under_its_repository_and_forgotten_when_gone`, `a_repository_whose_folder_is_gone_is_left_out_of_the_status`, `a_folder_moves_behind_the_scenes_and_the_list_of_notes_says_so`. Run: `cargo test -p cl-server --test api`.
- `crates/cl-server/tests/api/proposals.rs` — 10 tests: `the_status_counts_pending_proposals_per_repository`, `the_status_names_a_proposal_that_replaced_another`, `a_retire_proposal_is_approved_with_notes_left_out`, `deciding_several_proposals_approves_what_it_can`, `deciding_several_proposals_rejects_them`, `deciding_needs_ids_and_a_known_decision`, `approve_everything_approves_what_an_update_queues`, `without_approve_everything_an_update_leaves_the_proposal_waiting`, `an_agent_submission_that_waits_is_not_marked_approved`, `approve_everything_approves_what_an_agent_proposes`. Run: `cargo test -p cl-server --test api`.
- `crates/cl-server/tests/api/agents.rs` — 7 tests: `an_agent_explains_a_note_through_the_routes`, `a_listed_note_is_lent_to_one_agent`, `a_vault_written_without_the_backend_moves_notes_rev`, `a_vault_written_after_its_list_was_read_moves_notes_rev`, `an_untouched_vault_leaves_notes_rev_alone`, `a_saved_note_frees_its_claim_and_moves_notes_rev`, `a_submission_with_faults_keeps_its_claim`. Run: `cargo test -p cl-server --test api`.
- `crates/cl-server/tests/api/review.rs` — 6 tests: `a_reviewer_holds_a_pending_proposal_and_it_stays_pending`, `a_reviewer_text_is_kept_on_one_line`, `a_reviewer_approval_records_who_decided`, `a_reviewer_cannot_approve_a_retire_proposal_and_the_notes_stay`, `the_hold_route_is_gone_and_a_person_s_approval_takes_no_by`, `an_approval_by_a_person_names_nobody`. Run: `cargo test -p cl-server --test api`.
- `crates/cl-server/tests/api/analysis.rs` — 2 tests: `analysis_routes`, `workspace_view_and_contracts`. Run: `cargo test -p cl-server --test api`.
- `crates/cl-server/tests/api/webhook.rs` — 2 tests: `git_webhook_is_off_without_a_secret`, `git_webhook_updates_the_matching_repository`. Run: `cargo test -p cl-server --test api`.

## Protects

- [[Activity]]
- [[Activity Module]]
- [[Analysis Module (api)]]
- [[Api Module]]
- [[AppState]]
- [[Claims]]
- [[Claims Module]]
- [[Gate Module]]
- [[Gone]]
- [[Hash Module]]
- [[Host]]
- [[Inner]]
- [[Key]]
- [[Logs Module]]
- [[Manifest Module]]
- [[NoteEntry]]
- [[NoteGate]]
- [[Notes Module (api)]]
- [[Pending Module]]
- [[Proposal Module]]
- and 22 more

## Gotchas

- The worktree and retire-proposal tests need `git` on the path.
- Settings tests pass a fake environment function, so the real process environment is not read. Each harness also calls `no_model_server` first, so an update never calls an embedding server named by the machine's environment.
- The embedder is one slot for the whole process and the tests run in parallel. That is why `host()` turns `configure_embedder` off. A search test therefore asserts a word-form match only in text mode; the default mode is asserted only for what no embedder can move.
- The full flow test is long and covers many routes in one function, so a failure there may come from an earlier step.
- The stand-in embedding server answers one request with a fixed reply, so the tests do not show how a real server behaves.
- The webhook test waits for the background update by polling the status; a slow machine can make it take seconds.
- The claim tests lean on an update leaving notes waiting. If the wiki rules change so that none wait, they fail for that reason, not a bug in claims.
- The `notes_rev` tests rewrite the manifest by appending a newline, so its length changes. They would not notice a change that keeps the same length and time.

## See also

- [[_index]]
- [[cl-server]]
- [[Testing]]
