---
tags: [core, codelore, module]
---

# Hook Module

> The three hooks of a coding agent's lifecycle, `codelore hook ...`, and what they share.

## What it does

A coding agent host such as Claude Code or Codex can run a command at set points of a session. This module is what those commands run: `codelore hook session-start`, `stop`, `tool-use` and `stats`. They give the agent a briefing about the wiki, hold it to a sync when the wiki is behind a commit, and (in [[Tool Use Module]]) tell it what the wiki says about a file before an edit. They also hold the code the hooks share.

## Source

- `crates/codelore/src/hook.rs` — module `codelore::hook`

## How it works

`run` picks the handler by event. Each hook first asks [[HookPlace]] where it runs. That finds the project folder, the folder with the wiki, the owner's data folder and the list of kept folders. It returns nothing, and the hook then says nothing, when the folder cannot be found, is kept from agents, or the kept list cannot be read.

`session_start_hook` reads the owner's auto explain and proposal review switches, reads the host's input only when one of them is on, and works out whether to order a batch of notes or a review. A linked worktree never gets an order. It prints the briefing, and saves the commit it ordered for. When the session was started through the old `codewiki` command (`legacy_launch`), the orders name the old plugin's agents and a notice about the rename follows the briefing.

`stop_hook` runs only for Claude Code at the end of a turn. When auto explaining is on and the wiki is behind a commit not yet judged, it prints a block decision with a reason, once per commit. It stays silent in plan mode, when already held, or in a worktree.

`hook_input` reads the JSON the host pipes in, on a helper thread, with a one second wait.

## Items

- `pub(crate) enum HookEvent` — internal enum; used by `Command`, `run`.
- `pub(crate) enum HookAgent` — the agent host that runs a hook.
- `fn hook_input() -> Option<serde_json::Value>` — the JSON an agent host pipes to a hook, or `None` when there is none: stdin is a terminal, empty, not JSON, or does not arrive within a second. The read runs on a helper thread so a host that keeps stdin open cannot hold the session start.
- `pub(super) fn hook_input_up_to(limit: u64) -> Option<serde_json::Value>` — `hook_input` with room for `limit` bytes. A hook before a tool call receives the whole call, a file's new text included, and text cut short is no JSON.
- [[HookPlace]] — where a hook runs.
- `fn stop_hook(repo: &std::path::Path, agent: HookAgent)` — at the end of an agent's turn in the repository at `repo`: hold the agent to a sync when the wiki is behind a commit, once for each commit (`cl_wiki::briefing::stop`). It prints the JSON that makes Claude Code go on with a reason, and nothing in every other case: auto explaining is off, the host piped nothing in, the agent is already held by an order (`stop_hook_active`), plan mode, a linked worktree, a folder closed to agents, no wiki, or a commit that was judged before. Every failure is swallowed, and a commit that cannot be kept is not ordered for, or every turn would end in the same order.
- `fn session_start_hook(repo: &std::path::Path, agent: HookAgent)` — print the session-start briefing for the repository at `repo`. Every failure is swallowed: a hook must never break the agent's session.
- `fn stats_hook()` — what `codelore hook stats` prints: the totals of the local log (`cl_core::hook_log`).
- `pub(crate) fn run(event: HookEvent, repo: &std::path::Path)` — run a hook for the repository at `repo`.

Submodules: [[Tool Use Module]].

## Depends on

- [[Briefing Module]] — uses `brief`, `explain_for`, `legacy_notice`, `review_for`
- [[Auto Explain Module]] — uses `load`, `load_count`
- [[Hook Head Module]] — uses `load`, `save`
- [[Hook Log Module]] — uses `read_all`, `stats_text`
- [[HookPlace]] — uses `in_worktree`, `of`
- [[Env Module]] — uses `legacy_launch`
- [[Paths Module]] — uses `data_dir`
- [[Proposal Review Module]] — uses `load_in`

## Used by

- [[codelore]] — from `Command`, `main`
- [[Tool Use Module]] — from `host_of`, `tool_use_hook`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- A hook must never break a session: every failure is swallowed, and the answer is silence.
- `hook_input` gives up after one second, so a host that keeps stdin open cannot hold the session start. A too long input is drained and dropped, since cut text is not JSON.
- The stop order is saved before it prints. If the save fails, nothing prints, or every turn would end in the same order.
- With no project folder given, Claude Code's environment variable names it; Codex gives its working folder in the input, and remote folders are never looked up.

## See also

- [[_index]]
- [[codelore]]
