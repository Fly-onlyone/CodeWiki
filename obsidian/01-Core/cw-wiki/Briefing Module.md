---
tags: [core, cw-wiki, module]
---

# Briefing Module

> The briefing a coding agent is given when it starts a session.

## What it does

When a coding agent starts a session in a repository, this module builds the short plain-text briefing it is given. The briefing says whether a wiki exists, whether it is stale, how many proposals and unexplained notes wait, and which CodeWiki tools to call first. It also builds the text of the `PreToolUse` hook: when a tool call works in another project that has a wiki, the agent is told, with facts only, what CodeWiki knows of that project. It reads only the vault manifest and one git call, never the index, so a hook never waits on a scan or a backend.

## Source

- `crates/cw-wiki/src/briefing.rs` — module `cw_wiki::briefing`

## How it works

`vault_root` walks up from the start folder to the nearest folder that holds a vault, so a session opened in a subfolder still finds the wiki.

`brief` builds the session-start text. With no notes or no home note it says no wiki exists and points to `sync_wiki`. Otherwise it states the note count and the home note, compares the manifest's last indexed commit with git HEAD, counts pending proposals, and adds a line about waiting notes from `waiting_counts`. `waiting_parts` words its parentheses: notes behind the code, notes never explained and, only when some exist, notes without the section about their tests. It ends with a pointer to `get_overview` and `get_context`.

`explain_for` returns an order (`ClaudeCode` or `Codex`, each with a count) only when auto explaining is on, the session source is `startup`, `resume` or `clear`, and the session is neither in plan mode nor in a linked worktree. Otherwise it returns `Facts`. `launch_order` caps one agent at `MAX_LIMIT` (20) notes, so a larger count launches several agents. When the wiki is behind but no note waits, `sync_sentence` orders a sync.

`stop` serves the hook at the end of a turn. It answers `Stop::Silent` when there is no commit, the commit was judged before, or the vault has no wiki. It answers `Stop::Judged` when the wiki is not behind, and `Stop::Order` when it is.

For the tool-use hook, `tool_place` returns the folder a call works in. `other_project` returns that folder's vault root unless it is the session's own project. `other_project_briefing` builds facts that never ask for notes to be written, and `other_project_text` cuts them at the host's 10,000-character limit. The hook handlers in `crates/codewiki/src/main.rs` call all of these.

## Items

- `pub fn vault_root(start: &Path) -> Option<PathBuf>` — the nearest folder at or above `start` that holds a vault, so a session started in a subfolder still finds the repository's wiki.
- `review_for` — whether the briefing orders a review of the waiting proposals: only when the user chose auto review (`mode`, from `cw_core::proposal_review`), the session starts fresh (`startup`, `resume`, `clear`), it is not in plan mode and not in a linked worktree, as for `explain_for`.
- `pub fn brief(root: &Path, explain: Explain, review: Review) -> Result<Briefing>` — Plain-text briefing for an agent starting work in the repository at `root`: whether a wiki exists, where its home note is, whether it is behind `HEAD`, how many proposals wait for review, how many notes wait for an explanation, and which tools read it. The lines state facts; an agent host adds them to the session as context. The line about waiting notes is a fact too, and says so: an agent that took it as an order would spend its user's allowance on notes at the start of every session. It becomes an order for the batch the user chose only when the user turned auto explaining on (`cw_core::auto_explain`), the session starts fresh (startup, resume, clear), is not in plan mode and is not in a linked worktree; `explain` says which, see `explain_for`. The line about a wiki that is behind the code becomes an order in the same cases, when no note waits yet (`sync_sentence`). The line about proposals is a fact too, unless the user turned on auto review: then `review` adds a line that orders a review of those that wait (`review_for`), and nothing when none waits.
- `pub fn tool_place(input: &serde_json::Value) -> Option<PathBuf>` — the folder a tool call of an agent works in, from the JSON the host pipes to a `PreToolUse` hook: the file the call names (`tool_input.file_path`, `notebook_path`, `path`), else the folder the call runs in (`cwd`), which is all a shell command gives (commands are not parsed). A relative path is read against `cwd`. The folder is the nearest one that exists, canonical; `None` when the input names nothing usable.
- `pub fn is_remote(path: &str) -> bool` — whether `path` names another machine: it starts with two separators (`\\host\share`, `//host/share`, `\\?\UNC\host\share`, `\\.\device`), unless it is a drive in the long form (`\\?\D:\...`).
- `pub fn other_project(place: &Path, own_root: &Path) -> Option<PathBuf>` — the root of another project that has a wiki, when `place` lies in one: the vault root of `place`, unless `place` is in the session's own project (`own_root`, which has a wiki or not) or that root is the session's own. Both paths are canonical.
- `pub fn other_project_briefing(session: &Path, root: &Path) -> Result<Option<String>>` — `other_project_text` for the project at `root`, read from its vault. `None` when the vault holds no wiki yet (no notes, or no home note): a folder that only has the manifest folder is no project to tell about.
- `pub fn edit_paths(host: Host, input: &serde_json::Value) -> Vec<String>` — the paths of the files the call in `input` is about to edit, as written (not resolved yet). Claude Code: `Edit` and `Write` carry `tool_input.file_path`, `NotebookEdit` `notebook_path`. Codex: `apply_patch` carries the patch text in `tool_input.command`, and the files are those of its `*** Update File:` headers. The Codex shapes are those of its source, read on 2026-12-10: `codex-rs/hooks/src/schema.rs` (`PreToolUseCommandInput`: `tool_name`, `tool_input` as a JSON value, `cwd`, an optional `agent_id`) and `codex-rs/core/src/tools/handlers/apply_patch.rs` (the tool is named `apply_patch` and its `tool_input` is `{"command": <patch text>}`). An added or deleted file has no card.
- `pub fn patch_files(patch: &str) -> Vec<String>` — the files a patch in the `apply_patch` format updates: the paths of its `*** Update File: <path>` headers, once each, in order. A line of a hunk starts with a space, `+` or `-`, so no hunk can fake a header.
- `pub fn is_search(input: &serde_json::Value) -> bool` — whether the call in `input` is a search an agent could make with CodeWiki's tools: a `Grep` or `Glob` call, or a shell call (`Bash`, `PowerShell`; Codex's shell tools are named `Bash` in its hook input) whose command line starts with `rg`, `grep`, `find`, `findstr` or `Select-String` (`search_command`).
- `pub fn search_command(command: &str) -> bool` — whether the command line starts with a search program: its program word, in any case and with or without `.exe`, is `rg`, `grep`, `find`, `findstr` or `Select-String`. Before it, these are passed over: `cd <dir> &&` or `cd <dir>;`, variables set as `NAME=value`, and PowerShell's call operator `&`. Nothing after the program is read but the first argument of `find`: Windows' `find`, a filter or a counter, takes a switch (`/c`) or a quoted text first, and is no search of files.
- `pub fn search_reminder(host: Host) -> String` — the reminder of the search tools, given once to an agent at its first search. It holds no facts of the repository.
- `pub fn resolve_file(raw: &str, cwd: Option<&str>) -> Option<PathBuf>` — the absolute path of `raw`, a file path as a tool call wrote it, read against `cwd` when it is relative. The part of it that exists is made canonical, so that two spellings of one folder agree; a file not made yet keeps its name. `None` for a path on another machine, which the hook never looks up (the host may wait seconds for it), and for a relative path with no `cwd`.
- `pub fn repo_path(root: &Path, file: &Path) -> Option<String>` — the path of `file` below `root` as the manifest writes it, with `/` separators; `None` when `file` is not below `root`.
- `choose_note` — the note that says the most about the whole file `rel` among the notes that cite it, and the others: a note that cites the whole file before one that cites only symbols of it, then the one with the fewest sources, then a module note before a type note before a crate note, then by path. Maps, notes whose subject is gone and the home note do not count.
- `pub fn in_vault(rel: &str) -> bool` — whether the path `rel` below a project (with `/`) is its vault folder or lies in it: the wiki itself, which no note describes. Nothing is read.
- `pub fn importers_of(context: &serde_json::Value) -> Option<Importers>` — the importers in the backend's answer to `GET /v1/repos/{id}/context`; `None` when the answer is not the context of a file.
- `pub fn card_text(card: &Card) -> String` — the card for a file at an agent's first edit of it: the label line, a line when the note describes an older version of the file, the first paragraph of `What it does`, all of `Gotchas`, the names under `Tested by`, who imports the file, the other notes that cite it, a pointer to `read_note`, and the end line. Each line taken from the note is quoted with `> ` (`quoted`), under a heading line of the card's own. A section the note lacks is left out. At most `CARD_LIMIT` characters, the quote marks counted: `Tested by` is shortened first, then `Gotchas`, then the rest, the cut text ending with an ellipsis. The label line, the line about an older version and the end line are never cut.
- `pub fn line_text(file: &str, note_name: &str, note_text: &str) -> String` — what a file gets once its agent had `FULL_CARDS` cards: the label, and the first sentence of `What it does` in one quoted line under it. A note without that section gives the label alone.
- `pub fn stop(root: &Path, count: Count, seen: Option<&str>) -> Result<Stop>` — what the hook at the end of an agent's turn does in the repository at `root`: order a sync when the wiki is behind `HEAD`, once for each commit. `seen` is the commit a hook judged last (`cw_core::hook_head`), and `count` how many notes the user lets a session explain. A commit made in the session is the moment the wiki falls behind, and nothing else would start the sync that finds the notes behind the code and removes those of code that is gone: the session-start briefing is over by then. Changes that are not committed order nothing, or every turn of an edit would end in a sync. The caller decides whether an order may be given at all (auto explaining, plan mode, a linked worktree, a folder kept from agents); this only reads the vault's manifest and asks git. Its usual answer, `Stop::Silent` for a commit seen before, costs one `git` call.

And 50 more items.

Submodules: [[Own Project Tests Module]].

## Depends on

- [[Note Module]] — uses `GOTCHAS_SECTION`, `TESTED_BY_SECTION`, `WHAT_IT_DOES_SECTION`, `parse`
- [[VaultMeta]] — uses `VaultMeta`, `live_notes`, `load`, `notes_for_source`
- [[cw-core]] — uses `MANIFEST_DIR`, `VAULT_DIR`
- [[Hook Briefed Module]] — uses `folder_key`, `within`
- [[Proposal Module]] — uses `Proposal`, `list`
- [[Explanations Module]] — uses `MAX_LIMIT`, `waiting_counts`
- [[Git Module]] — uses `head_commit`, `vault_is_behind`
- [[Counts]] — uses `Counts`, `total`

## Used by

- [[Own Project Tests Module]] — from `a_card_starts_with_the_label_and_holds_what_the_note_says`, `a_file_is_read_against_the_call_and_never_on_another_machine`, `a_file_that_changed_since_its_note_was_written_is_stale`, `a_long_card_is_cut_at_the_cap_tested_by_first_then_gotchas`
- [[cw-wiki]] — from `a_folder_without_git_is_not_called_stale`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `a_review_is_ordered_only_for_auto_review_in_a_fresh_plain_session`, `a_review_is_ordered_only_for_proposals_no_reviewer_held`
- [[codewiki]] — from `Edited`, `at`, `backend_worker`, `edit_facts`

## Tested by

34 tests inline in `crates/cw-wiki/src/briefing.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`

```sh
cargo test -p cw-wiki --lib briefing::
cargo test -p cw-wiki --test briefing
```

## What the tests protect

The integration tests run against a real temporary git repository and a generated vault. They hold these promises:

- A repository with no wiki gets a briefing that points to `sync_wiki`. After a sync, the briefing names the home note and says the wiki is up to date, also after the wiki itself is committed, because that moves HEAD but no code.
- The briefing stays short. Its waiting-notes line counts what the explanation rules count, including notes that lack only the tests section. The text for another project carries the same counts but no order.
- When no note waits, the line is left out for every host.
- A wiki behind the code with no waiting note orders a sync, worded for each host. With notes waiting, the batch order is kept. The briefing remembers the commit it ordered for, and `stop` orders once for a commit, then stays silent.
- A commit that touches only ignored files changes nothing. `stop` is silent without a wiki or a commit.
- A folder without git is never called stale. A linked worktree is told from its main checkout. A note that waits to be retired does not count as live.

The inline unit tests pin the wording of the orders, the split over several agents, and how `tool_place`, `other_project` and remote paths are read.

Left unprotected: the hook handlers `session_start_hook`, `stop_hook` and `tool_use_hook` in `crates/codewiki/src/main.rs`, which decide whether an order may be given (auto explaining, plan mode, linked worktrees, folders closed to agents), and the 10,000-character cut against a real host.

## Gotchas

- The order to write notes is deliberately opt-in. Without it an agent might spend the user's usage allowance on notes at every session start.
- Sessions with source `compact` or `fork` get facts only, never an order.
- Linked worktrees never get the order, so parallel sessions do not all write notes at once.
- `stop` judges each commit once. The caller must keep the commit that `Judged` and `Order` carry, or every turn ends in the same order. Uncommitted edits order nothing.
- `stop` does not check auto explaining, plan mode, worktrees or closed folders. The caller must do that first.
- The other-project text is facts only, never an order, because nothing of that project is the session's to do. A folder holding only the manifest folder is no wiki, and gets no text.
- A path on another machine (`\\host\share`) is not a place for `other_project`.
- A count above 20 launches several agents in one message.
- `HOME_NOTE` is fixed as `_HOME.md`; a vault without that file counts as having no wiki.

## See also

- [[_index]]
- [[cw-wiki]]
