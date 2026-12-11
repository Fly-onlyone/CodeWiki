---
tags: [core, cw-wiki, module]
---

# Edit Module

> What the wiki says about a file the agent is about to edit, and what an edit or a search is.

## Source

- `crates/cw-wiki/src/briefing/edit.rs` — module `cw_wiki::briefing::edit`

## How it works

1. `OwnCall::of` in [[Tool Use Module]] and `each_host_has_its_own_tools_that_edit` in [[Own Project Tests Module]] call `edit_paths`.
2. `OwnCall::of` in [[Tool Use Module]] and `a_search_is_a_search_tool_or_a_command_that_starts_with_one` in [[Own Project Tests Module]] call `is_search`.
3. `search_facts` in [[Tool Use Module]] and `the_search_reminder_names_both_tools_and_says_it_is_information` in [[Own Project Tests Module]] call `search_reminder`.
4. `edit_facts` in [[Tool Use Module]] and `a_file_is_read_against_the_call_and_never_on_another_machine` in [[Own Project Tests Module]] call `resolve_file`. `resolve_file` calls `is_remote` in [[Briefing Module]].
5. `edit_facts` in [[Tool Use Module]] and `a_file_is_read_against_the_call_and_never_on_another_machine` in [[Own Project Tests Module]] call `repo_path`.

5 more entry points: `OwnWiki::open`, `patch_files`, `search_command`, `choose_note`, `in_vault`.

## Items

- `pub const CARDS_PER_CALL: usize` — most full cards one tool call gets. The other files of the call stay unmarked and get theirs at their next edit.
- `pub const FULL_CARDS: usize` — how many full cards an agent gets. A file it edits after that gets one line.
- `pub const LINES_PER_CALL: usize` — most one-line notes one tool call gets, so that a patch of many files cannot flood the context. The other files stay unmarked.
- `pub const BACKEND_BUDGET: std::time::Duration` — how long the hook waits in all for the backend's part of a card.
- `pub fn edit_paths(host: Host, input: &serde_json::Value) -> Vec<String>` — the paths of the files the call in `input` is about to edit, as written (not resolved yet). Claude Code: `Edit` and `Write` carry `tool_input.file_path`, `NotebookEdit` `notebook_path`. Codex: `apply_patch` carries the patch text in `tool_input.command`, and the files are those of its `*** Update File:` headers. The Codex shapes are those of its source, read on 2026-12-10: `codex-rs/hooks/src/schema.rs` (`PreToolUseCommandInput`: `tool_name`, `tool_input` as a JSON value, `cwd`, an optional `agent_id`) and `codex-rs/core/src/tools/handlers/apply_patch.rs` (the tool is named `apply_patch` and its `tool_input` is `{"command": <patch text>}`). An added or deleted file has no card.
- `pub fn patch_files(patch: &str) -> Vec<String>` — the files a patch in the `apply_patch` format updates: the paths of its `*** Update File: <path>` headers, once each, in order. A line of a hunk starts with a space, `+` or `-`, so no hunk can fake a header.
- `pub fn is_search(input: &serde_json::Value) -> bool` — whether the call in `input` is a search an agent could make with CodeWiki's tools: a `Grep` or `Glob` call, or a shell call (`Bash`, `PowerShell`; Codex's shell tools are named `Bash` in its hook input) whose command line starts with `rg`, `grep`, `find`, `findstr` or `Select-String` (`search_command`).
- `enum Piece` — one piece of a command line, as `search_command` reads it.
- `fn pieces(command: &str, most: usize) -> Vec<Piece>` — the first `most` pieces of `command`: words split at blanks, with `"` and `'` quotes kept together, and the operators `&&`, `&`, `;` and `|`. No escape, variable or nested shell is read.
- `fn is_assignment(word: &str) -> bool` — whether `word` sets a variable for the command after it: `NAME=value`.
- `pub fn search_command(command: &str) -> bool` — whether the command line starts with a search program: its program word, in any case and with or without `.exe`, is `rg`, `grep`, `find`, `findstr` or `Select-String`. Before it, these are passed over: `cd <dir> &&` or `cd <dir>;`, variables set as `NAME=value`, and PowerShell's call operator `&`. Nothing after the program is read but the first argument of `find`: Windows' `find`, a filter or a counter, takes a switch (`/c`) or a quoted text first, and is no search of files.
- `pub fn search_reminder(host: Host) -> String` — the reminder of the search tools, given once to an agent at its first search. It holds no facts of the repository.
- `pub fn resolve_file(raw: &str, cwd: Option<&str>) -> Option<PathBuf>` — the absolute path of `raw`, a file path as a tool call wrote it, read against `cwd` when it is relative. The part of it that exists is made canonical, so that two spellings of one folder agree; a file not made yet keeps its name. `None` for a path on another machine, which the hook never looks up (the host may wait seconds for it), and for a relative path with no `cwd`.
- `pub fn repo_path(root: &Path, file: &Path) -> Option<String>` — the path of `file` below `root` as the manifest writes it, with `/` separators; `None` when `file` is not below `root`.
- `fn kind_rank(id: &str) -> u8` — rank of a note's id when two notes cite as many files: a note about a module, then one about a type, then one about a crate, then any other.
- `fn cites_symbols_only(note: &NoteEntry, rel: &str) -> bool` — whether `note` cites only some symbols of the file `rel`, not the whole file: each of its references to the file names symbols.
- `choose_note` — the note that says the most about the whole file `rel` among the notes that cite it, and the others: a note that cites the whole file before one that cites only symbols of it, then the one with the fewest sources, then a module note before a type note before a crate note, then by path. Maps, notes whose subject is gone and the home note do not count.
- `pub struct FileNote` — what the vault of the session's own project knows of one file.
- `pub fn in_vault(rel: &str) -> bool` — whether the path `rel` below a project (with `/`) is its vault folder or lies in it: the wiki itself, which no note describes. Nothing is read.
- `pub struct OwnWiki` — the wiki of a project, read from its vault without the index.

And 1 more item.

## Depends on

- [[VaultMeta]] — uses `VaultMeta`, `load`, `notes_for_source`
- [[Briefing Module]] — uses `Host`, `is_remote`
- [[cw-core]] — uses `VAULT_DIR`
- [[Error Module]] — uses `Result`
- [[Sources Module]] — uses `hash_holds`
- [[Query Module]] — uses `title_of`
- [[Workflows Module]] — uses `file_name`
- [[NoteEntry]] — uses `NoteEntry`

## Used by

- [[Own Project Tests Module]] — from `a_file_is_read_against_the_call_and_never_on_another_machine`, `a_file_that_changed_since_its_note_was_written_is_stale`, `a_note_of_the_whole_file_speaks_before_one_of_some_of_its_symbols`, `a_patch_gives_the_files_it_updates_once_and_in_order`
- [[Tool Use Module]] — from `Edited`, `edit_facts`, `of`, `search_facts`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`

```sh
cargo test -p cw-wiki --test briefing
```

## See also

- [[_index]]
- [[cw-wiki]]
