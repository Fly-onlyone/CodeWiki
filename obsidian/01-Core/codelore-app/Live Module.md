---
tags: [core, codelore-app, module]
---

# Live Module

> The live pages: one symbol, one file, search results, hotspots, the theme picker, a proposal, the result of a sync, the notes that wait for a coding agent, and Home, the page the app starts on.

## What it does

Most pages of the app are notes that the vault holds as Markdown files. Some things are not notes: one symbol, one file, search results, hotspots, a proposal, the result of a sync, the notes that wait for a coding agent, Home, and the offline page. The backend sends these as JSON. This module turns each JSON answer into a `Doc`, the page model that [[Doc Module]] and the doc view draw. Each page is a plain function from data to `Doc`, so it can be tested without a window. The alerts name the plugin command as `/codelore:write-notes`.

## Source

- `crates/codelore-app/src/live.rs` — module `codelore_app::live`

## How it works

The app calls a page function after it has the backend's answer: `open_symbol` calls `symbol_page`, `run_search` calls `search_page`, `open_hotspots` calls `hotspots_page`, and `open_file` calls `file_page` with three answers: context, risk and radius. Home is built by `home_page` from a `HomeInput`, on every frame.

Small helpers read the JSON. `string` gives an empty text for a missing field, `list` an empty list for a missing array, and `number` a dash for null. `section` adds a heading and rows only when there are rows.

Search hits go through `hit_groups`, which sorts them under Notes, Symbols and Files. `hit_target` decides what a hit opens; for a note it shows the snippet cleaned by `plain_snippet`, with the title cut from its start.

`proposal_page` shows one review proposal as a diff, and says whether a sync or a coding agent proposed it. A proposal that a reviewer agent held opens with a warning that says who held it and why. A retire proposal goes to `retire_page`, which warns that approving deletes the ticked notes.

`sync_page` shows what a sync did. When notes wait it adds stats for notes behind the code, never explained, and without the section about their tests, and an alert with the count. Notes behind but edited by hand are counted apart: no agent's queue lists them.

`waiting_page` shows the queue in the backend's order, each row with why it waits and whether an agent is writing it. A first alert says whether auto explaining is on and has a Settings button.

`home_page` puts the logo first, then alerts, the search block, the Open folder row and the Recent projects list, newest first. Home's search filters that list with `home_matches`: name hits first, then folder hits. The row at `highlight` is the one Enter opens.

## Items

- `fn list(value: &Value) -> Vec<&Value>` — private function, returns `Vec<&Value>`; called by `best_group`, `file_page`, `hit_groups`, `hotspots_page` and 5 more.
- `pub(crate) const WRITE_NOTES: &str` — the plugin's command that explains waiting notes, as the alerts name it. The line breaker may break after a `/`, which left "Run /" at a line's end in a narrow window; the invisible word joiner keeps the command whole. An alert's text cannot be selected, so it never reaches a clipboard.
- `pub fn hit_groups(hits: &Value) -> Vec<(&'static str, Vec<HitTarget>)>` — the hits of `GET /search` that the app opens, under the heading of their kind, in the order of `HIT_GROUPS` and then of the backend's ranking. A kind with no hit has no group.
- `pub fn best_group(hits: &Value, groups: &[(&'static str, Vec<HitTarget>)]) -> usize` — which of `groups`, made of `hits`, holds the best of them: the first one the app opens.
- `pub struct HitTarget` — what a search hit opens, and how a list names it.
- `pub fn hit_target(hit: &Value) -> Option<HitTarget>` — what `hit`, one result of `GET /search`, opens; `None` for a kind of hit the app does not open.
- `pub fn plain_snippet(snippet: &str) -> String` — the Markdown of a note's search snippet as plain text on one line: no frontmatter, heading or quote marks, list bullets, rules, table pipes, link brackets, code ticks or `**` emphasis. A snippet is a window of the note, with its lines kept (a text match) or flattened (the opening of a note only the embedder found), so a block or link it cuts off keeps its text.
- `pub fn symbol_page(detail: &Value) -> Doc` — one symbol: what it is, where it is, and what it touches.
- `pub fn search_page(query: &str, hits: &Value) -> Doc` — search results, grouped by what was found.
- `pub fn hotspots_page(rows: &Value) -> Doc` — the hotspot ranking.
- `pub fn file_page(context: &Value, risk: &Value, radius: &Value) -> Doc` — one file: risk, symbols, relations and notes.
- `pub fn proposal_page(detail: &Value) -> Doc` — one proposal for review.
- `pub fn review_empty_page() -> Doc` — the review page when no proposal waits.
- `pub fn sync_page(report: &Value) -> Doc` — what a sync did.
- `pub fn waiting_count(queue: Option<&Value>) -> u64` — how many notes wait for a coding agent, from the queue of `GET /explanations?all=true`: those behind the code and those never explained, and those that lack the section about their tests. 0 until the queue has been read.
- `pub fn waiting_page(queue: Option<&Value>, auto: Option<Count>) -> Doc` — the notes that wait for a coding agent to explain them, from the queue of `GET /explanations?all=true`, in the backend's order: those behind the code first. `None` while the queue is being read. `auto` says how many of them agents explain by themselves at the start of a session, or `None` while auto explaining is off.
- `pub fn agent_view_line(left_out: &[String]) -> String` — the line above a note in the agent view: what the view is, and what it leaves out of the note.
- `explanation_lines` — what the details pane says about a note's explanation, a line for each string: who wrote it, and why it may be behind. `explanation` is the backend's word for where it stands. Nothing for a note no agent explains. A note its owner `edited` waits in no agent's queue: what an agent wrote for it would only be a proposal.
- `pub fn message_page(message: &str) -> Doc` — A page that only says something, such as that there is no wiki yet.
- `pub fn offline_page(log: &str, logs: &str, remote: Option<&str>) -> Doc` — the page shown when no backend could be reached: that the app keeps looking for one, where its log is, and a button that tries again at once. `remote` is the address of the backend saved in the settings, when that is the one that did not answer. The app does not go back to a backend on this machine by itself, which would show other wikis or none; the page offers it.

And 15 more items.

Submodules: [[Home Module]].

## Depends on

- [[Doc Module]] — uses `Line`, `Row`, `code`, `detail`
- [[Doc]] — uses `Doc`, `heading`, `new`
- [[codelore-app]] — uses `WIKI_MAP`
- [[Names Module]] — uses `note_name`
- [[Review Module]] — uses `held_in`
- [[Count]] — uses `Count`
- [[Action]] — uses `Action`

## Used by

- [[codelore-app]] — from `agent_view_notice`, `connect`, `details`, `filter_notes`
- [[Suggestions]] — from `Suggestions`, `chosen`, `groups`, `rows`
- [[Suggest Module]] — from `fit`, `row_height`
- [[Review View Module]] — from `empty_review`

## Tested by

50 tests in `crates/codelore-app/src/live/tests/home.rs` and `crates/codelore-app/src/live/tests/mod.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app live::tests::home::
cargo test -p codelore-app live::tests::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests are in `crates/codelore-app/src/live/tests/mod.rs` and `crates/codelore-app/src/live/tests/home.rs`. They build pages from JSON and plain structs, then read back the words, headings, tables and actions. No window or backend is needed.

They hold these promises:

- File, symbol, search and hotspot pages show what the backend sent, link to it, and drop empty sections.
- Search hits open notes by their whole vault path, and an unknown kind of hit is skipped. `plain_snippet` is checked on frontmatter, links, tables and cut-off text.
- Proposal and retire pages say who proposed, who held it, and what approving does.
- The empty review page says which changes would wait there, and has no button row.
- The sync and waiting pages count notes behind, never explained and without their tests section, and keep the backend's order.
- The offline page offers to try again, to open the logs and, for a saved backend, to use the local one.
- Home lists recent projects first and the rest by name, each with a remove button. The agent button follows the `Kept` state, and `kept_by` lets a parent entry win.
- `home_matches` puts name hits before folder hits, matches a folder only where a word starts, has no cap and gives nothing for a blank query.

The file `crates/codelore-app/src/app/tests.rs` is listed as reaching this code, but it asserts nothing about these pages.

Unprotected: how the pages look when drawn, the app code that calls these functions, and `kept_by` against real links in a file system.

## Gotchas

- Missing JSON fields never raise an error. They show as empty text or a dash. An old backend gives a thin page, not a crash.
- A search hit of a kind the app does not open gives `None` from `hit_target` and is skipped.
- A note row opens the note by its whole vault path. A bare folder path without `.md` is not found by the backend.
- A search snippet is a window of the note, so it may start inside a wiki link. `unlink` then reads what stands before a closing `]]` that nothing opened as the end of that link: its alias, or what is left of its target. Without this the row would show stray brackets.
- `kept_by` reads the file system and follows links. Call it when Home's data is refreshed, never while a page is built, since Home is built every frame.
- A parent entry wins over a folder's own entry in `kept_by`, because removing the own entry would leave the folder kept.
- `waiting_count` is 0 until the queue has been read, and `waiting_page` takes `None` while it is being read.
- Home's search matches a folder path only where a folder name or a word in it starts with the query. A query with a slash matches anywhere.
- `home_matches` has no cap and gives nothing for a blank query. The page and the app's Enter and arrow keys both ask it, so they agree on the order.
- The highlight shows only while the list is filtered. Past the last row it falls back to the last.
- A linked worktree has no row of its own. It shows only as a count on its project, or while it is the open repository.
- The offline page does not return to a backend on this machine by itself.

## See also

- [[_index]]
- [[codelore-app]]
