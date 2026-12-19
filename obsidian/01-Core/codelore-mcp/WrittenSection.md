---
tags: [core, codelore-mcp]
---

# WrittenSection

> `WrittenSection` struct defined in `codelore_mcp::params`.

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

No test file reaches this code within three steps.

## Gotchas

- A heading that CodeLore writes itself, such as Items, is refused.
- A section left out of the list stays as it was.

## See also

- [[_index]]
- [[Params Module]]
