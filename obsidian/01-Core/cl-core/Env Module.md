---
tags: [core, cl-core, module]
---

# Env Module

> Environment variables of CodeLore, read by their suffix.

## What it does

Every environment variable of CodeLore is named `CODELORE_<SUFFIX>`. CodeLore used to be called CodeWiki, and its users' environments still hold `CODEWIKI_<SUFFIX>`. This module reads a variable under the new name first and the old name after it, and treats an empty value as unset under either name. It also holds the mark `CODELORE_LEGACY` that the shim programs under the old names set, so the code can tell that an old plugin started it, and the helpers that keep tests from leaking the developer's environment into a program they start.

## Source

- `crates/cl-core/src/env.rs` — module `cl_core::env`

## How it works

`var` and `var_os` read the process environment through `var_with` and `var_os_with`, which take a lookup function so tests can pass their own environment. Both call `first_set`, which tries `CODELORE_` and then `CODEWIKI_`, skipping empty values. `named_with` takes a full variable name: a `CODELORE_` name gets the fallback, any other (such as an API key variable) is read as it is. `set_name_with` says which name actually gave the value, for a page that shows where a setting comes from.

`legacy_launch` is true only when `CODELORE_LEGACY` is exactly `1`. `plugin_name` then picks `codewiki` or `codelore`, the name of the plugin whose skills, agents and tools the session uses.

For tests, `remove_own` removes every variable with either prefix, compared in upper case, from a command to be started. `remove_own_in` also points `APPDATA` and `LOCALAPPDATA` (and `XDG_DATA_HOME` beyond Windows) into a scratch folder, so the legacy-folder rename that every program does at start moves nothing of the machine's.

## Items

- `pub const PREFIX: &str` — the prefix of CodeLore's environment variables.
- `pub const LEGACY_PREFIX: &str` — the prefix CodeLore's variables had when it was called CodeWiki. Read after `PREFIX`; a later release removes it.
- `pub const LEGACY_ENV: &str` — set to `1` by the programs under CodeWiki's names (crate `legacy-names`) for the CodeLore program they start: something that knows only the old names asked, such as a plugin installed before the rename.
- `pub fn legacy_launch() -> bool` — whether this process was started under one of CodeWiki's names (`LEGACY_ENV` is `1`).
- `pub fn legacy_launch_with(lookup: impl Fn(&str) -> Option<String>) -> bool` — `legacy_launch`, with the variable read through `lookup`.
- `pub fn plugin_name(legacy: bool) -> &'static str` — the name of the coding-agent plugin that belongs to a launch: CodeLore's (`codelore`) or, when `legacy` (`legacy_launch`), CodeWiki's, whose skills, agents and tools bear its name (`using-codewiki`, `codewiki:note-writer`).
- `pub fn var(suffix: &str) -> Option<String>` — `CODELORE_<suffix>`, else `CODEWIKI_<suffix>`, from this process's environment. A value that is not Unicode counts as unset.
- `pub fn var_os(suffix: &str) -> Option<OsString>` — `var`, for a value that need not be Unicode (a path).
- `pub fn var_with(suffix: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String>` — `var`, with each name read through `lookup`: a test passes its own environment.
- `pub fn var_os_with(suffix: &str, lookup: impl Fn(&str) -> Option<OsString>) -> Option<OsString>` — `var_os`, with each name read through `lookup`.
- `pub fn named_with(name: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String>` — the variable a table names in full, such as a setting's (`cl_core::settings::Key::env`): a `CODELORE_` name is read as `var_with` reads its suffix, with the legacy name after it; any other name (`OPENAI_API_KEY`) is read as it is. Empty counts as unset.
- `pub fn set_name_with(name: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String>` — the name of the variable that gives a value for the name `name` reads (`named_with`): `name` itself, or its legacy name when only that one is set. `None` when neither is. What a page that says where a setting comes from names.
- `pub fn legacy_name(name: &str) -> Option<String>` — the legacy name of a `CODELORE_` variable: `CODEWIKI_` and the same suffix. `None` for a name without `PREFIX`.
- `pub fn remove_own(command: &mut std::process::Command) -> &mut std::process::Command` — keep every variable of CodeLore's that this process has, under either prefix (`LEGACY_ENV` too), from the program `command` starts. A test that starts a CodeLore program calls it first, then sets what it chooses: the program reads both names, so removing only `CODELORE_` ones would let a `CODEWIKI_` one of the machine through.
- `remove_own_in` — `remove_own`, and the folder roots of the program `command` starts set inside `roots` (`isolate_roots`). A test that starts one of the workspace's programs calls it: every program renames CodeWiki's folders to CodeLore's when it starts (`paths::move_legacy_folders`), and without roots of its own a test run would move the folders of the machine it runs on.
- `isolate_roots` — point the places the program `command` starts keeps its folders in (`%APPDATA%`, `%LOCALAPPDATA%`, and `XDG_DATA_HOME` beyond Windows) into `roots`. `HOME` and `USERPROFILE` stay as they are: the programs run `git`, which reads them. No folder is made.
- `remove_own_of` — `remove_own`, for a process whose variables are named `names`.
- `first_set` — private function, returns `Option<T>`; called by `var_os_with`, `var_with`.

## Used by

- [[codelore]] — from `a_session_of_the_old_plugin_is_ordered_to_launch_its_agent`, `a_session_started_through_the_old_name_is_told_of_the_renamed_plugin`, `a_started_program_moves_only_the_folders_of_its_own_roots`, `bin`
- [[Logs Module]] — from `dir_in`, `level_in`, `level_set_by_in`
- [[codelore-app]] — from `main`, `stress_nodes`
- [[codelore-mcp]] — from `get_info`, `the_bridge_ends_when_its_input_ends`
- [[Local Module]] — from `a_backend_never_inherits_the_mark_of_a_program_under_an_old_name`, `serve_command`
- [[Paths Module]] — from `data_dir_in`, `names_legacy_default`
- [[Settings Module (cl-core)]] — from `key`, `retired_in_use`
- [[Briefing Module]] — from `a_session_of_the_old_plugin_is_told_to_launch_the_old_plugins_agents`, `plugin_agent`

## Tested by

11 tests inline in `crates/cl-core/src/env.rs`.

- [[Tests of codelore-mcp]] — `crates/codelore-mcp/tests/stdin_eof.rs`
- [[Tests of codelore]] — `crates/codelore/tests/agents.rs`, `crates/codelore/tests/folder_roots.rs`, `crates/codelore/tests/migrate_vault.rs`, `crates/codelore/tests/plugins.rs`, `crates/codelore/tests/proposals_cli.rs`
- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`, `crates/codelore/tests/hook/cards.rs`
- and 3 more

```sh
cargo test -p cl-core --lib env::
cargo test -p codelore-mcp --test stdin_eof
cargo test -p codelore --test agents
cargo test -p codelore --test folder_roots
cargo test -p codelore --test hook
cargo test -p codelore --test migrate_vault
cargo test -p codelore --test plugins
cargo test -p codelore --test proposals_cli
```

## What the tests protect

The tests in this file promise: the new name wins over the old; the old one works alone; an empty value counts as unset under both names; a full name falls back only when it is CodeLore's; only the value `1` marks a legacy launch; the name that set a value is the one reported; a started program loses every variable under either prefix, case-insensitively; the scratch roots are set and `HOME` and `USERPROFILE` are not; and the plugin name follows the launch.

The other test files use the module as a tool, not as the thing under test. The CLI, hook and bridge tests start the real programs through `remove_own_in`, so no variable of the developer's machine reaches them, and then set their own data folder. Two behaviours rest on it. The folder-roots test proves a started program moves only the old folders inside the roots it was given. The hook tests start a session with `CODELORE_LEGACY` set and check that the old plugin gets the old plugin's agent and tool names and a notice, and that a session without it gets neither.

Nothing tests `var_os` against the real environment, or what happens with a variable name that is not valid Unicode. The hook helpers do not prove that a test forgot to set a variable it needs: an unset one just reads as the default.

## Gotchas

- Remove the old-prefix variables too when you start a program in a test. Removing only `CODELORE_` ones lets a `CODEWIKI_` variable of the machine through.
- `HOME` and `USERPROFILE` stay on purpose: the programs run `git`, which needs them.
- `CODELORE_LEGACY` has no old-name twin; `CODEWIKI_LEGACY` does not count.
- The old prefix is read only until a later release removes it.

## See also

- [[_index]]
- [[cl-core]]
