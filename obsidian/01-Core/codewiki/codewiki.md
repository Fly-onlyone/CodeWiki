---
tags: [core, codewiki]
---

# codewiki

> CodeWiki command line and backend server.

## What it does

`codewiki` is the command line program of CodeWiki, and it also runs the backend server (`codewiki serve`). From the shell a user can index a repository, generate or update the wiki, search, look up symbols, and ask for reports such as hotspots, dead code, health, risk, impacted tests, coverage and security. It handles proposals (`approve`, `reject`) and the list of folders kept from coding agents (`agents`). Almost every command takes `--repo` and `--json` before or after it.

## Source

- `crates/codewiki/Cargo.toml` — package manifest
- `crates/codewiki/src/main.rs` — crate root

## How it works

`main` parses the command line with clap. Three kinds of command are handled before a repository is resolved, and each returns at once.

`hook session-start`, `hook stop` and `hook tool-use` are run by an agent host. The first prints a short briefing at the start of a session. The second, `stop_hook`, runs at the end of a turn and may hold the agent to a sync when the wiki is behind a commit, once for each commit. The third, `tool_use_hook`, is the `PreToolUse` hook of both plugins. When a tool call works in another project that has a wiki, it tells a Claude Code agent once what CodeWiki knows of it. In the session's own project it gives a card of the wiki's note at an agent's first edit of a file, and a reminder of the search tools at its first search. The card asks a running backend who imports the file, within a short wait that `CODEWIKI_HOOK_BACKEND_MS` can change. Errors and panics are swallowed and the program exits with success. `sentry-test` sends one test error report, or panics on request. `agents` edits the list of folders closed to agents.

All other commands go through `commands::run`. Before it, `main` sets up logging: `serve` starts error reports and `backend.log`; every other command prints only warnings and errors. `run` resolves the repository root, loads the saved settings, then calls the wiki service or the index and prints text or, with `--json`, pretty JSON. `serve` hands over to the [[Serve Module]]. A failing command prints one line, `error:` and the plain-words `user_message()`, and exits with failure.

`check` runs every analysis for CI, prints text, SARIF or JUnit, and exits with status 1 when a finding reaches `--fail-on`. `approve` and `reject` apply or discard a proposal.

## Items

Modules:

- [[Agents Module]] — `codewiki agents`: the folders kept from coding agents.
- [[Commands Module (codewiki)]] — one handler for each subcommand that works on a repository, and the dispatch to them.
- [[Hook Module]] — the three hooks of a coding agent's lifecycle, `codewiki hook ...`, and what they share.
- [[Serve Module]] — `codewiki serve`: run the backend HTTP server.

Defined at the crate root:

- `struct Cli` — private struct; used by `run`.
- `enum Command` — private enum; used by `Cli`.
- `enum AgentsAction` — private enum; used by `Command`, `run`.
- `fn sentry_test(panic: bool) -> ExitCode` — `codewiki sentry-test`: one report through the same path an error or a panic of the backend takes.
- `fn main() -> ExitCode` — private function, returns `ExitCode`.

## Depends on

- [[cw-illustrate]] — uses `MAX_CALLOUTS`, `MAX_CALLOUT_TEXT`, `MAX_PICTURES`, `MAX_SOURCE`
- [[Lint Module]] — uses `CONCEPT_MAX_WORDS`, `INTEGRATION_MAX_WORDS`, `MAX_WORDS`, `MIN_WORDS`
- [[cw-telemetry]] — uses `DSN_ENV`, `init`, `send_test_report`, `sending`
- [[Agents Off Module]] — uses `refusal`, `repo_refusal`, `unreadable`
- [[Explanations Module]] — uses `DEFAULT_LIMIT`, `MAX_LIMIT`, `MAX_SECTION_WORDS`
- [[Hook Module]] — uses `HookEvent`, `run`
- [[Proposal Module]] — uses `get`, `list`
- [[NoteKind]] — uses `NoteKind`, `agent_sections`

## Used by

- [[Agents Module]] — from `run`
- [[Commands Module (codewiki)]] — from `run`

## Tested by

3 tests inline in the crate's source files.

- [[Tests of codewiki]]
- [[Tests of codewiki (hook.rs)]]

```sh
cargo test -p codewiki
```

## What the tests protect

Most checks run the real `codewiki` program as a child process; see [[Tests of codewiki]]. They hold in place these promises:

- A hook never fails and prints nothing on an error. The session-start briefing reaches an agent in a repository with or without a wiki, from a subfolder, in a worktree and with auto explaining on or off. An open stdin never holds the session.
- Silence where it is promised: a folder kept from agents, a parent or vault root that covers it, a broken list, a project with no notes, a linked worktree of another project, a path on another machine.
- The end-of-turn hook orders one sync for each commit and never a first wiki. The tool-use hook briefs once for another project that has a wiki, apart for a subagent, and gives no order to sync or write. A long write is briefed up to its cap.
- `agents` lists, adds and removes folders, names a duplicate, refuses to remove a child of a parent entry, and leaves a broken list alone.
- The `tests` and `impacted-tests` commands carry the suite note, only when a vault exists.
- The plugin files stay in step with the code: versions, hook timeouts, manifests, skill names, and the limits quoted in skill texts. The workspace carries no model engine.

What they leave unprotected: most analysis commands (`hotspots`, `risk`, `coverage`, `security`), the `check` output formats and its exit status, `approve` and `reject`, and `serve`, which has its own suite. Inside the crate's own source only the update report text is checked, so a change to what `print_report` shows beyond that text can go unnoticed.

## Gotchas

- The hooks must stay silent and succeed. Wrong arguments to `hook` also exit with success. `--help` and `--version` still print.
- The stop hook prints nothing unless it must hold the agent. Silence is also the answer for plan mode, a linked worktree, a closed folder, no wiki, an agent already held, or a commit judged before.
- The tool-use hook runs for Claude Code and Codex, but only Claude Code gets the other-project briefing. It says nothing for a folder with no wiki or a folder kept from agents. A state that cannot be saved means silence, or every call would repeat the text.
- The hook never starts a backend and never calls one on another machine or from a linked worktree. Its wait for a backend is short on purpose; on a busy machine a card can come without the list of importers.
- A folder closed to coding agents, or one that holds a closed folder, gets no briefing. So does any run where the list cannot be read.
- The hooks read stdin on a helper thread and wait one second: up to 64 KB for the first two, up to 8 MB for the tool-use hook.
- `agents` never overwrites a list it cannot read. Every action then fails.
- `sentry-test` fails with an error when error reports are off.
- `coverage --report` takes a path relative to where the command runs, not to `--repo`.
- `cw-illustrate` and `tempfile` are dev-dependencies only: the tests use the picture limits.
- Only the `cw-server` dependency carries a version next to its path, and it must follow the workspace version (0.10.0 now).

## See also

- [[_index]]
- [[Crate Dependency Flow]]
