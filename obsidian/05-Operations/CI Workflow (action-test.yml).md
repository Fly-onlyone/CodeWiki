---
tags: [operations, ci-workflow]
---

# CI Workflow (action-test.yml)

> GitHub Actions workflow in `.github/workflows/action-test.yml`, named `Action`: 1 job, started by `push`, `pull_request`, and `workflow_dispatch`.

## What it checks

This workflow tests the CodeWiki GitHub Action in `action.yml` the way another repository would use it. It does not test this repository's code: `ci.yml` does that. It installs a released CodeWiki, never a build of this repository, and runs the action on a small repository that it makes itself, in Rust, Python and PowerShell.

When it is green, the action does three things right on a Linux runner with the newest Ubuntu, on Ubuntu 22.04 and on Windows. A first run writes a report and a wiki, reports a version, and leaves `codewiki` on the path for later steps. A second run on a wiki that is in sync passes and says that nothing changed. A third run, after code changed without its wiki, fails and says that the wiki changed.

The workflow starts only when `action.yml` or the workflow file itself changes, on a push to `main`, on a pull request, or by hand. A change elsewhere does not start it, so the action is not retested when only the product code moves.

## Source

- `.github/workflows/action-test.yml` — workflow file
- `action.yml` — local action

## Triggers

- `push` — branches: `main`; paths: `action.yml`, `.github/workflows/action-test.yml`.
- `pull_request` — paths: `action.yml`, `.github/workflows/action-test.yml`.
- `workflow_dispatch`

## Jobs

- `use`: Runs on `${{ matrix.os }}`. Matrix: `os` = `ubuntu-latest, ubuntu-22.04, windows-latest`. Points at `Cargo.toml` and `README.md`. Environment variables: `REPORT`, `VERSION`, `CHANGED`, and `OUTCOME`.
  - `actions/checkout@v7`
  - `Make a small repository`
  - `Check it and write its first wiki`
  - `The first run wrote a report and a wiki`
  - `A wiki that is in sync passes`
  - `The sync changed nothing`
  - `Code that changed without its wiki fails`
  - `It failed, and said that the wiki changed`

## When it fails

- **`Make a small repository`**: a plain shell failure. Read the step's output. The steps are `git` and `printf` only, so a failure here points at the runner or at an edit of this block.
- **`Check it and write its first wiki`** (the first use of the action): the action itself failed. Open the step named in the log. A failure in `Find the CodeWiki version` means the newest release could not be read, or the version is wrong. A failure in an install step means the image or the release zip could not be fetched, or the Windows checksum did not match. A failure in `Sync the wiki` means `codewiki init` or `codewiki update` failed on the small repository.
- **`The first run wrote a report and a wiki`**: one of its checks failed. The step prints the version, the report path and the changed flag first. An empty version means the version step wrote no output, an empty report means `check` did not run, `wiki changed` other than `true` means the first run did not write the wiki, and a missing `_HOME.md` or manifest means the wiki was not written where the action was told.
- **`A wiki that is in sync passes`**: the sync found a change right after a sync. A wiki that does not settle is a bug in the generator. Run the same sync twice on a repository and compare.
- **`The sync changed nothing`**: the changed flag was not `false`.
- **`It failed, and said that the wiki changed`**: the third run passed when it should have failed, or failed without saying the wiki changed. Read `Sync the wiki` in `action.yml`.

The matrix does not stop at the first failure, so read all three systems: a failure on Windows alone is usually the install step or a path.

## Run it locally

The shell steps of the workflow can run on a developer's machine in a bash shell, in an empty working folder. The two actions it calls with `uses: ./` are not shell commands, so run the action's own commands from `action.yml` by hand, or run `codewiki update` on the small repository.

```sh
mkdir -p fixture/src fixture/tools
cd fixture
git init -q -b main
git config user.name "CodeWiki action test"
git config user.email "action-test@users.noreply.github.com"
printf 'pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n' > src/lib.rs
printf '[package]\nname = "fixture"\nversion = "0.1.0"\nedition = "2021"\n' > Cargo.toml
printf 'def greet(name):\n    return "hello " + name\n' > tools/greet.py
printf 'Write-Output "hello"\n' > tools/hello.ps1
printf '# Fixture\n' > README.md
git add -A
git commit -q -m "a small repository"
```

The checks that follow read `$VERSION`, `$REPORT` and `$CHANGED`, which the workflow sets from the outputs of the action. Set them yourself, or leave those lines out. The later commands are these:

```sh
codewiki --version
git -C fixture add -A
git -C fixture commit -q -m "the wiki"
git -C fixture checkout -q -- obsidian
printf 'pub fn sub(a: i32, b: i32) -> i32 {\n    a - b\n}\n' >> fixture/src/lib.rs
git -C fixture commit -q -am "code without its wiki"
```

What cannot be run locally: the action steps themselves, because they install a released CodeWiki from GitHub (a Docker image on Linux, a signed zip on Windows) and read `github.token` and the runner's temporary folder. The Windows run needs a Windows runner.

## See also

- [[_index]]
- [[From Push to Release]]
- [[Build and Test]]
