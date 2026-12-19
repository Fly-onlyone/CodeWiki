---
tags: [core, cw-core]
---

# Key

> One setting: the environment variable that names it everywhere, and where it sits in the file.

## What it does

`Key` describes one setting the backend keeps: semantic search provider and model, and the keys and addresses of the embedding servers. It holds the environment variable that names the setting, the section and field where it sits in `settings.json`, whether it is a secret, and a default. One `Key` serves the file, the HTTP settings API and the code that reads the value, so all three use the same name.

## Source

- `crates/cw-core/src/settings.rs` — definition of `Key`

## How it works

Each setting is a constant of type `Key`, such as `EMBED_PROVIDER` or `OPENAI_API_KEY`. `ALL` lists the twelve of them in the order a page shows them. `key` finds a setting by its environment variable, and `key_at` finds it by section and field. `key` also accepts the legacy `CODEWIKI_` spelling of a `CODELORE_` variable, so a setup made before the rename still finds its setting. A variable that is not in `ALL` finds nothing.

`path` gives the name used in the file and over HTTP, written `section.field`, for example `openai.api_key`. The `secret` flag marks a setting that is stored encrypted and never shown. The `default` is used when neither the variable nor the file gives a value. It is `None` where the default depends on another setting, such as a model that depends on its provider.

## Items

Declared as `pub struct Key`.

Members:

- `pub fn path(&self) -> String` — the setting's name in the file and over HTTP, as `section.field`.
- `pub fn section(&self) -> &'static str` — public method, returns `&'static str`.
- `pub fn field(&self) -> &'static str` — public method, returns `&'static str`.

## Used by

- [[cw-wiki]] — from `a_batch_decision_by_a_reviewer_records_who_decided`, `a_brief_gives_the_section_about_tests_only_for_a_tested_note`, `a_brief_says_which_sections_are_the_agents`, `a_change_the_rules_do_not_show_still_marks_the_explanation_behind`
- [[codelore]] — from `a_backend_named_on_this_machine_is_asked_and_one_on_another_is_never_called`, `a_backend_that_does_not_answer_costs_its_budget_and_the_card_still_comes`, `a_backend_that_runs_adds_who_imports_the_file`, `a_broken_list_is_reported_and_left_alone`
- [[cw-server]] — from `a_backend_that_starts_behind_tries_once`, `a_changed_file_puts_the_explanation_behind`, `a_line_from_a_newer_version_does_not_hide_the_other_notes`, `a_linked_worktree_is_filed_under_its_repository_and_forgotten_when_gone`
- [[Settings Module (cw-core)]] — from `ALL`, `EMBED_MODEL`, `EMBED_PROVIDER`, `LEMONADE_KEY`
- [[Scan Module]] — from `a_file_removed_during_the_scan_is_left_out`, `a_file_replaced_by_a_folder_during_the_scan_is_left_out`, `a_file_that_cannot_be_read_still_fails_the_scan`, `a_workflow_file_has_one_size_whatever_its_line_endings`
- [[Settings Module (cw-server)]] — from `ADDRESS_KEYS`, `EMBEDDER_KEYS`, `apply`, `change`
- [[Settings]] — from `clear`, `field`, `put`, `secret`
- [[Wire Tests Module]] — from `a_404_under_the_new_name_asks_the_old_one`, `a_newer_release_is_found_and_downloaded_through_a_redirect`, `a_package_larger_than_the_limit_is_refused`, `a_package_that_does_not_match_its_checksum_is_deleted`

## Tested by

16 tests inline in `crates/cw-core/src/settings.rs`.

- [[Tests of codelore-mcp]] — `crates/codelore-mcp/tests/stdin_eof.rs`
- [[Tests of codelore]] — `crates/codelore/tests/agents.rs`, `crates/codelore/tests/folder_roots.rs`
- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`, `crates/codelore/tests/hook/cards.rs`, `crates/codelore/tests/hook/other_project.rs`, `crates/codelore/tests/hook/turn_end.rs`, `crates/codelore/tests/hook/worktree_backend.rs`
- and 45 more

```sh
cargo test -p cw-core --lib settings::
cargo test -p codelore-mcp --test stdin_eof
cargo test -p codelore --test agents
cargo test -p codelore --test folder_roots
cargo test -p codelore --test hook
```

## What the tests protect

The tests inside `crates/cw-core/src/settings.rs` hold the table of settings in place:

- Every setting has its own environment variable and its own place (section and field) in the file, so no two share a name, and a name that is no setting finds nothing. The old writer's `ANTHROPIC_API_KEY` is no setting, and a `CODEWIKI_` name finds the setting of its `CODELORE_` twin.
- The embedding servers each have their own address and key, with the default address and the secret flag as listed.
- Order of lookup: the variable wins (a blank one counts as not set), then the file, then the default.
- Around the table: an update keeps parts of the file it does not know, a failed change writes nothing, a damaged file loads as nothing saved and is kept aside, and a secret is never written in the clear.

The server tests in `crates/cw-server/tests/api/settings.rs` check the table from outside: the settings endpoint shows each setting with its variable name, default and source, a value set by the environment cannot be changed over HTTP, a value set under the legacy `CODEWIKI_` name is reported under that name, and the local servers come with their default addresses.

The test files of the `codelore` and `codelore-mcp` crates (the hook tests, the agents tests, the folder roots test and the stdin test) do not name a `Key`. They start the real program with a temporary data folder and check the hook's output, the list of closed folders and that the program ends with its input. Those tests that name a backend use `CODELORE_URL` or a saved remote file, which is a different setting.

Left unprotected: that `ALL` lists every constant (a new `Key` left out of it is caught only if it clashes with another), and the exact text of `path` for most settings.

## Gotchas

- The environment variable wins over the file. A setting made with a variable behaves the same whatever the file says.
- The legacy `CODEWIKI_` spelling of a `CODELORE_` variable still sets the setting, and the new name wins when both are set. A setting whose variable has no `CODELORE_` form, such as `OPENAI_API_KEY`, has no legacy spelling.
- A setting not listed in `ALL` cannot be found by `key` or `key_at`. Add every new `Key` there, and update the array length.
- `section` and `field` are private. Use the `section()` and `field()` methods.
- The mistral.rs server has a URL key and no key for a secret: its server takes none by default.

## See also

- [[_index]]
- [[Settings Module (cw-core)]]
