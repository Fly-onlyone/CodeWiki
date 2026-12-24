---
tags: [core, codelore-app]
---

# MotionPref

> What the user asked for.

## What it does

`MotionPref` is the user's choice about animation. It has three values. `System` follows the Windows animation setting and is the default. `Reduced` always holds animations still. `Full` always animates, even if Windows says not to. The [[Motion Module]] stores it, and the settings page and the command palette let the user pick it.

## Source

- `crates/codelore-app/src/motion.rs` — definition of `MotionPref`

## How it works

Each value has a short key (`system`, `reduced`, `full`) used to save it and to link to it, and a label for people ("follow Windows", "reduced", "full"). `init` in [[Motion Module]] reads the saved text and calls `parse`, which matches it against the key of each value in `ALL`. `reduces` answers the one question the rest of the app needs: given what Windows says, should animations be held still? `System` gives Windows's answer back, `Reduced` is always yes, and `Full` is always no.

## Items

Declared as `pub enum MotionPref`.

Members:

- `pub const ALL: [Self; 3]` — public constant; used by `MotionPref::parse`, `actions`, `appearance`.
- `pub fn key(self) -> &'static str` — the word this choice is stored and linked under.
- `pub fn parse(key: &str) -> Option<Self>` — the choice stored under `key`, if it is one.
- `pub fn label(self) -> &'static str` — how the choice reads in the settings page and the palette.
- `fn reduces(self, system_reduces: bool) -> bool` — whether animations are held still, given what Windows says.

## Used by

- [[Motion Module]] — from `State`, `current`, `init`, `refresh`
- [[Palette Module]] — from `Command`, `actions`
- [[Settings Pages Module]] — from `Model`, `appearance`
- [[Action]] — from `Action`

## Tested by

5 tests inline in `crates/codelore-app/src/motion.rs`.

- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app motion::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/motion.rs` cover `key`, `parse`, `label` and `reduces`, and need no window.

They hold these promises:

- A choice stored under its key is read back as the same choice.
- Stored text is trimmed, but it is case-sensitive and never guessed: `Reduced`, an empty string and `off` give no choice.
- The default is `System`, which gives Windows's answer back. `Reduced` always holds animations still and `Full` never does, whatever Windows says.
- No two choices share a key or a label, so the stored text and the menus stay unambiguous.

The settings page tests in `crates/codelore-app/src/settings_pages/tests/mod.rs` add the user's view: the Appearance page offers every value in `ALL`, shows the labels "follow Windows", "reduced" and "full", and each option sends the action for its value.

Unprotected: the exact keys. A test checks that they differ and survive a round trip, not what they say. Renaming a key passes, while it silently turns a value that users saved earlier into the default. A new value left out of `ALL` is not caught either. No test shows that the command palette offers the choices, or that [[Motion Module]] applies them.

## Gotchas

- `parse` trims spaces and newlines but is case-sensitive, and it does not guess. An unknown text gives `None`, and the caller falls back to `System`.
- The list `ALL` drives both `parse` and the menus. A new value must be added there, with a key and a label that differ from the others. A test checks this.
- The choice is not the only reason animations stand still: while the app is idle (`efficiency`) they are held still too, unless `CODELORE_BACKDROP_DRIFT` is set for a capture. `Full` does not override that.

## See also

- [[_index]]
- [[Motion Module]]
