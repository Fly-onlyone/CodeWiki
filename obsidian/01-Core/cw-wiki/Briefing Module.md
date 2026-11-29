---
tags: [core, cw-wiki, module]
---

# Briefing Module

> The briefing a coding agent is given when it starts a session.

## What it does

When a coding agent starts a session in a repository, this module builds the short plain-text briefing it is given. The briefing says whether a wiki exists, whether it is stale, how many proposals and unexplained notes wait, and which CodeWiki tools to call first. It reads only the vault manifest and one git call, never the index, so a session start never waits on a scan or a backend.

## Source

- `crates/cw-wiki/src/briefing.rs` — module `cw_wiki::briefing`

## How it works

`vault_root` walks up from the start folder to find the nearest folder that holds a vault, so a session opened in a subfolder still finds the wiki.

`brief` builds the session-start text (`session_start` returns it alone):

- If the vault has no notes or no home note, it says no wiki exists and points to the `sync_wiki` tool.
- Otherwise it states the note count (`live_notes`, so notes kept after their code is gone are not counted) and the home note.
- It compares the manifest's last indexed commit with git HEAD (`head_commit`, `vault_is_behind`): no HEAD, up to date, or stale with both short commit ids.
- It counts pending proposals and adds a line about waiting notes (`waiting_counts`).
- It ends with a pointer to `get_overview` and `get_context`.

The waiting-notes line ends with a sentence from `explain_sentence`. `explain_for` returns an order (`ClaudeCode` or `Codex`, each with a [[Count]]) only when auto explaining is on, the session source is `startup`, `resume` or `clear`, and the session is neither in plan mode nor in a linked worktree. Otherwise it returns `Facts`. For Claude Code the order tells the agent to launch the `codewiki:note-writer` agent in the background. `launch_order` caps one agent at `MAX_LIMIT` (20) notes, so a larger count launches several agents. For Codex the order names the `write-notes` skill. When the wiki is behind but no note waits, `sync_sentence` orders a sync.

`stop` serves the hook at the end of an agent's turn. It reads HEAD with one git call. It answers `Stop::Silent` when there is no commit, the commit was judged before (`seen`), or the vault has no notes or home note. It answers `Stop::Judged` when the wiki is not behind, and `Stop::Order` with a reason from `stop_reason` when it is: call `sync_wiki` once, then launch the note-writer agents.

## Items

- `const HOME_NOTE: &str` — name of the vault's home note.
- `pub fn vault_root(start: &Path) -> Option<PathBuf>` — the nearest folder at or above `start` that holds a vault, so a session started in a subfolder still finds the repository's wiki.
- `fn short(commit: &str) -> &str` — private function, returns `&str`; called by `brief`, `stop_reason`.
- `pub enum Host` — the agent host a briefing is for.
- `pub enum Explain` — what the line about waiting notes asks of the agent.
- `explain_for` — whether the waiting-notes line orders a batch: only when auto explaining is on, the session starts fresh (`startup`, `resume`, `clear`), it is not in plan mode and not in a linked worktree. `count` is how many notes the user chose (`cw_core::auto_explain::load_count`).
- `fn launch_order(notes: usize) -> String` — how many plugin agents explain `notes` notes, and what each is told: an agent is lent at most one queue's worth, `MAX_LIMIT` notes, so a larger count takes several agents, all launched at once. `MAX_LIMIT`: crate::explanations::MAX_LIMIT.
- `fn explain_sentence(explain: Explain, waiting: usize) -> String` — the order or the fact that ends the line about the `waiting` notes.
- `fn sync_sentence(explain: Explain) -> Option<String>` — the order that ends the line about a wiki that is behind the code, when no note waits yet: sync it, and explain what waits then. `None` when the line stays a fact. Which notes are behind the code, and which describe code that is gone, is only found by a sync. A session that starts after code changed, with every note explained at the last sync, has no waiting note to order a batch for, and without this order nothing would ever start that sync.
- `pub struct Briefing` — A briefing, and what it ordered.
- `pub fn session_start(root: &Path, explain: Explain) -> Result<String>` — `brief`, its text alone.
- `pub fn brief(root: &Path, explain: Explain) -> Result<Briefing>` — Plain-text briefing for an agent starting work in the repository at `root`: whether a wiki exists, where its home note is, whether it is behind `HEAD`, how many proposals wait for review, how many notes wait for an explanation, and which tools read it. The lines state facts; an agent host adds them to the session as context. The line about waiting notes is a fact too, and says so: an agent that took it as an order would spend its user's allowance on notes at the start of every session. It becomes an order for the batch the user chose only when the user turned auto explaining on (`cw_core::auto_explain`), the session starts fresh (startup, resume, clear), is not in plan mode and is not in a linked worktree; `explain` says which, see `explain_for`. The line about a wiki that is behind the code becomes an order in the same cases, when no note waits yet (`sync_sentence`).
- `pub enum Stop` — what the hook at the end of an agent's turn does (`stop`).
- `fn stop_launch(count: Count) -> String` — how the order of `stop` tells the agent to launch the plugin agents for the notes a sync left waiting. Their number is known only from the sync's answer, so unlike `launch_order` this gives the rule, not the shares.
- `fn stop_reason(at: Option<&str>, head: &str, count: Count) -> String` — what Claude Code's agent is held to at the end of a turn, when the wiki generated at commit `at` is behind `head`.
- `pub fn stop(root: &Path, count: Count, seen: Option<&str>) -> Result<Stop>` — what the hook at the end of an agent's turn does in the repository at `root`: order a sync when the wiki is behind `HEAD`, once for each commit. `seen` is the commit a hook judged last (`cw_core::hook_head`), and `count` how many notes the user lets a session explain. A commit made in the session is the moment the wiki falls behind, and nothing else would start the sync that finds the notes behind the code and removes those of code that is gone: the session-start briefing is over by then. Changes that are not committed order nothing, or every turn of an edit would end in a sync. The caller decides whether an order may be given at all (auto explaining, plan mode, a linked worktree, a folder kept from agents); this only reads the vault's manifest and asks git. Its usual answer, `Stop::Silent` for a commit seen before, costs one `git` call.

## Depends on

- [[cw-core]] — uses `MANIFEST_DIR`, `VAULT_DIR`
- [[Explanations Module]] — uses `MAX_LIMIT`, `waiting_counts`
- [[Git Module]] — uses `head_commit`, `vault_is_behind`
- [[VaultMeta]] — uses `live_notes`, `load`
- [[Error Module]] — uses `Result`
- [[Proposal Module]] — uses `list`
- [[Count]] — uses `Count`
- [[Counts]] — uses `total`

## Used by

- [[cw-wiki]] — from `a_folder_without_git_is_not_called_stale`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `a_wiki_behind_the_code_with_no_note_waiting_orders_a_sync`, `a_wiki_behind_the_code_with_notes_waiting_keeps_the_batch_order`
- [[codewiki]] — from `of`, `session_start_hook`, `stop_hook`

## Gotchas

- The order to write notes is deliberately opt-in. Without it an agent might spend the user's usage allowance on notes at every session start.
- Sessions with source `compact` or `fork` get facts only, never an order.
- Linked worktrees never get the order, so parallel sessions do not all write notes at once.
- `stop` judges each commit once. The caller must keep the commit that `Judged` and `Order` carry, or every turn ends in the same order. Uncommitted edits order nothing.
- `stop` does not check auto explaining, plan mode, worktrees or closed folders. The caller must do that first.
- A count above 20 launches several agents in one message.
- The commit is shortened to 10 characters, and a missing manifest commit shows as unknown.
- `HOME_NOTE` is fixed as `_HOME.md`; a vault without that file counts as having no wiki.

## See also

- [[_index]]
- [[cw-wiki]]
