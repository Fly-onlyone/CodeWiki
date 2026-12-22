---
tags: [core, cl-core]
---

# Count

> How many waiting notes a session explains.

## What it does

`Count` is how many waiting wiki notes a coding agent explains by itself at the start of a session, when auto explaining is on. It is either `Notes(n)`, at most n notes and never 0, or `All`. The app offers the presets 5, 10, 20, 50, 100 and all. The default is 20.

## Source

- `crates/cl-core/src/auto_explain.rs` — definition of `Count`

## How it works

The count is saved as one line in a small file in the data directory: a number or `all`. `load_count` reads it and calls `parse`. `parse` trims the text, accepts `all` in any case, and accepts a positive number. Anything else gives `None`, and `load_count` then returns the default. `save_count` writes the file through a temporary file and a rename, so a reader never sees half a file.

`of(waiting)` turns the count into a real number for a session. `Notes(n)` gives n or the number of waiting notes, whichever is less. `All` gives all of them. The [[Briefing Module]] uses it when it decides how large a batch to order at session start, and the settings page uses the presets.

## Items

Declared as `pub enum Count`.

Members:

- `pub fn parse(text: &str) -> Option<Self>` — the count `text` names: a positive number or `all`.
- `pub fn of(self, waiting: usize) -> usize` — how many of `waiting` notes a session explains.

## Used by

- [[Briefing Module]] — from `Explain`, `FIFTY`, `explain_for`, `stop`
- [[Auto Explain Module]] — from `DEFAULT`, `PRESETS`, `load_count`, `save_count`
- [[Settings Pages Module]] — from `Fixture`, `Model`, `count_choices`
- [[Live Module]] — from `the_waiting_page_says_whether_agents_explain_by_themselves`, `waiting_page`
- [[codelore-app]] — from `AppView`
- [[Repos Module (app)]] — from `read_auto_explain`
- [[Settings View Module]] — from `State`
- [[Action]] — from `Action`

## Tested by

11 tests inline in `crates/cl-core/src/auto_explain.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`

```sh
cargo test -p cl-core --lib auto_explain::
cargo test -p cl-wiki --test briefing
```

## What the tests protect

The inline tests in the auto-explain file use a temporary data folder and hold the rules of the count:

- A missing count file gives the default.
- A count is a positive number or `all`, in any letter case.
- Text that cannot be understood gives the default, so a broken file never means nothing or everything.
- A saved count reads back as saved, for every preset.
- `of` caps the waiting notes: `Notes(n)` gives n or fewer, and `All` gives all of them.

The briefing tests in the wiki crate run the session briefing against real git repositories and pass `DEFAULT` or `All` to it. They show that a briefing orders a batch for each host, that no batch is ordered when no note waits, and that a wiki behind the code orders a sync first. In those tests the batch is held to the few notes of a small demo repository, so a count smaller than the number of waiting notes is not shown to cut the batch.

What they leave unprotected: the settings page and its presets, which no test here reads, and the rule that `save_count` never writes a number below 1, which no test tries with zero.

## Gotchas

- Zero, a negative number, a word other than `all`, and text like `20 notes` all mean the default, 20. A broken file never makes a session explain nothing or everything.
- `save_count` writes at least 1 for `Notes`, so a file never holds 0.
- This is separate from the on or off switch. A broken switch file means off, but a broken count file means the default.

## See also

- [[_index]]
- [[Auto Explain Module]]
