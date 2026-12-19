---
tags: [core, codelore, module]
---

# Agents Module

> `codelore agents`: the folders kept from coding agents.

## What it does

The owner can keep folders closed to coding agents, so hooks and the MCP bridge say nothing there. `codelore agents` is the command-line way to manage that list: add a folder, remove one, show the list, or ask about one folder. The settings window of the app edits the same file.

## Source

- `crates/codelore/src/agents.rs` — module `codelore::agents`

## How it works

`run` takes the action and a JSON flag. For a change (Off or On) it first tries to read the list. A list that cannot be read is reported and never overwritten, and the command fails.

Off adds the folder (or the current folder when none is given). It says when an existing entry already covers it. On removes the folder's entry. If a parent entry still covers the folder after the removal, it says so and fails. When the folder is only covered by a parent, it asks for that entry to be removed instead. List prints the entries, or JSON with a `folders` key. Status asks whether a folder is covered by an entry, or contains one, or is open, in words or as JSON with `covered_by` and `contains` keys.

Folders are normalised against the current directory before use.

## Items

- `pub(crate) fn run(action: AgentsAction, json: bool) -> ExitCode` — run `codelore agents`. A list that cannot be read is reported, never overwritten, and every action then fails.

## Depends on

- [[Agents Off Module]] — uses `add`, `blocking`, `covering`, `file`
- [[codelore]] — uses `AgentsAction`
- [[Paths Module]] — uses `data_dir`
- [[Error]] — uses `Error`

## Used by

- [[codelore]] — from `main`

## Tested by

No test reaches this code.

## Gotchas

- On with a path that is not listed itself but covered by a parent fails with a message to remove the parent's entry, since agents are still kept out. A folder that is not listed at all reports `not listed` and succeeds.
- Status also reports a folder that contains a kept folder, since a tool run there would reach the kept one.
- An unreadable list makes every action fail, including List and Status, rather than act as if empty.
- A failed write of the list is reported apart from an unreadable list.

## See also

- [[_index]]
- [[codelore]]
