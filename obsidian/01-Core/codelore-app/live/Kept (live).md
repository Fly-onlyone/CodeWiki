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

## What the tests protect

The Home tests hold how `kept_by` chooses a value. An entry for exactly the folder gives `Own`, also when the letters differ in case. An entry above it gives `Under`, and this wins over an own entry in either order of the list. An entry inside it gives `Contains`. An empty list, or a folder whose name only begins like an entry, gives `Open`.

They also hold what Home shows for each value: the words on the row, whether the shield is filled, and whether the button changes the list or only leads to Settings.

No test there passes a relative folder or a folder reached through a link.

## Gotchas

- `Under` wins over `Own` when both exist. Removing the own entry would not let agents in.
- With `Under` or `Contains`, the row's button leads to Settings and does not change anything itself, since the entry belongs to another folder.
- A relative folder is always `Open`.

## See also

- [[_index]]
- [[Home Module]]
