---
tags: [core, codelore-app]
---

# Project

> A registered repository, as Home lists it.

## What it does

`Project` is one registered repository as Home lists it. It is a small borrowed record: id, name, folder, the `Kept` state, how many linked worktrees it has, and, for a worktree, the name of the project it belongs to. Home's list, its search and its keys all work on this type.

## Source

- `crates/codelore-app/src/live/home.rs` — definition of `Project`

## How it works

`listed` in the app's repository code builds the projects from the registered repositories. A linked worktree is no project of its own, so it is left out, unless it is the open repository. A project's `worktrees` field counts the registered worktrees that point at it. For the open worktree, `worktree_of` holds the main project's name, or its id if that is not registered. `project_row` turns a `Project` into a row of Home.

## Items

Declared as `pub struct Project<'a>`.

## Depends on

- [[Kept (live)]] — uses `Kept`

## Used by

- [[Home Module]] — from `HomeInput`, `by_recency`, `home_matches`, `project_row`
- [[Repos Module (app)]] — from `listed`

## Tested by

- `crates/codelore-app/src/live/tests/home.rs`

```sh
cargo test -p codelore-app live::tests::home::
```

## What the tests protect

The Home tests build `Project` values by hand and check what Home makes of them. Its name, folder, `Kept` state, worktree count and main project name show on the row as expected. The search matches its name or folder, also for a project never opened and for an open worktree. Its id is what the open and remove actions carry.

The tests do not build projects from registered repositories. So the rules of `listed` (leaving linked worktrees out, counting them, naming the main project) have no check in that file.

## Gotchas

- The struct borrows its text and is `Copy`, so it lives only as long as the lists it was built from. Build it at the moment of drawing.
- The same `listed` result must be used for the list, the search and the keys, or the highlighted row would not match the row a key opens.
- A linked worktree has no row of its own, except while it is the open repository.

## See also

- [[_index]]
- [[Home Module]]
