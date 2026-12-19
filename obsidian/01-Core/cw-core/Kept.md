---
tags: [core, cw-core]
---

# Kept

> What one agent of a session was given, read once.

## What it does

`Kept` is what one agent of a coding session was already told by the tool-use hook. The hook runs before every tool call, so without a memory it would repeat the same card or briefing each time. `Kept` is that memory, read once from the session's file in the data folder and then asked questions: was this project judged, was this file dealt with, how many full cards were given, was the search reminder given.

## Source

- `crates/cw-core/src/hook_briefed.rs` — definition of `Kept`

## How it works

A session has one JSON file in the `hook-briefed` folder, mapping each agent (the main one is `main`, a subagent uses its own id) to a list of text values. `kept` reads the list into a `Kept`. A value is a folder key (a project root judged), or a prefixed value: `card:` plus a file for a full card, `line:` for one line, `none:` for a file with no note, and the bare word `search` for the reminder.

`file_seen` is true for any of the three file prefixes, so a file is dealt with once, whatever came out. `cards` counts only the `card:` values; the hook uses it to switch from full cards to one-liners after fifteen. `root_seen` and `file_seen` compare folder keys, which hide differences of case, slashes and the Windows long path prefix.

Changes go through `update`, which takes a lock file, lets the caller decide from the fresh `Kept` which values to add, and writes once through a draft file. That keeps parallel tool calls from losing values.

## Items

Declared as `pub struct Kept`.

Members:

- `pub fn has(&self, value: &str) -> bool` — whether `value` is kept.
- `pub fn root_seen(&self, root: &Path) -> bool` — whether the project at `root` was judged.
- `pub fn file_seen(&self, file: &Path) -> bool` — whether `file` was dealt with: given a full card or one line, or found with no note.
- `pub fn cards(&self) -> usize` — how many full cards the agent was given.
- `pub fn search_seen(&self) -> bool` — whether the agent was reminded of the search tools.

## Depends on

- [[Hook Briefed Module]] — uses `CARD`, `LINE`, `NONE`, `SEARCH`

## Used by

- [[Hook Briefed Module]] — from `kept`, `mark`, `seen`, `update`
- [[Tool Use Module]] — from `edit_facts`, `search_facts`

## Tested by

14 tests inline in `crates/cw-core/src/hook_briefed.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`

```sh
cargo test -p cw-core --lib hook_briefed::
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
```

## What the tests protect

The tests in `crates/cw-core/src/hook_briefed.rs` guard that each agent and each session is judged on its own, that two spellings of one folder are the same key, and that a file, a line, a file with no note, a root and the search reminder never mix. A line or a no-note file does not raise the card count. Older files without prefixes still read. A held lock keeps nothing and gives up fast, a stale lock is taken over, parallel changes lose no value, nothing new writes nothing, and only the newest sessions are kept.

The plugin tests in `crates/codelore/tests/plugins.rs` only check that both plugins register the before-tool hook with a short timeout; they never call `Kept`. The briefing tests of `cw-wiki` check the session-start text and do not use `Kept` either.

Left unprotected: a hook killed between draft and rename, two hooks taking over a stale lock at once, and the switch from full cards to one-liners after the agent's share of cards, which `Kept::cards` only counts.

## Gotchas

- `Kept` is a snapshot: another hook may add values after it was read. Decisions that must be exact belong inside `update`, which re-reads under the lock.
- A `Kept` from a missing or broken file is empty, which means nothing was judged, so the hook may speak again.
- The prefixed values look like roots to older versions of the program but match no folder, so they do no harm there.
- A lock that cannot be taken in 8 tries keeps nothing, and the caller says nothing; the card then comes at the next edit. The tries are 10 ms apart: 80 ms of pauses, or about 125 ms where the system timer ticks every 15.6 ms.

## See also

- [[_index]]
- [[Hook Briefed Module]]
