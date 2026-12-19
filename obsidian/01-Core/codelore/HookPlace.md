---
tags: [core, codelore]
---

# HookPlace

> Where a hook runs.

## What it does

`HookPlace` answers one question for every `codelore hook ...` run: where am I, and may I speak here? A hook is a small command that a coding agent (Claude Code or Codex) runs at session start, at the end of a turn, and before a tool call. It prints text that goes into the agent's context. `HookPlace` finds the project folder, the folder that holds its wiki, and the user's switches, and it refuses (returns `None`) when the hook must stay silent.

## Source

- `crates/codelore/src/hook.rs` — definition of `HookPlace`

## How it works

`HookPlace::at` picks the start folder. When the repository argument is `.`, it takes `CLAUDE_PROJECT_DIR` from the environment if set. Otherwise it takes the `cwd` that the host put in its JSON input (Codex names no project folder). That `cwd` is used only when it is absolute, not blank, and not a path on another machine (`is_remote`), because looking up such a path can stall the host for seconds. With neither, it uses the folder the hook runs in. Any other repository argument is used as given.

The start folder is canonicalized; failure gives `None`. Then `vault_root` looks for a wiki at or above it. `root` is that vault's folder, or `start` when there is none, and `wiki` records which. Next the data folder and the list of folders closed to agents are loaded. If the list cannot be read, or `start` or `root` is blocked by it (a listed folder, a parent of one, or a folder that holds one), the result is `None`.

`of` is `at` with no `cwd`. `in_worktree` asks git whether `start` is a linked worktree, and also whether `root` is one when it differs from `start`. This catches a worktree nested in the main checkout that has no vault of its own and so borrows the checkout's vault. The session-start and stop hooks use it to downgrade an order to plain facts, and the tool-use hook uses it to pick the right vault.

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

No test file reaches this code within three steps.

## Gotchas

- `None` means silence, not error. Every failure path returns `None` so a hook never breaks the agent's session: when in doubt, say nothing.
- `root` may sit above `start`. Code that keeps state (such as the last judged commit) must key it on `root`, not `start`.
- `wiki` is false when `root` is only `start` for want of a vault; do not read notes then.
- `cwd` from the host input is ignored for a non-absolute or remote path, and it only applies when the repository argument is `.`.
- `CLAUDE_PROJECT_DIR` wins over `cwd`; tests remove it from the environment so the developer's own value cannot leak in.

## See also

- [[_index]]
- [[Hook Module]]
