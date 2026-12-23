---
tags: [core, codelore-mcp]
---

# WrittenPicture

> `WrittenPicture` struct defined in `codelore_mcp::params`.

## What it does

`WrittenPicture` is one picture an agent sends with `submit_note`: the heading of the section it belongs to, and its source, a short program such as a Picture with a Flow of Steps.

## Source

- `crates/codelore-mcp/src/params.rs` — definition of `WrittenPicture`

## How it works

`SubmitParams` holds an optional list of these. The backend checks the source against the picture limits and places it in the named section. [[Params Module]] has the other argument types.

## Items

Declared as `pub(crate) struct WrittenPicture`.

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

## Gotchas

- A picture belongs to a section the agent also sends. A section sent again without a picture loses the one it had.
- The limits (sizes and component counts) are checked by the backend, not by this struct.

## See also

- [[_index]]
- [[Params Module]]
