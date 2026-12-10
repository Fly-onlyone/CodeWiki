---
tags: [core, codewiki-app, module]
---

# Live Module

> The live pages: one symbol, one file, search results, hotspots, the theme picker, a proposal, the result of a sync, the notes that wait for a coding agent, and Home, the page the app starts on.

## What it does

Most pages of the app are notes that the vault holds as Markdown files. Some things are not notes: one symbol, one file, search results, hotspots, a proposal, the result of a sync, the notes that wait for a coding agent, Home, and the offline page. The backend sends these as JSON. This module turns each JSON answer into a `Doc`, the page model that [[Doc Module]] and the doc view draw. Each page is a plain function from data to `Doc`, so it can be tested without a window.

## Source

- `crates/codewiki-app/src/live.rs` — module `codewiki_app::live`

## How it works

The app calls a page function after it has the backend's answer: `open_symbol` calls `symbol_page`, `run_search` calls `search_page`, `open_hotspots` calls `hotspots_page`, and `open_file` calls `file_page` with three answers: context, risk and radius. Home is built by `home_page` from a `HomeInput`, on every frame.

Small helpers read the JSON. `string` gives an empty text for a missing field, `list` an empty list for a missing array, and `number` a dash for null.

Search hits go through `hit_groups`, which sorts them under Notes, Symbols and Files. `hit_target` decides what a hit opens, and `plain_snippet` strips Markdown from a snippet.

`proposal_page` shows one review proposal as a diff, and says whether a sync or a coding agent proposed it. A retire proposal goes to `retire_page`, which warns that approving deletes the ticked notes.

`sync_page` shows what a sync did. When notes wait it adds stats for notes behind the code, never explained, and without the section about their tests, and an alert with the count. Notes behind but edited by hand are counted apart: no agent's queue lists them.

`waiting_page` shows the queue in the backend's order, each row with why it waits. `kept_by` checks the file system for folders kept from agents.

`home_page` puts the logo first. It adds an alert when a newer release waits, and another when the open repository has no wiki yet. The search block appears only when a project is listed. Then come the Open folder row and the Recent projects list, newest first.

Home's search filters that list in place. With a non-blank query the list is `home_matches`: projects whose name holds the query, then those whose folder matches it (`path_matches`, which uses `word_start` of the [[Find Module]]). The row at `highlight` is the one Enter opens. The Folder not found list is left out.

## Items

- `pub fn hit_groups(hits: &Value) -> Vec<(&'static str, Vec<HitTarget>)>` — the hits of `GET /search` that the app opens, under the heading of their kind, in the order of `HIT_GROUPS` and then of the backend's ranking. A kind with no hit has no group.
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
- `pub fn explanation_lines(explanation: &str, by: &str, behind: &[String]) -> Vec<String>` — what the details pane says about a note's explanation, a line for each string: who wrote it, and why it may be behind. `explanation` is the backend's word for where it stands. Nothing for a note no agent explains.
- `pub fn message_page(message: &str) -> Doc` — A page that only says something, such as that there is no wiki yet.
- `pub fn kept_by(entries: &[PathBuf], folder: &str) -> Kept` — how `entries` keep agents out of `folder`. A parent entry wins over the folder's own: removing the own entry would leave the folder kept. It looks at the file system (a link is followed), so the app works it out when Home's data is refreshed, never while a page is built.
- `pub fn home_has_search(listed: usize) -> bool` — whether Home shows its search field: when it lists any project, which the field filters. `listed` is how many it lists. The app asks too, before it gives the field the focus: a field that is not drawn would take the keys from everything.
- `pub fn home_page(home: &HomeInput) -> Doc` — the page the app starts on: a way to open a folder, and every registered repository, the ones opened most recently first.
- `home_matches` — the projects Home lists that `query` matches, ignoring case: those whose name holds it, then those whose folder matches it (`path_matches`), each in the order of the list (`by_recency`). None for a blank query.
- `pub fn offline_page(log: &str, logs: &str, remote: Option<&str>) -> Doc` — the page shown when no backend could be reached: that the app keeps looking for one, where its log is, and a button that tries again at once. `remote` is the address of the backend saved in the settings, when that is the one that did not answer. The app does not go back to a backend on this machine by itself, which would show other wikis or none; the page offers it.

And 22 more items.

## Depends on

- [[Doc Module]] — uses `Line`, `code`, `file`, `hint`
- [[Row]] — uses `Row`, `aside`, `code`, `detail`
- [[Doc]] — uses `Doc`, `heading`, `lead`, `new`
- [[Agents Off Module]] — uses `blocking`, `covering`, `normalize`
- [[Find Module]] — uses `word_start`
- [[Review Module]] — uses `held_in`
- [[Action]] — uses `Action`
- [[Count]] — uses `Count`

## Used by

- [[codewiki-app]] — from `AppView`, `agent_view_notice`, `connect`, `details`
- [[Suggestions]] — from `Suggestions`, `chosen`, `groups`, `show`
- [[Palette Module]] — from `agents_entry`
- [[Review View Module]] — from `empty_review`

## Tested by

49 tests inline in `crates/codewiki-app/src/live.rs`.

```sh
cargo test -p codewiki-app live::
```

## What the tests protect

The tests inline in this file build pages from JSON and plain structs, then read back the page's words, headings, tables and actions. No window or backend is needed.

What they hold in place:

- Home lists projects newest first, then the rest by name, and every row carries its remove button. The agent-access button follows the `Kept` state: keep out, let in, or a link to Settings when a parent or inner folder decides.
- `kept_by` tells an exact entry from a parent and from a folder inside, and a parent entry wins in either file order.
- `home_matches` puts name hits before folder hits, ignores case, matches a folder only where a word starts, has no cap, and gives nothing for a blank query. The highlight is clamped to the last row and shows only while filtering. Missing folders are hidden while filtering.
- Search hits open notes by their whole vault path, and an unknown hit kind is skipped. `plain_snippet` is checked on frontmatter, links, tables and cut-off text.
- Proposal, retire, sync, waiting and offline pages show the texts, counts and actions the app relies on, including the tests-section count.
- A thin JSON answer drops empty sections instead of failing.

What they leave unprotected: how the pages look when drawn, the app code that calls these functions, the highlight keys, and `kept_by` against a real file system with links.

## Gotchas

- Missing JSON fields never raise an error. They show as empty text or a dash. An old backend gives a thin page, not a crash.
- A search hit of a kind the app does not open gives `None` from `hit_target` and is skipped.
- A note row opens the note by its whole vault path. A bare folder path without `.md` is not found by the backend.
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
- [[codewiki-app]]
