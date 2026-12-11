---
tags: [core, codewiki, module]
---

# Hook Module

> The three hooks of a coding agent's lifecycle, `codewiki hook ...`, and what they share.

## Source

- `crates/codewiki/src/hook.rs` — module `codewiki::hook`

## How it works

1. `tool_use_hook` in [[Tool Use Module]] calls `hook_input_up_to`.
2. `main` in [[codewiki]] calls `run`. `run` calls `session_start_hook`, then `stop_hook`, then `tool_use_hook` in [[Tool Use Module]], then `stats_hook`. `session_start_hook` calls `HookPlace::of` in [[HookPlace]], then `load` in [[Auto Explain Module]], then `load_in` in [[Proposal Review Module]], then `hook_input`, then `load_count` in [[Auto Explain Module]], then `explain_for` in [[Briefing Module]], and 3 more. `stop_hook` calls `HookPlace::of` in [[HookPlace]], then `load` in [[Auto Explain Module]], then `hook_input`, then `load` in [[Hook Head Module]], then `load_count` in [[Auto Explain Module]], then `stop` in [[Briefing Module]], and 1 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(crate) enum HookEvent` — internal enum; used by `Command`, `run`.
- `pub(crate) enum HookAgent` — the agent host that runs a hook.
- `fn hook_input() -> Option<serde_json::Value>` — the JSON an agent host pipes to a hook, or `None` when there is none: stdin is a terminal, empty, not JSON, or does not arrive within a second. The read runs on a helper thread so a host that keeps stdin open cannot hold the session start.
- `pub(super) fn hook_input_up_to(limit: u64) -> Option<serde_json::Value>` — `hook_input` with room for `limit` bytes. A hook before a tool call receives the whole call, a file's new text included, and text cut short is no JSON.
- [[HookPlace]] — where a hook runs.
- `fn stop_hook(repo: &std::path::Path, agent: HookAgent)` — at the end of an agent's turn in the repository at `repo`: hold the agent to a sync when the wiki is behind a commit, once for each commit (`cw_wiki::briefing::stop`). It prints the JSON that makes Claude Code go on with a reason, and nothing in every other case: auto explaining is off, the host piped nothing in, the agent is already held by an order (`stop_hook_active`), plan mode, a linked worktree, a folder closed to agents, no wiki, or a commit that was judged before. Every failure is swallowed, and a commit that cannot be kept is not ordered for, or every turn would end in the same order.
- `fn session_start_hook(repo: &std::path::Path, agent: HookAgent)` — print the session-start briefing for the repository at `repo`. Every failure is swallowed: a hook must never break the agent's session.
- `fn stats_hook()` — what `codewiki hook stats` prints: the totals of the local log (`cw_core::hook_log`).
- `pub(crate) fn run(event: HookEvent, repo: &std::path::Path)` — run a hook for the repository at `repo`.

Submodules: [[Tool Use Module]].

## Depends on

- [[Briefing Module]] — uses `brief`, `explain_for`, `review_for`, `stop`
- [[Auto Explain Module]] — uses `load`, `load_count`
- [[Hook Head Module]] — uses `load`, `save`
- [[Hook Log Module]] — uses `read_all`, `stats_text`
- [[HookPlace]] — uses `in_worktree`, `of`
- [[Tool Use Module]] — uses `tool_use_hook`
- [[Paths Module]] — uses `data_dir`
- [[Proposal Review Module]] — uses `load_in`

## Used by

- [[codewiki]] — from `Command`, `main`
- [[Tool Use Module]] — from `host_of`, `tool_use_hook`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
