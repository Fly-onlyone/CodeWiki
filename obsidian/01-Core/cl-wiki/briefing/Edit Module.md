---
tags: [core, cl-wiki, module]
---

# Edit Module

> What the wiki says about a file the agent is about to edit, and what an edit or a search is.

## What it does

A hook runs before a coding agent edits a file or searches. This module decides what such a call is and what the wiki can say about it. It finds which files an edit tool call is about to change, for Claude Code and for Codex. It tells whether a call is a search that CodeLore's tools could do better, and it writes the one-time reminder of those tools. It picks the best note for a file, and reads that note from the vault of the project without the index, so the hook stays fast.

## Source

- `crates/cl-wiki/src/briefing/edit.rs` — module `cl_wiki::briefing::edit`

## How it works

`edit_paths` reads the tool name and input of the hook call. Claude Code's `Edit`, `Write` and `NotebookEdit` carry a path. Codex's `apply_patch` carries patch text, and `patch_files` takes the paths of its `*** Update File:` headers, once each. `is_search` accepts `Grep` and `Glob`, and shell calls whose command line starts with a search program. `search_command` splits the line with `pieces`, skips leading `cd dir &&`, `NAME=value` and `&`, and tests the program word.

`resolve_file` makes a path absolute against the working folder and canonical for the part that exists. It gives `None` for a path on another machine. `repo_path` gives the path below the root with slashes. `OwnWiki::file_note` loads the vault, finds the notes that cite the file, and `choose_note` picks the one that says the most: a note that cites the whole file first, then fewest sources, then module, type, crate, then path. It marks the note stale when the file hash no longer matches.

## Items

- `pub const CARDS_PER_CALL: usize` — most full cards one tool call gets. The other files of the call stay unmarked and get theirs at their next edit.
- `pub const FULL_CARDS: usize` — how many full cards an agent gets. A file it edits after that gets one line.
- `pub const LINES_PER_CALL: usize` — most one-line notes one tool call gets, so that a patch of many files cannot flood the context. The other files stay unmarked.
- `pub const BACKEND_BUDGET: std::time::Duration` — how long the hook waits in all for the backend's part of a card.
- `pub const CLAUDE_TOOL_PREFIX: &str` — what the names of CodeLore's MCP tools start with on Claude Code: the plugin `codelore` and its server `codelore`.
- `pub const LEGACY_CLAUDE_TOOL_PREFIX: &str` — what they start with in the plugin installed before the rename, whose plugin and server are both still named `codewiki`.
- `pub fn claude_tool_prefix(legacy: bool) -> &'static str` — the prefix of the tools of the plugin that runs the hook: the old one when `legacy` (`cl_core::env::legacy_launch`).
- `pub fn edit_paths(host: Host, input: &serde_json::Value) -> Vec<String>` — the paths of the files the call in `input` is about to edit, as written (not resolved yet). Claude Code: `Edit` and `Write` carry `tool_input.file_path`, `NotebookEdit` `notebook_path`. Codex: `apply_patch` carries the patch text in `tool_input.command`, and the files are those of its `*** Update File:` headers. The Codex shapes are those of its source, read on 2026-12-10: `codex-rs/hooks/src/schema.rs` (`PreToolUseCommandInput`: `tool_name`, `tool_input` as a JSON value, `cwd`, an optional `agent_id`) and `codex-rs/core/src/tools/handlers/apply_patch.rs` (the tool is named `apply_patch` and its `tool_input` is `{"command": <patch text>}`). An added or deleted file has no card.
- `pub fn patch_files(patch: &str) -> Vec<String>` — the files a patch in the `apply_patch` format updates: the paths of its `*** Update File: <path>` headers, once each, in order. A line of a hunk starts with a space, `+` or `-`, so no hunk can fake a header.
- `pub fn is_search(input: &serde_json::Value) -> bool` — whether the call in `input` is a search an agent could make with CodeLore's tools: a `Grep` or `Glob` call, or a shell call (`Bash`, `PowerShell`; Codex's shell tools are named `Bash` in its hook input) whose command line starts with `rg`, `grep`, `find`, `findstr` or `Select-String` (`search_command`).
- `enum Piece` — one piece of a command line, as `search_command` reads it.
- `fn is_assignment(word: &str) -> bool` — whether `word` sets a variable for the command after it: `NAME=value`.
- `pub fn search_command(command: &str) -> bool` — whether the command line starts with a search program: its program word, in any case and with or without `.exe`, is `rg`, `grep`, `find`, `findstr` or `Select-String`. Before it, these are passed over: `cd <dir> &&` or `cd <dir>;`, variables set as `NAME=value`, and PowerShell's call operator `&`. Nothing after the program is read but the first argument of `find`: Windows' `find`, a filter or a counter, takes a switch (`/c`) or a quoted text first, and is no search of files.
- `pub fn search_reminder(host: Host, legacy: bool) -> String` — the reminder of the search tools, given once to an agent at its first search. It holds no facts of the repository. `legacy` names the tools of the plugin installed before the rename (`claude_tool_prefix`).
- `pub fn resolve_file(raw: &str, cwd: Option<&str>) -> Option<PathBuf>` — the absolute path of `raw`, a file path as a tool call wrote it, read against `cwd` when it is relative. The part of it that exists is made canonical, so that two spellings of one folder agree; a file not made yet keeps its name. `None` for a path on another machine, which the hook never looks up (the host may wait seconds for it), and for a relative path with no `cwd`.
- `pub fn repo_path(root: &Path, file: &Path) -> Option<String>` — the path of `file` below `root` as the manifest writes it, with `/` separators; `None` when `file` is not below `root`.
- `choose_note` — the note that says the most about the whole file `rel` among the notes that cite it, and the others: a note that cites the whole file before one that cites only symbols of it, then the one with the fewest sources, then a module note before a type note before a crate note, then by path. Maps, notes whose subject is gone and the home note do not count.
- `pub struct FileNote` — what the vault of the session's own project knows of one file.
- `pub fn in_vault(rel: &str) -> bool` — whether the path `rel` below a project (with `/`) is its vault folder or lies in it: the wiki itself, which no note describes. Nothing is read.
- `pub struct OwnWiki` — the wiki of a project, read from its vault without the index.

And 3 more items.

## Depends on

- [[VaultMeta]] — uses `VaultMeta`, `load`, `notes_for_source`
- [[Briefing Module]] — uses `Host`, `is_remote`
- [[cl-core]] — uses `VAULT_DIR`
- [[Error Module]] — uses `Result`
- [[Sources Module]] — uses `hash_holds`
- [[Query Module]] — uses `title_of`
- [[NoteEntry]] — uses `NoteEntry`

## Used by

- [[Own Project Tests Module]] — from `a_file_is_read_against_the_call_and_never_on_another_machine`, `a_file_that_changed_since_its_note_was_written_is_stale`, `a_note_of_the_whole_file_speaks_before_one_of_some_of_its_symbols`, `a_patch_gives_the_files_it_updates_once_and_in_order`
- [[Tool Use Module]] — from `Edited`, `backend_budget_in`, `edit_facts`, `of`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/git.rs`
- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cl-wiki --test git
cargo test -p codelore --test plugins
```

## What the tests protect

The tests that hold this code stand in the own project tests module, a test file beside the source, and the plugin test file holds one more fact. The first check patch parsing (each updated file once and in order, no hunk line posing as a header), which tools edit for each host, and which commands count as a search, including `cd dir &&`, variables, the call operator and Windows `find` used as a filter. They check the search reminder for both hosts and for the old plugin's tool names, and that a path is read against the call's folder and never on another machine. They check the order in which `choose_note` picks a note, and that `OwnWiki::file_note` answers from the vault alone, marks a note stale when the file changed, treats CRLF as the same file, trusts an empty hash, and gives nothing for a file in the vault or a vault with no notes.

The plugin test only checks that `LEGACY_CLAUDE_TOOL_PREFIX` has the form of the old plugin and server name. The git test file `crates/cl-wiki/tests/git.rs` is listed because it can reach this module through file dependencies. It calls no function of it and asserts nothing about it: it guards the questions a sync asks git.

Nothing runs the hook through a real agent. The Codex input shape is checked against what the code assumes, not against Codex itself.

Left unprotected: `BACKEND_BUDGET`, `CARDS_PER_CALL`, `FULL_CARDS` and `LINES_PER_CALL` are not asserted here; the tool-use hook uses them.

## Gotchas

- A new or deleted file has no card: only `Update File` headers count.
- Windows `find` with a switch or quoted text first is not a search of files.
- `search_command` reads at most 32 pieces, and no escapes, variables or nested shells.
- Paths on another machine are never looked up, because the host may wait seconds.
- A file that lies in the vault itself has no note.
- An empty recorded hash means the file was too large, so it is never called stale.
- A session started by the plugin from before the rename must name its tools with the old prefix, `mcp__plugin_codewiki_codewiki__`; `search_reminder` takes a `legacy` flag for that. Codex gets no prefix, so the flag changes nothing there.

## See also

- [[_index]]
- [[cl-wiki]]
