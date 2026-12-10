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
- `fn tool_use_hook(repo: &std::path::Path, agent: HookAgent)` — before a tool call of an agent in the session that started in `repo`. Two things, each for each agent of the session (`cw_core::hook_briefed`):
  1. Claude Code only: when the call works in another project that has a wiki, tell the agent what CodeWiki knows of it (`other_project_hook`).
  2. Both hosts, in the session's own project when it has a wiki and the owner's switch is on (`cw_core::agent_facts`): at the agent's first edit of a file, a card of what the wiki's note says about it, and at its first search a reminder of the search tools (`own_project_hook`).
  Everything that is not a plain yes is silence: input that is no JSON object, a call with no session, a folder kept from coding agents, a switch that is off, a state that cannot be kept (or every call would say it again), and any error. It never refuses a call and never opens the index. The cheapest checks come first: a call that neither edits nor searches, on a host with no other-project briefing, ends before any file is read.
- `fn print_context(text: &str)` — print `text` as the context a `PreToolUse` hook adds to the call: the JSON both Claude Code and Codex read.
- `other_project_hook` — the call works in `root`, another project than the session's `own`: when it has a wiki and was not judged before for this agent, tell the agent what CodeWiki knows of it. Silent for a folder kept from coding agents, a state that cannot be kept, a root another hook of the same moment kept first, a linked worktree, and any error. No git call is made before the last two checks.
- `enum OwnCall` — what a tool call is to the own-project part of the hook, told from the input alone, before any file is read.
- `own_project_hook` — A call that edits or searches in the session's own project, which has a wiki, with the switch of `cw_core::agent_facts` read first and the session's state read once: an edit of a file gets the card of its note (once for each file and agent, three cards at most in one call, then one line each once the agent has had fifteen), and the first search of an agent gets the reminder of the search tools (once for each agent). A project with no wiki gets nothing, and nothing is kept for it.
- `struct Edited` — A file the call edits, with what the wiki of its project says about it.
- `edit_facts` — the cards and lines for the files `paths` that the call edits. Files that are outside the session's project, in a folder kept from agents, in the vault, or already dealt with (`kept`) get nothing. A file no note describes gets nothing and is kept as such, so that its next edits end at the state check. Which file gets a card, a line or waits is chosen again under the session's lock, from the state as it is then, and kept in one write.
- `backend_worker` — the work of `importers_from_backend`: find the backend, find the project in its list, and ask for the context of each file. `backend_skipped` has ruled out a backend on another machine before.
- `fn listed_id(listing: &serde_json::Value, root: &std::path::Path) -> Option<String>` — the id of the project at `root` in the backend's `GET /v1/repos` answer. Nothing is added to the list.
- `fn stats_hook()` — what `codewiki hook stats` prints: the totals of the local log (`cw_core::hook_log`).
- `fn session_start_hook(repo: &std::path::Path, agent: HookAgent)` — print the session-start briefing for the repository at `repo`. Every failure is swallowed: a hook must never break the agent's session.
- `fn report_text(report: &cw_wiki::Report) -> String` — the lines `codewiki update` prints for a run.
- `fn sentry_test(panic: bool) -> ExitCode` — `codewiki sentry-test`: one report through the same path an error or a panic of the backend takes.
- `fn main() -> ExitCode` — private function, returns `ExitCode`; called by `other_project_hook`.

And 13 more items.

## Depends on

- [[Briefing Module]] — uses `BACKEND_BUDGET`, `CARDS_PER_CALL`, `Card`, `FULL_CARDS`
- [[Hook Briefed Module]] — uses `CARD`, `LINE`, `NONE`, `SEARCH`
- [[cw-illustrate]] — uses `MAX_CALLOUTS`, `MAX_CALLOUT_TEXT`, `MAX_PICTURES`, `MAX_SOURCE`
- [[Agents Off Module]] — uses `add`, `blocking`, `covering`, `file`
- [[Explanations Module]] — uses `DEFAULT_LIMIT`, `Decided`, `MAX_LIMIT`, `MAX_SECTION_WORDS`
- [[Hook Log Module]] — uses `Entry`, `Kind`, `Part`, `read_all`
- [[Lint Module]] — uses `CONCEPT_MAX_WORDS`, `INTEGRATION_MAX_WORDS`, `MAX_WORDS`, `MIN_WORDS`
- [[Ci Module]] — uses `check`, `fails`, `to_junit`, `to_sarif`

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
