---
tags: [core, codewiki, module]
---

# Tool Use Module

> `codewiki hook tool-use`: what an agent is told before a tool call.

## Source

- `crates/codewiki/src/hook/tool_use.rs` — module `codewiki::hook::tool_use`

## How it works

1. `run` in [[Hook Module]] calls `tool_use_hook`. `tool_use_hook` calls `host_of`, then `hook_input_up_to` in [[Hook Module]], then `OwnCall::of`, then `HookPlace::at` in [[HookPlace]], then `tool_place`, then `other_project` (both in [[Briefing Module]]), and 2 more. `OwnCall::of` calls `edit_paths`, then `is_search` (both in [[Edit Module]]).

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn tool_use_hook(repo: &std::path::Path, agent: HookAgent)` — before a tool call of an agent in the session that started in `repo`. Two things, each for each agent of the session (`cw_core::hook_briefed`):
  1. Claude Code only: when the call works in another project that has a wiki, tell the agent what CodeWiki knows of it (`other_project_hook`).
  2. Both hosts, in the session's own project when it has a wiki and the owner's switch is on (`cw_core::agent_facts`): at the agent's first edit of a file, a card of what the wiki's note says about it, and at its first search a reminder of the search tools (`own_project_hook`).
  Everything that is not a plain yes is silence: input that is no JSON object, a call with no session, a folder kept from coding agents, a switch that is off, a state that cannot be kept (or every call would say it again), and any error. It never refuses a call and never opens the index. The cheapest checks come first: a call that neither edits nor searches, on a host with no other-project briefing, ends before any file is read.
- `fn host_of(agent: HookAgent) -> cw_wiki::briefing::Host` — private function, returns `cw_wiki::briefing::Host`; called by `tool_use_hook`.
- `fn print_context(text: &str)` — print `text` as the context a `PreToolUse` hook adds to the call: the JSON both Claude Code and Codex read.
- `other_project_hook` — the call works in `root`, another project than the session's `own`: when it has a wiki and was not judged before for this agent, tell the agent what CodeWiki knows of it. Silent for a folder kept from coding agents, a state that cannot be kept, a root another hook of the same moment kept first, a linked worktree, and any error. No git call is made before the last two checks.
- `enum OwnCall` — what a tool call is to the own-project part of the hook, told from the input alone, before any file is read.
- `struct Facts` — what the hook has to say about the session's own project, and what to log for it.
- `own_project_hook` — A call that edits or searches in the session's own project, which has a wiki, with the switch of `cw_core::agent_facts` read first and the session's state read once: an edit of a file gets the card of its note (once for each file and agent, three cards at most in one call, then one line each once the agent has had fifteen), and the first search of an agent gets the reminder of the search tools (once for each agent). A project with no wiki gets nothing, and nothing is kept for it.
- `search_facts` — the reminder of the search tools, when `agent` was not given it yet and the search works in the session's own project. It is kept before it is said, so a state that cannot be kept says nothing.
- `struct Edited` — A file the call edits, with what the wiki of its project says about it.
- `edit_facts` — the cards and lines for the files `paths` that the call edits. Files that are outside the session's project, in a folder kept from agents, in the vault, or already dealt with (`kept`) get nothing. A file no note describes gets nothing and is kept as such, so that its next edits end at the state check. Which file gets a card, a line or waits is chosen again under the session's lock, from the state as it is then, and kept in one write.
- `fn backend_skipped(own: &HookPlace, cards: &[&Edited]) -> bool` — whether the backend's part of a card is not asked for: the session works in a linked git worktree, a card is of a file of one, or the backend that is named is on another machine (it does not see this machine's folders). The last is told from `CODEWIKI_URL` and the app's settings, with no network call; a backend named by a loopback address is this machine's.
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
- [[cw-client]] — uses `encode`, `is_loopback_url`, `named_url`
- [[HookPlace]] — uses `HookPlace`, `at`, `in_worktree`

## Used by

- [[Hook Module]] — from `run`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
