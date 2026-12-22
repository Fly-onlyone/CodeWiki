---
tags: [core, cl-core]
---

# Settings

> What `settings.json` holds.

## What it does

`Settings` is the content of `settings.json`: the settings the backend keeps for its user. It reads and writes values by [[Key]]. Parts of the file it does not know are kept as they are, so an older program does not drop what a newer one wrote. Secrets such as API keys are stored encrypted, with a readable hint of their last characters.

## Source

- `crates/cl-core/src/settings.rs` — definition of `Settings`

## How it works

`value` returns the saved text of a setting that is not a secret. A blank value counts as none. `secret` returns the saved form of a secret: the encrypted text and its hint, so a page can say which key is saved without decrypting anything.

`set` trims the value. A blank value clears the setting. A secret is encrypted with `protect` and given a `hint`, in the [[Secret Module]], then stored. Other values are stored as text. `put` writes into the section, replacing a section that is not an object. `clear` removes the field and removes the section when it is empty.

The module's `update` function loads the file, applies a change and writes the whole file back through a temporary file and a rename. If the change fails, nothing is written. It also removes the retired sections and writes the layout version.

## Items

Declared as `pub struct Settings`.

Members:

- `fn field(&self, key: Key) -> Option<&Value>` — private method, returns `Option<&Value>`; called by `Settings::secret`, `Settings::value`.
- `pub fn value(&self, key: Key) -> Option<String>` — the saved value of a setting that is not a secret.
- `pub fn secret(&self, key: Key) -> Option<SavedSecret>` — the saved form of a secret.
- `fn put(&mut self, key: Key, value: Value)` — private method; called by `Settings::set`.
- `pub fn set(&mut self, key: Key, value: &str) -> Result<()>` — save a value; a blank one clears the setting. A secret is encrypted first, which fails on a system that cannot protect one.
- `pub fn clear(&mut self, key: Key)` — forget the saved value of a setting.

## Depends on

- [[Secret Module]] — uses `hint`, `protect`
- [[Settings Module (cl-core)]] — uses `SavedSecret`, `key`
- [[Error Module]] — uses `Result`
- [[Key]] — uses `Key`

## Used by

- [[Settings Module (cl-core)]] — from `load`, `read`, `update`
- [[Resolved]] — from `from_parts`, `saved_secret`
- [[Settings Module (cl-server)]] — from `apply`

## Tested by

16 tests inline in `crates/cl-core/src/settings.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/agents.rs`, `crates/cl-server/tests/api/analysis.rs`, `crates/cl-server/tests/api/proposals.rs`, `crates/cl-server/tests/api/repos.rs`, `crates/cl-server/tests/api/review.rs`, `crates/cl-server/tests/api/settings.rs`, `crates/cl-server/tests/api/webhook.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`
- and 45 more

```sh
cargo test -p cl-core --lib settings::
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The unit tests inside `crates/cl-core/src/settings.rs` reach `Settings` through the module's `update` and `load`. They hold these promises:

- An update keeps what it does not touch, so unknown parts of the file survive. A blank value clears a setting, and a section left empty goes too.
- A failed change writes nothing.
- A missing or damaged file loads as nothing saved, and the next save keeps the damaged file as `settings.broken.json`.
- On Windows a saved secret is stored encrypted with its hint and read back; it is not readable as a plain value.
- The retired writer sections are removed from the file, and the file is not written when none are there.

The server tests in `crates/cl-server/tests/api/settings.rs` add a view from outside: a saved value reads back as saved, a null or blank value clears it so the default shows again, a field that is not named stays, and a change that is refused (unknown setting, wrong type, a bad address) changes nothing. A saved API key is neither returned nor written in plain text; that test runs on Windows only.

The other server suites (agents, analysis, proposals, repos, review, webhook, embed job) run a backend that loads settings and do not check them.

Left unprotected: that `put` replaces a section that is not an object, and that `secret` gives `None` for a plain setting.

## Gotchas

- `set` for a secret fails on a system that cannot protect one. The error comes from the [[Secret Module]]. Nothing is saved then.
- A file that cannot be read is moved to `settings.broken.json` before a new one is written, so its owner can get it back. `load` alone never fails: a missing or damaged file gives empty settings.
- `value` returns `None` for a secret and `secret` returns `None` for a plain setting. Use the one that matches the key.
- Retired sections from the old AI writer (`llm`, `anthropic`, `cliproxy`) are removed on every write, because a key no program uses should not lie on a disk.

## See also

- [[_index]]
- [[Settings Module (cl-core)]]
