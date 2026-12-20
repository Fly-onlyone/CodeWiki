---
tags: [core, cw-wiki, module]
---

# Briefing Module

> The briefing a coding agent is given when it starts a session.

## What it does

When a coding agent starts a session in a repository, this module builds the short plain-text briefing it is given. The briefing says whether a wiki exists, whether it is stale, how many proposals and unexplained notes wait, and which CodeLore tools to call first. It also builds the text of the `PreToolUse` hook: when a tool call works in another project that has a wiki, the agent is told, with facts only, what CodeLore knows of that project. A session that the plugin of before the rename started gets a notice that CodeWiki is now CodeLore. It reads only the vault manifest and one git call, never the index, so a hook never waits on a scan or a backend.

## Source

- `crates/cw-wiki/src/briefing.rs` — module `cw_wiki::briefing`

## How it works

`vault_root` walks up from the start folder to the nearest folder that holds a vault, so a session opened in a subfolder still finds the wiki.

`brief` builds the session-start text. With no notes or no home note it says no wiki exists and points to `sync_wiki`. Otherwise it states the count of live notes and the home note, compares the manifest's last indexed commit with git HEAD, counts pending proposals, and adds a line about waiting notes from `waiting_counts`. It ends with a pointer to `get_overview` and `get_context`.

When the user chose auto review, `review_for` gives `Review::ClaudeCode` or `Review::Codex`, and `review_sentence` adds an order to review the proposals no reviewer held yet. `explain_for` returns an order only when auto explaining is on, the session source is `startup`, `resume` or `clear`, and the session is neither in plan mode nor in a linked worktree. `launch_order` caps one agent at `MAX_LIMIT` (20) notes. When the wiki is behind but no note waits, `sync_sentence` orders a sync, and `ordered_head` carries the commit ordered for.

The `legacy` flag, set when the old plugin started the session, makes an order name that plugin's agents (`plugin_name`); `legacy_notice` tells how to bring the renamed plugin.

`stop` serves the end-of-turn hook: `Stop::Silent` with no commit, a commit judged before, or no wiki; `Stop::Judged` when the wiki is not behind; `Stop::Order` when it is.

For the tool-use hook, `tool_place` returns the folder a call works in, and refuses a path on another machine (`is_remote`). `other_project` gives that folder's vault root unless it is the session's own. `other_project_text` cuts the facts at 9,000 characters. The submodules `card` and `edit` build what the hook says at an edit or a search. The handlers in `crates/codelore/src/hook.rs` and `crates/codelore/src/hook/tool_use.rs` check closed folders, plan mode and worktrees first.

## Items

- `pub fn vault_root(start: &Path) -> Option<PathBuf>` — the nearest folder at or above `start` that holds a vault, so a session started in a subfolder still finds the repository's wiki.
- `fn plugin_agent(agent: &str, legacy: bool) -> String` — the plugin agent `agent`, qualified by `plugin_name`.
- `pub enum Host` — the agent host a briefing is for.
- `pub enum Explain` — what the line about waiting notes asks of the agent.
- `explain_for` — whether the waiting-notes line orders a batch: only when auto explaining is on, the session starts fresh (`startup`, `resume`, `clear`), it is not in plan mode and not in a linked worktree. `count` is how many notes the user chose (`cw_core::auto_explain::load_count`).
- `pub enum Review` — what the line about waiting proposals asks of the agent.
- `review_for` — whether the briefing orders a review of the waiting proposals: only when the user chose auto review (`mode`, from `cw_core::proposal_review`), the session starts fresh (`startup`, `resume`, `clear`), it is not in plan mode and not in a linked worktree, as for `explain_for`.
- `fn explain_sentence(explain: Explain, waiting: usize, legacy: bool) -> String` — the order or the fact that ends the line about the `waiting` notes.
- `fn sync_sentence(explain: Explain, legacy: bool) -> Option<String>` — the order that ends the line about a wiki that is behind the code, when no note waits yet: sync it, and explain what waits then. `None` when the line stays a fact. Which notes are behind the code, and which describe code that is gone, is only found by a sync. A session that starts after code changed, with every note explained at the last sync, has no waiting note to order a batch for, and without this order nothing would ever start that sync.
- `pub struct Briefing` — A briefing, and what it ordered.
- `pub fn legacy_notice(host: Host) -> String` — the lines a session started by the plugin installed before the rename gets after its briefing (`cw_core::env::legacy_launch`): that CodeWiki is now CodeLore, and how the host brings the renamed plugin. Quoted under a label that says it is information, as every text of a hook that is no order of the user's settings.
- `pub fn session_start(root: &Path, explain: Explain, review: Review) -> Result<String>` — `brief`, its text alone.
- `pub fn brief(root: &Path, explain: Explain, review: Review, legacy: bool) -> Result<Briefing>` — Plain-text briefing for an agent starting work in the repository at `root`: whether a wiki exists, where its home note is, whether it is behind `HEAD`, how many proposals wait for review, how many notes wait for an explanation, and which tools read it. The lines state facts; an agent host adds them to the session as context. The line about waiting notes is a fact too, and says so: an agent that took it as an order would spend its user's allowance on notes at the start of every session. It becomes an order for the batch the user chose only when the user turned auto explaining on (`cw_core::auto_explain`), the session starts fresh (startup, resume, clear), is not in plan mode and is not in a linked worktree; `explain` says which, see `explain_for`. The line about a wiki that is behind the code becomes an order in the same cases, when no note waits yet (`sync_sentence`). The line about proposals is a fact too, unless the user turned on auto review: then `review` adds a line that orders a review of those that wait (`review_for`), and nothing when none waits. `legacy` says that the plugin of before the rename started the session (`cw_core::env::legacy_launch`): an order then names that plugin's agents (`plugin_name`), the only ones its host has.
- `pub fn tool_place(input: &serde_json::Value) -> Option<PathBuf>` — the folder a tool call of an agent works in, from the JSON the host pipes to a `PreToolUse` hook: the file the call names (`tool_input.file_path`, `notebook_path`, `path`), else the folder the call runs in (`cwd`), which is all a shell command gives (commands are not parsed). A relative path is read against `cwd`. The folder is the nearest one that exists, canonical; `None` when the input names nothing usable.
- `pub fn is_remote(path: &str) -> bool` — whether `path` names another machine: it starts with two separators (`\\host\share`, `//host/share`, `\\?\UNC\host\share`, `\\.\device`), unless it is a drive in the long form (`\\?\D:\...`).
- `pub fn other_project(place: &Path, own_root: &Path) -> Option<PathBuf>` — the root of another project that has a wiki, when `place` lies in one: the vault root of `place`, unless `place` is in the session's own project (`own_root`, which has a wiki or not) or that root is the session's own. Both paths are canonical.
- `pub fn other_project_text(session: &Path, root: &Path, facts: &str) -> String` — what an agent is told when a tool call works in `root`, another project than the session's (`session`): facts only, no order. `facts` is the briefing of `root` without its closing line about tools, which is about the session's own project.
- `pub fn other_project_briefing(session: &Path, root: &Path) -> Result<Option<String>>` — `other_project_text` for the project at `root`, read from its vault. `None` when the vault holds no wiki yet (no notes, or no home note): a folder that only has the manifest folder is no project to tell about.
- `pub enum Stop` — what the hook at the end of an agent's turn does (`stop`).
- `pub fn stop(root: &Path, count: Count, seen: Option<&str>, legacy: bool) -> Result<Stop>` — what the hook at the end of an agent's turn does in the repository at `root`: order a sync when the wiki is behind `HEAD`, once for each commit. `seen` is the commit a hook judged last (`cw_core::hook_head`), and `count` how many notes the user lets a session explain. A commit made in the session is the moment the wiki falls behind, and nothing else would start the sync that finds the notes behind the code and removes those of code that is gone: the session-start briefing is over by then. Changes that are not committed order nothing, or every turn of an edit would end in a sync. The caller decides whether an order may be given at all (auto explaining, plan mode, a linked worktree, a folder kept from agents); this only reads the vault's manifest and asks git. Its usual answer, `Stop::Silent` for a commit seen before, costs one `git` call. `legacy` names the agents of the plugin of before the rename, as in `brief`.

And 11 more items.

Submodules: [[Card Module]], [[Edit Module]], [[Own Project Tests Module]].

## Depends on

- [[cw-core]] — uses `MANIFEST_DIR`, `VAULT_DIR`
- [[Hook Briefed Module]] — uses `folder_key`, `within`
- [[Proposal Module]] — uses `Proposal`, `list`
- [[Explanations Module]] — uses `MAX_LIMIT`, `waiting_counts`
- [[Git Module]] — uses `head_commit`, `vault_is_behind`
- [[VaultMeta]] — uses `live_notes`, `load`
- [[Counts]] — uses `Counts`, `total`
- [[Env Module]] — uses `plugin_name`

## Used by

- [[cw-wiki]] — from `a_folder_without_git_is_not_called_stale`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `a_review_is_ordered_only_for_auto_review_in_a_fresh_plain_session`, `a_review_is_ordered_only_for_proposals_no_reviewer_held`
- [[Tool Use Module]] — from `edit_facts`, `host_of`, `of`, `other_project_hook`
- [[Edit Module]] — from `edit_paths`, `resolve_file`, `search_reminder`
- [[Hook Module]] — from `session_start_hook`, `stop_hook`
- [[codelore]] — from `the_legacy_texts_name_the_old_plugin_and_the_renamed_one`
- [[Own Project Tests Module]] — from `the_legacy_notice_is_one_quoted_line_under_an_information_label`
- [[HookPlace]] — from `at`

## Tested by

15 tests inline in `crates/cw-wiki/src/briefing.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`

```sh
cargo test -p cw-wiki --lib briefing::tests::
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
```

## What the tests protect

The integration tests run against a real temporary git repository and a generated vault. They hold these promises:

- A repository with no wiki gets a briefing that points to `sync_wiki`. After a sync, the briefing names the home note and says the wiki is up to date, also after the wiki itself is committed. A folder without git is never called stale.
- The waiting-notes line counts what the explanation rules count, including notes that lack only the tests section. The text for another project carries the same counts but no order.
- A wiki behind the code with no waiting note orders a sync, worded for each host. A commit a sync would not read, such as an ignored folder, changes nothing. With notes waiting, the batch order is kept. `stop` orders once for a commit, stays silent for one it saw, and orders nothing without a wiki or a commit.
- The proposals line orders a review for each host, orders nothing when none waits, and skips held proposals. `review_for` orders only for auto review in a fresh, plain session.
- A linked worktree is told from its main checkout. A note waiting to be retired does not count as live. The briefing stays at five lines or fewer.

The inline tests pin the wording of the orders and how `tool_place`, `other_project` and remote paths are read. The plugin tests in `crates/codelore/tests/plugins.rs` check that the agents and skills the briefing names exist, that both plugins start the same hook commands with short timeouts, and that the legacy notice names the old and the renamed plugin.

Unprotected: the hook handlers' decisions (closed folders, plan mode, worktrees), the one-second stdin wait, and the cut against a real host.

## Gotchas

- The order to write notes is deliberately opt-in. Without it an agent might spend the user's usage allowance on notes at every session start.
- Sessions with source `compact` or `fork` get facts only, never an order.
- Linked worktrees never get the order, so parallel sessions do not all write notes at once.
- `stop` judges each commit once. The caller must keep the commit that `Judged` and `Order` carry, or every turn ends in the same order. Uncommitted edits order nothing.
- `stop` does not check auto explaining, plan mode, worktrees or closed folders. The caller must do that first.
- The other-project text is facts only, never an order. A folder holding only the manifest folder is no wiki, and gets no text.
- A path on another machine (`\\host\share`) is not a place for `other_project`, and the hook never looks it up.
- A count above 20 launches several agents in one message.
- A session started by the old plugin must be told the old agent names, or the order names agents its host does not have.
- `HOME_NOTE` is fixed as `_HOME.md`; a vault without that file counts as having no wiki.
- The plugin tests search `briefing.rs` for exact phrases such as the order to call `sync_wiki` once, so rewording an order can fail them.

## See also

- [[_index]]
- [[cw-wiki]]
