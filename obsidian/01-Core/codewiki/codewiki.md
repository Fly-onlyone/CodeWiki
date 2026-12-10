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

`hook session-start`, `hook stop` and `hook tool-use` are run by an agent host. The first prints a short briefing at the start of a session. The second, `stop_hook`, runs at the end of a turn and may hold the agent to a sync when the wiki is behind a commit, once for each commit. The third, `tool_use_hook`, is the `PreToolUse` hook of the Claude Code plugin. When a tool call works in another project that has a wiki, it tells the agent once what CodeWiki knows of it. Any error or panic is swallowed and the program exits with success, so a hook never breaks a session. `sentry-test` sends one test error report. `agents` edits the list of folders closed to agents. `serve` hands over to the [[Serve Module]], which runs the HTTP backend.

All other commands go through `run`. It resolves the repository root, loads the saved settings so the embedder chosen in the app is the one used here, then calls the wiki service or the index and prints the result as text or, with `--json`, as pretty JSON. `report_text` writes what an update did: notes written, kept, proposed, removed and adopted, and the lint warnings with one line for each rule that names the notes it hit. It then counts the explanations that are behind or missing. A behind note edited by hand gets its own line.

`check` runs every analysis for CI. It prints text, SARIF or JUnit, can write to a file, and exits with status 1 when a finding reaches `--fail-on`. `approve` and `reject` apply or discard a proposal.

Only `serve` sends error reports.

## Items

Modules:

- [[Serve Module]] — `codewiki serve`: run the backend HTTP server.

Defined at the crate root:

- `fn agents(action: AgentsAction, json: bool) -> ExitCode` — run `codewiki agents`. A list that cannot be read is reported, never overwritten, and every action then fails.
- `enum HookAgent` — the agent host that runs a hook.
- `fn hook_input() -> Option<serde_json::Value>` — the JSON an agent host pipes to a hook, or `None` when there is none: stdin is a terminal, empty, not JSON, or does not arrive within a second. The read runs on a helper thread so a host that keeps stdin open cannot hold the session start.
- `fn hook_input_up_to(limit: u64) -> Option<serde_json::Value>` — `hook_input` with room for `limit` bytes. A hook before a tool call receives the whole call, a file's new text included, and text cut short is no JSON.
- `struct HookPlace` — where a hook runs.
- `fn stop_hook(repo: &std::path::Path, agent: HookAgent)` — at the end of an agent's turn in the repository at `repo`: hold the agent to a sync when the wiki is behind a commit, once for each commit (`cw_wiki::briefing::stop`). It prints the JSON that makes Claude Code go on with a reason, and nothing in every other case: auto explaining is off, the host piped nothing in, the agent is already held by an order (`stop_hook_active`), plan mode, a linked worktree, a folder closed to agents, no wiki, or a commit that was judged before. Every failure is swallowed, and a commit that cannot be kept is not ordered for, or every turn would end in the same order.
- `fn tool_use_hook(repo: &std::path::Path, agent: HookAgent)` — before a tool call of an agent in the session that started in `repo`: when the call works in another project that has a wiki, tell the agent what CodeWiki knows of it, once for each agent of the session (`cw_core::hook_briefed`). Everything that is not a plain yes is silence: another host, input that is no JSON object, a call with no place, a place in the session's own project or in a folder with no wiki, a folder kept from coding agents (the session's or the other one), a project that was judged before, a state that cannot be kept (or every call would say it again), a linked worktree, and any error. The checks run cheapest first; nothing opens the index, and no git call is made before the last two.
- `fn session_start_hook(repo: &std::path::Path, agent: HookAgent)` — print the session-start briefing for the repository at `repo`. Every failure is swallowed: a hook must never break the agent's session.
- `fn report_text(report: &cw_wiki::Report) -> String` — the lines `codewiki update` prints for a run.
- `fn approve_everything(root: &std::path::Path) -> Vec<explanations::Decided>` — approve every proposal of the repository at `root` that waits, for the mode "approve everything", and index the notes they wrote. A proposal that cannot be approved stays for a person and is named on stderr. Returns the proposals it approved.
- `fn print_json(encoded: serde_json::Result<String>) -> Result<()>` — print a result encoded with `serde_json::to_string_pretty`.
- `fn sentry_test(panic: bool) -> ExitCode` — `codewiki sentry-test`: one report through the same path an error or a panic of the backend takes.
- `fn main() -> ExitCode` — private function, returns `ExitCode`; called by `tool_use_hook`.

And 6 more private items with no comment.

## Depends on

- [[cw-illustrate]] — uses `MAX_CALLOUTS`, `MAX_CALLOUT_TEXT`, `MAX_PICTURES`, `MAX_SOURCE`
- [[Agents Off Module]] — uses `add`, `blocking`, `covering`, `file`
- [[Briefing Module]] — uses `brief`, `explain_for`, `other_project`, `other_project_briefing`
- [[Explanations Module]] — uses `DEFAULT_LIMIT`, `Decided`, `MAX_LIMIT`, `MAX_SECTION_WORDS`
- [[Lint Module]] — uses `CONCEPT_MAX_WORDS`, `INTEGRATION_MAX_WORDS`, `MAX_WORDS`, `MIN_WORDS`
- [[Ci Module]] — uses `check`, `fails`, `to_junit`, `to_sarif`
- [[Gitintel Module]] — uses `change_risk`, `file_risk`, `hotspots`, `load`
- [[Service Module]] — uses `index_notes`, `is_stale`, `open_index`, `reindex`

## Tested by

3 tests inline in the crate's source files.

- [[Tests of codewiki]]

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
- The tool-use hook is for Claude Code only and says nothing for the session's own project, a folder with no wiki, a folder kept from agents, or a linked worktree of the same repository. A state that cannot be saved means silence, or every call would repeat the text.
- A folder closed to coding agents, or one that holds a closed folder, gets no briefing. So does any run where the list cannot be read.
- The hooks read stdin on a helper thread and wait one second: up to 64 KB for the first two, up to 8 MB for the tool-use hook, since a tool call can carry a whole file.
- `agents` never overwrites a list it cannot read. Every action then fails.
- `sentry-test` fails with an error when error reports are off.
- `coverage --report` takes a path relative to where the command runs, not to `--repo`.
- `cw-illustrate` is a dev-dependency only: the tests use its picture limits.
- The `cw-server` dependency carries a version next to its path, which must follow the workspace version.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
