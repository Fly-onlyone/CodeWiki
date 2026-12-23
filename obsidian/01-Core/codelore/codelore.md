---
tags: [core, codelore]
---

# codelore

> CodeLore command line and backend server.

## What it does

`codelore` is the command line of CodeLore and also the program that runs its backend server (`codelore serve`). One binary offers everything a developer or a coding agent needs from a repository: build the wiki (`init`, `update`, `reindex`), look things up (`search`, `symbol`, `why`, `decisions`), run analyses (`check`, `health`, `hotspots`, `risk`, `tests`, `coverage`, `security`, `refactor`, `contracts`, `workspace`), review proposals (`proposals`, `approve`, `reject`), keep agents out of folders (`agents`), and answer the hooks of an agent host (`hook`).

The argument list is declared with `clap` in this crate's root. The work of each command lives in the modules under it.

## Source

- `crates/codelore/Cargo.toml` — package manifest
- `crates/codelore/src/main.rs` — crate root

## How it works

`main` follows this order:

1. `move_legacy_folders` renames data folders that CodeWiki left under the old names, before anything opens a file.
2. It parses the arguments. If parsing fails and the word `hook` is among them, it exits with success and prints nothing: a hook must never break an agent. `--help` and `--version` still print.
3. A `hook` command runs inside `catch_unwind` with the panic message silenced, and the exit status is always success.
4. `sentry-test` and `agents` return early with their own code.
5. Every other command gets logging. `serve` calls `init` of telemetry (the only command that sends error reports) and takes the backend lock, so one backend runs for each data folder. All other commands log warnings and errors to the console.
6. `commands::run` does the work. A failed command prints `error:` and one plain-words line and exits with failure; a failed backend logs it instead.

## Items

Modules:

- [[Agents Module]] — `codelore agents`: the folders kept from coding agents.
- [[Build Module (codelore)]] — embeds the icon and the version information in the Windows program.
- [[Commands Module (codelore)]] — one handler for each subcommand that works on a repository, and the dispatch to them.
- [[Hook Module]] — the three hooks of a coding agent's lifecycle, `codelore hook ...`, and what they share.
- [[Serve Module]] — `codelore serve`: run the backend HTTP server.

Defined at the crate root:

- `struct Cli` — private struct; used by `run`.
- `enum Command` — private enum; used by `Cli`.
- `enum AgentsAction` — private enum; used by `Command`, `run`.
- `fn sentry_test(panic: bool) -> ExitCode` — `codelore sentry-test`: one report through the same path an error or a panic of the backend takes.
- `fn main() -> ExitCode` — private function, returns `ExitCode`.

## Depends on

- [[cl-illustrate]] — uses `MAX_CALLOUTS`, `MAX_CALLOUT_TEXT`, `MAX_PICTURES`, `MAX_SOURCE`
- [[Lint Module]] — uses `CONCEPT_MAX_WORDS`, `INTEGRATION_MAX_WORDS`, `MAX_WORDS`, `MIN_WORDS`
- [[cl-telemetry]] — uses `DSN_ENV`, `init`, `send_test_report`, `sending`
- [[Paths Module]] — uses `APP_FOLDER`, `LEGACY_APP_FOLDER`, `data_dir`, `move_legacy_folders`
- [[Agents Off Module]] — uses `refusal`, `repo_refusal`, `unreadable`
- [[Env Module]] — uses `LEGACY_ENV`, `plugin_name`, `remove_own_in`
- [[Explanations Module]] — uses `DEFAULT_LIMIT`, `MAX_LIMIT`, `MAX_SECTION_WORDS`
- [[Backend Lock Module]] — uses `HELD_EXIT`, `acquire`

## Used by

- [[Agents Module]] — from `run`
- [[Commands Module (codelore)]] — from `run`

## Tested by

4 tests inline in the crate's source files, and 2 in test files beside them.

- [[Tests of codelore]]
- [[Tests of codelore (hook.rs)]]

```sh
cargo test -p codelore
```

## What the tests protect

Only a few tests sit inside this file. The crate's own test files run the real binary. They hold: hooks print nothing and succeed on any error; `agents` messages and exit codes; the proposals queue and approval; `migrate-vault`; `tests` and `search` output; the one-backend lock of `serve`; and that a started program moves only the old folders of its own roots. The plugins test checks that the plugin files and skills match what this program and the bridge offer. Nothing pins most analysis commands (`check`, `health`, `risk`, `refactor`), the option defaults, or the `sentry-test` flow.

## Gotchas

- A hook with wrong arguments exits with success and no output. Do not turn that into an error.
- `serve` is the only command that sends error reports; a command that fails prints one line to standard error.
- The legacy-folder rename runs before argument parsing, so even `--help` can move folders.
- `sentry-test` is hidden from help and fails unless error reports are on.
- The Windows icon comes from a build script that reads files of the `codelore-app` crate; the `embed-resource` build dependency is the same one the app uses.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
