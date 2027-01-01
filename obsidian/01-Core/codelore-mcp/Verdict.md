---
tags: [core, codelore-mcp]
---

# Verdict

> Whether a tool call may go ahead.

## What it does

`Verdict` is the answer to one question: may CodeLore's tools work in the folders of this session? It is `Open`, or `Refused` with the text the agent gets. `verdict` in [[Guard Module]] makes it from the list of folders kept from coding agents.

## Source

- `crates/codelore-mcp/src/guard.rs` — definition of `Verdict`

## How it works

`verdict` refuses when the list cannot be read, with a text that names the list's file, and when a listed folder covers a session folder or lies inside one, with a text that names that entry. Anything else is `Open`.

[[Bridge]] reads it in two places. `screen` returns the text of a refusal before any tool runs, except for `open_project` with another folder, as long as the list could be read. `session_is_kept` only asks whether it is `Open`, so that the answer of `open_project` does not name tools that are refused.

## Items

Declared as `pub enum Verdict`.

## Used by

- [[Bridge Module]] — from `session`
- [[Guard Module]] — from `verdict`

## Tested by

17 tests inline in `crates/codelore-mcp/src/guard.rs`.

- `crates/codelore-mcp/src/tests/backend.rs`
- `crates/codelore-mcp/src/tests/kept.rs`
- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/review.rs`
- `crates/codelore-mcp/src/tests/screen.rs`
- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp guard::
cargo test -p codelore-mcp tests::backend::
cargo test -p codelore-mcp tests::kept::
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::review::
cargo test -p codelore-mcp tests::screen::
cargo test -p codelore-mcp tests::texts::
```

## What the tests protect

The tests of [[Guard Module]] hold that a covered session folder, a covered project folder and a list that cannot be read are refused with the right text, and that any other session is open. The bridge's tests hold what an agent hears of it.

## Gotchas

- A refusal is a normal answer to the agent, not an error.
- Ask whether the list could be read before making an exception to a refusal: `Refused` does not say which of the two reasons it has.

## See also

- [[_index]]
- [[Guard Module]]
