---
tags: [core, codelore-mcp]
---

# WrittenSection

> `WrittenSection` is one section an agent writes for a wiki note: its heading and its Markdown text.

## What it does

`WrittenSection` is one section an agent writes for a wiki note: its heading and its Markdown text. A list of them makes up the `sections` of `submit_note`.

## Source

- `crates/codelore-mcp/src/params.rs` — definition of `WrittenSection`

## How it works

`SubmitParams` holds a list of these. The heading must be one of those the note's brief lists as the agent's own, written exactly. The text has no heading line. The backend checks both before it stores the text. [[Params Module]] has the other argument types.

## Items

Declared as `pub(crate) struct WrittenSection`.

## Used by

- [[Params Module]] — from `SubmitParams`

## Tested by

- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/review.rs`
- `crates/codelore-mcp/src/tests/screen.rs`

```sh
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::review::
cargo test -p codelore-mcp tests::screen::
```

## What the tests protect

The test files listed for this note exercise other arguments of the same file: projects, proposal review and the refusal check. None builds a `WrittenSection`, reads one from JSON or submits a note. A renamed field or a section lost on the way to the backend would go unnoticed by them.

## Gotchas

- A heading that CodeLore writes itself, such as Items, is refused.
- A section left out of the list stays as it was.

## See also

- [[_index]]
- [[Params Module]]
