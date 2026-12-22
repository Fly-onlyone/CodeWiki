---
tags: [core, codelore, module]
---

# Tool Use Module

> `codelore hook tool-use`: what an agent is told before a tool call.

## What it does

`codelore hook tool-use` runs before a coding agent's file or shell tool call. It gives the agent a little context from the wiki at the moment it matters. When the agent works in another project that has a wiki, it says so once. When the agent first edits a file of its own project, it gives a card: what the wiki's note says about that file. At the agent's first search, it reminds it of the search tools. It never refuses a call and never opens the index.

## Source

- `crates/codelore/src/hook/tool_use.rs` — module `codelore::hook::tool_use`

## How it works

`tool_use_hook` runs the cheap checks first. Claude Code with no `CLAUDE_PROJECT_DIR` ends at once. The input (up to 8 MB, because it holds a file's new text) must be a JSON object with a session id. `OwnCall::of` sorts the call into an edit with paths, a search, or other; Codex ends on other. `HookPlace::at` finds the place and ends if the folder is closed to agents.

For Claude Code, if the call's folder is another project, `other_project_hook` runs and the hook ends. It checks the closed list, marks the root as judged for this agent before any slow work, skips linked worktrees and the main checkout of the session's own worktree, and prints the briefing.

Otherwise `own_project_hook` runs, only when the project has a wiki and the owner's facts switch is on. For an edit, `edit_facts` resolves each path, skips files outside the project, in closed folders, in the vault, or already seen, and opens the wiki once for each root. Under the session's lock, `update` chooses again: a file with no note is kept as `none`, the first fifteen cards get full cards (three at most in a call), later files get one line. The state is kept before the backend is asked.

The backend is asked who imports each file, unless `backend_skipped` rules it out. `importers_from_backend` does this in a helper thread and waits for `backend_budget` in all: the default of `cl_wiki::briefing::BACKEND_BUDGET`, or the milliseconds in `CODELORE_HOOK_BACKEND_MS` (legacy name `CODEWIKI_HOOK_BACKEND_MS`). A file whose answer did not come in time gets a card without importers. A search gets `search_facts`. The result is printed as hook context and logged with sizes and time only.

## Items

- `pub(super) fn tool_use_hook(repo: &std::path::Path, agent: HookAgent)` — before a tool call of an agent in the session that started in `repo`. Two things, each for each agent of the session (`cl_core::hook_briefed`):
  1. Claude Code only: when the call works in another project that has a wiki, tell the agent what CodeLore knows of it (`other_project_hook`).
  2. Both hosts, in the session's own project when it has a wiki and the owner's switch is on (`cl_core::agent_facts`): at the agent's first edit of a file, a card of what the wiki's note says about it, and at its first search a reminder of the search tools (`own_project_hook`).
  Everything that is not a plain yes is silence: input that is no JSON object, a call with no session, a folder kept from coding agents, a switch that is off, a state that cannot be kept (or every call would say it again), and any error. It never refuses a call and never opens the index. The cheapest checks come first: a call that neither edits nor searches, on a host with no other-project briefing, ends before any file is read.
- `fn host_of(agent: HookAgent) -> cl_wiki::briefing::Host` — private function, returns `cl_wiki::briefing::Host`; called by `tool_use_hook`.
- `fn print_context(text: &str)` — print `text` as the context a `PreToolUse` hook adds to the call: the JSON both Claude Code and Codex read.
- `other_project_hook` — the call works in `root`, another project than the session's `own`: when it has a wiki and was not judged before for this agent, tell the agent what CodeLore knows of it. Silent for a folder kept from coding agents, a state that cannot be kept, a root another hook of the same moment kept first, a linked worktree, and any error. No git call is made before the last two checks.
- `enum OwnCall` — what a tool call is to the own-project part of the hook, told from the input alone, before any file is read.
- `struct Facts` — what the hook has to say about the session's own project, and what to log for it.
- `own_project_hook` — A call that edits or searches in the session's own project, which has a wiki, with the switch of `cl_core::agent_facts` read first and the session's state read once: an edit of a file gets the card of its note (once for each file and agent, three cards at most in one call, then one line each once the agent has had fifteen), and the first search of an agent gets the reminder of the search tools (once for each agent). A project with no wiki gets nothing, and nothing is kept for it.
- `search_facts` — the reminder of the search tools, when `agent` was not given it yet and the search works in the session's own project. It is kept before it is said, so a state that cannot be kept says nothing.
- `struct Edited` — A file the call edits, with what the wiki of its project says about it.
- `edit_facts` — the cards and lines for the files `paths` that the call edits. Files that are outside the session's project, in a folder kept from agents, in the vault, or already dealt with (`kept`) get nothing. A file no note describes gets nothing and is kept as such, so that its next edits end at the state check. Which file gets a card, a line or waits is chosen again under the session's lock, from the state as it is then, and kept in one write.
- `fn backend_skipped(own: &HookPlace, cards: &[&Edited]) -> bool` — whether the backend's part of a card is not asked for: the session works in a linked git worktree, a card is of a file of one, or the backend that is named is on another machine (it does not see this machine's folders). The last is told from `CODELORE_URL` and the app's settings, with no network call; a backend named by a loopback address is this machine's.
- `const BACKEND_BUDGET_VAR: &str` — the suffix of the variable that sets, in milliseconds, how long the hook waits for the backend's part of a card: `CODELORE_HOOK_BACKEND_MS`.
- `fn backend_budget() -> std::time::Duration` — how long the hook waits in all for the backend's part of a card: `cl_wiki::briefing::BACKEND_BUDGET`, or the milliseconds that `BACKEND_BUDGET_VAR` names. A busy machine can miss the default, and the card then comes without the importers; the tests that check the importers set a longer wait so that they do not depend on the machine's load.
- `fn backend_budget_in(env: impl Fn(&str) -> Option<String>) -> std::time::Duration` — `backend_budget`, with the environment read through `env`: the variable's `CODELORE_` name, else its legacy `CODEWIKI_` one.
- `importers_from_backend` — who imports each file `items` (the project's folder and the path below it), from the backend that already runs, within `budget` in all. Finds a backend and never starts one. A file whose answer did not arrive in time, or at all, has `None`.
- `backend_worker` — the work of `importers_from_backend`: find the backend, find the project in its list, and ask for the context of each file. `backend_skipped` has ruled out a backend on another machine before.
- `fn listed_id(listing: &serde_json::Value, root: &std::path::Path) -> Option<String>` — the id of the project at `root` in the backend's `GET /v1/repos` answer. Nothing is added to the list.

## Depends on

- [[Edit Module]] — uses `BACKEND_BUDGET`, `CARDS_PER_CALL`, `FULL_CARDS`, `FileNote`
- [[Hook Briefed Module]] — uses `CARD`, `LINE`, `NONE`, `SEARCH`
- [[Briefing Module]] — uses `Host`, `other_project`, `other_project_briefing`, `tool_place`
- [[Card Module]] — uses `Card`, `Importers`, `card_text`, `importers_of`
- [[Hook Log Module]] — uses `Entry`, `Kind`, `Part`, `record`
- [[Kept]] — uses `Kept`, `cards`, `file_seen`, `search_seen`
- [[cl-client]] — uses `encode`, `is_loopback_url`, `named_url`
- [[HookPlace]] — uses `HookPlace`, `at`, `in_worktree`

## Used by

- [[Hook Module]] — from `run`

## Tested by

1 test inline in `crates/codelore/src/hook/tool_use.rs`.

```sh
cargo test -p codelore hook::tool_use::
```

## What the tests protect

The one inline test checks how the wait for the backend is read: the legacy `CODEWIKI_HOOK_BACKEND_MS` still works, the `CODELORE_` name wins when both are set, and an empty value falls back to the default budget. That keeps old installs and scripts that set the old variable working.

Nothing else in this file is checked by a test here: which calls get a card, a line or a reminder, the limits of fifteen full cards and three a call, the silence on errors, the other-project briefing, `backend_skipped` and the thread that asks the backend. Those paths are reached only through other tests that run the hook, if any, and a failing one would not point at this file.

## Gotchas

- Silence is the answer to everything unclear, including a state that cannot be written, or every call would repeat the text.
- The state is written before the backend is asked, so a slow backend cannot cause the same card twice.
- The backend is never started and never called when it is on another machine or the session is in a linked worktree (`backend_skipped`); a loopback address counts as this machine.
- The wait for the backend is short by design. On a loaded machine it can be missed, and the card then comes without importers. `CODELORE_HOOK_BACKEND_MS` changes it for one run. Do not raise the default to fix a slow test: every edit pays it when a backend hangs.
- Cards, lines and reminders are kept for each agent, so a subagent gets its own.
- A file with no note is kept too, so its later edits stop at the state check; a note added later shows only in another session.
- Only Claude Code gets the other-project briefing; Codex names no project folder, so its `cwd` is taken from the input.

## See also

- [[_index]]
- [[codelore]]
