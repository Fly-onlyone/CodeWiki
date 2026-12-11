---
tags: [core, cw-core]
---

# Kept

> What one agent of a session was given, read once.

## Source

- `crates/cw-core/src/hook_briefed.rs` — definition of `Kept`

## How it works

What the functions of this type call:

1. `root_seen` calls `has`, then `folder_key` in [[Hook Briefed Module]].
2. `file_seen` calls `has`, then `value` in [[Hook Briefed Module]].
3. `search_seen` calls `has`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`

```sh
cargo test -p cw-core --lib hook_briefed::
cargo test -p cw-wiki --test briefing
```

## See also

- [[_index]]
- [[Hook Briefed Module]]
