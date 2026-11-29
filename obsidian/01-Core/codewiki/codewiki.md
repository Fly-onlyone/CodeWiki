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

`main` parses the command line with clap. Four kinds of command are handled before a repository is resolved.

`hook session-start` and `hook stop` are run by an agent host (`--agent claude-code` or `codex`). The first prints a short briefing at the start of a session. The second, `stop_hook`, runs at the end of an agent's turn and may hold the agent to a sync when the wiki is behind a commit, once for each commit. Any error or panic is swallowed and the program exits with success, so a hook never breaks a session. `sentry-test` sends one test error report. `agents` edits the list of folders closed to agents. `serve` hands over to the [[Serve Module]], which runs the HTTP backend.

All other commands go through `run`. It resolves the repository root, loads the saved settings so the embedder chosen in the app is the one used here, then calls the wiki service or the index for that command and prints the result as text or, with `--json`, as pretty JSON. `print_report` shows what an update did: notes written, kept, proposed, removed, and how many explanations may be behind or are still missing.

`check` runs every analysis for CI. It prints text, SARIF or JUnit, can write to a file, and exits with status 1 when a finding reaches `--fail-on`. `approve` and `reject` apply or discard a proposal and update the note's record in the vault.

Only `serve` sends error reports. Other commands log warnings and errors only.

The hooks find the project folder from `CLAUDE_PROJECT_DIR` when `--repo` is the default. `hook_input` reads the agent's JSON from stdin on a helper thread, only when auto explaining is on. `explain_for` then decides whether to ask the agent to explain waiting notes. In a linked worktree it only gives facts.

## Items

Modules:

- [[Serve Module]] — `codewiki serve`: run the backend HTTP server.

Defined at the crate root:

- `fn agents(action: AgentsAction, json: bool) -> ExitCode` — run `codewiki agents`. A list that cannot be read is reported, never overwritten, and every action then fails.
- `enum HookAgent` — the agent host that runs a hook.
- `fn hook_input() -> Option<serde_json::Value>` — the JSON an agent host pipes to a hook, or `None` when there is none: stdin is a terminal, empty, not JSON, or does not arrive within a second. The read runs on a helper thread so a host that keeps stdin open cannot hold the session start.
- `struct HookPlace` — where a hook runs.
- `fn stop_hook(repo: &std::path::Path, agent: HookAgent)` — at the end of an agent's turn in the repository at `repo`: hold the agent to a sync when the wiki is behind a commit, once for each commit (`cw_wiki::briefing::stop`). It prints the JSON that makes Claude Code go on with a reason, and nothing in every other case: auto explaining is off, the host piped nothing in, the agent is already held by an order (`stop_hook_active`), plan mode, a linked worktree, a folder closed to agents, no wiki, or a commit that was judged before. Every failure is swallowed, and a commit that cannot be kept is not ordered for, or every turn would end in the same order.
- `fn session_start_hook(repo: &std::path::Path, agent: HookAgent)` — print the session-start briefing for the repository at `repo`. Every failure is swallowed: a hook must never break the agent's session.
- `fn print_json(encoded: serde_json::Result<String>) -> Result<()>` — print a result encoded with `serde_json::to_string_pretty`.
- `fn sentry_test(panic: bool) -> ExitCode` — `codewiki sentry-test`: one report through the same path an error or a panic of the backend takes.
- `fn main() -> ExitCode` — private function, returns `ExitCode`.

And 6 more private items with no comment.

## Depends on

- [[cw-illustrate]] — uses `MAX_CALLOUTS`, `MAX_CALLOUT_TEXT`, `MAX_PICTURES`, `MAX_SOURCE`
- [[Agents Off Module]] — uses `add`, `blocking`, `covering`, `file`
- [[Lint Module]] — uses `CONCEPT_MAX_WORDS`, `INTEGRATION_MAX_WORDS`, `MAX_WORDS`, `MIN_WORDS`
- [[Ci Module]] — uses `check`, `fails`, `to_junit`, `to_sarif`
- [[Gitintel Module]] — uses `change_risk`, `file_risk`, `hotspots`, `load`
- [[Error]] — uses `Error`, `external`, `invalid`, `io`
- [[cw-telemetry]] — uses `DSN_ENV`, `init`, `send_test_report`, `sending`
- [[Briefing Module]] — uses `brief`, `explain_for`, `stop`, `vault_root`

## Gotchas

- The hooks must stay silent and succeed. Wrong arguments to `hook` also exit with success. `--help` and `--version` still print.
- The stop hook prints nothing unless it must hold the agent. Silence is also the answer for plan mode, a linked worktree, a closed folder, no wiki, an agent already held, or a commit judged before. A commit that cannot be recorded is not ordered for, or every turn would end in the same order.
- A folder closed to coding agents, or one that holds a closed folder, gets no briefing. So does any run where the list cannot be read.
- The hook reads stdin on a helper thread and waits one second, up to 64 KB. A host that keeps stdin open cannot hold up the session start.
- `agents` never overwrites a list it cannot read. Every action then fails.
- `sentry-test` fails with an error when error reports are off.
- `coverage --report` takes a path relative to where the command runs, not to `--repo`.
- This crate is the only one that links the whole engine: wiki, index, vault and server. The `cw-server` dependency carries a version next to its path, which must follow the workspace version.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
