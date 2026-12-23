---
tags: [core, codelore-app]
---

# Kept (live)

> Whether coding agents are kept out of a project's registered folder.

## What it does

`Kept` says whether coding agents are kept out of a project's folder, and why. Home uses it to draw a project's shield and the text on its row. The palette uses it for its keep-agents-out entry.

## Source

- `crates/codelore-app/src/live/home.rs` — definition of `Kept`

## How it works

The enum has four values. `Open` means nothing covers the folder and agents may use it. `Own` means an entry for exactly this folder covers it. `Under` carries the parent entry that covers it. `Contains` carries an entry inside the folder: the folder itself is not kept, but agents get no CodeLore for the project.

`kept_by` computes the value from the list of entries and the folder, comparing paths case-insensitively. A parent entry is checked first, so `Under` wins over `Own`. `OPEN` is the static value used for a project that has none of its own.

## Items

Declared as `pub enum Kept`.

## Used by

- [[Home Module]] — from `OPEN`, `kept_by`
- [[codelore-app]] — from `AppView`
- [[Repos Module (app)]] — from `listed`
- [[Palette Module]] — from `agents_entry`
- [[Project]] — from `Project`

## Tested by

- `crates/codelore-app/src/live/tests/home.rs`

```sh
cargo test -p codelore-app live::tests::home::
```

## Gotchas

- `Under` wins over `Own` when both exist. Removing the own entry would not let agents in.
- With `Under` or `Contains`, the row's button leads to Settings and does not change anything itself, since the entry belongs to another folder.
- A relative folder is always `Open`.
- No test file reaches this code.

## See also

- [[_index]]
- [[Home Module]]
