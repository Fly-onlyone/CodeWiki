---
tags: [core, codewiki]
---

# HookPlace

> Where a hook runs.

## Source

- `crates/codewiki/src/hook.rs` — definition of `HookPlace`

## How it works

1. `session_start_hook` and `stop_hook` in [[Hook Module]] call `of`. `of` calls `at`.
2. `tool_use_hook` in [[Tool Use Module]] calls `at`. `at` calls `is_remote`, then `vault_root` (both in [[Briefing Module]]), then `data_dir` in [[Paths Module]], then `load`, then `blocking` (both in [[Agents Off Module]]).

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

Declared as `pub(super) struct HookPlace`.

Members:

- `pub(super) fn of(repo: &std::path::Path) -> Option<Self>` — the place of a hook run for the repository at `repo`. `None` when a hook must say nothing there: the folder cannot be found, it is closed to coding agents or holds a closed folder, or the list of closed folders cannot be read. When in doubt, say nothing.
- `pub(super) fn at(repo: &std::path::Path, cwd: Option<&str>) -> Option<Self>` — `Self::of`, with `cwd`, the folder the host's input says the session works in, for a host that names no project folder in the environment (Codex). Without either, the folder the hook runs in.
- `pub(super) fn in_worktree(&self) -> bool` — whether the session works in a linked git worktree. The session's own folder is asked first: a worktree inside the main checkout, with no vault of its own, finds the main checkout's vault as its root.

## Depends on

- [[Agents Off Module]] — uses `blocking`, `load`
- [[Briefing Module]] — uses `is_remote`, `vault_root`
- [[Paths Module]] — uses `data_dir`
- [[Git Module]] — uses `is_linked_worktree`

## Used by

- [[Tool Use Module]] — from `backend_skipped`, `edit_facts`, `other_project_hook`, `own_project_hook`
- [[Hook Module]] — from `session_start_hook`, `stop_hook`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[Hook Module]]
