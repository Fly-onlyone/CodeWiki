---
tags: [operations, ci-workflow]
---

# CI Workflow (action-test.yml)

> GitHub Actions workflow in `.github/workflows/action-test.yml`, named `Action`: 1 job, started by `push`, `pull_request`, and `workflow_dispatch`.

## What it checks

This workflow tests the CodeLore GitHub Action in `action.yml` the way another repository would use it. It does not test this repository's code: `ci.yml` does that. It installs a released CodeLore, never a build of this repository, and runs the action on a small repository that it makes itself, in Rust, Python and PowerShell.

It runs with the newest release and with 0.10.0. That version is CodeWiki, the old name of the product, with other zip, image, program and variable names, which the action must still handle.

When it is green, the action does three things right on the newest Ubuntu, on Ubuntu 22.04 and on Windows, for both versions. A first run writes a report and a wiki, reports a version, and leaves `codelore` on the path for later steps. A second run on a wiki that is in sync passes and says that nothing changed. A third run, after code changed without its wiki, fails and says that the wiki changed.

The workflow starts only when `action.yml` or the workflow file itself changes, on a push to `main`, on a pull request, or by hand. A change elsewhere does not start it, so the action is not retested when only the product code moves.

## Source

- `.github/workflows/action-test.yml` — workflow file
- `action.yml` — local action

## Triggers

- `push` — branches: `main`; paths: `action.yml`, `.github/workflows/action-test.yml`.
- `pull_request` — paths: `action.yml`, `.github/workflows/action-test.yml`.
- `workflow_dispatch`

## Jobs

- `use` (`use (${{ matrix.os }}, ${{ matrix.version }})`): Runs on `${{ matrix.os }}`. Matrix: `os` = `ubuntu-latest, ubuntu-22.04, windows-latest`; `version` = `latest, 0.10.0`. Points at [[CodeWiki (codewiki-python)]]. Environment variables: `REPORT`, `VERSION`, `CHANGED`, and `OUTCOME`.
  - `actions/checkout@v7`
  - `Make a small repository`
  - `Check it and write its first wiki`
  - `The first run wrote a report and a wiki`
  - `A wiki that is in sync passes`
  - `The sync changed nothing`
  - `Code that changed without its wiki fails`
  - `It failed, and said that the wiki changed`

## When it fails

- **`Make a small repository`**: a plain shell failure. The steps are `git` and `printf` only, so a failure here points at the runner or at an edit of this block.
- **`Check it and write its first wiki`** (the first use of the action): the action itself failed. Open the step named in the log. `Find the CodeLore version` fails when the newest release cannot be read. An install step fails when the image or the release zip cannot be fetched, or the Windows checksum does not match. `Sync the wiki` fails when `init` or `update` failed on the small repository.
- **`The first run wrote a report and a wiki`**: the step prints the version, the report path and the changed flag first. An empty version means the version step wrote no output, an empty report means `check` did not run, a changed flag other than `true` means the wiki was not written, and a missing `_HOME.md` or manifest means it was written elsewhere. The manifest is looked for under `.codelore` and under `.codewiki`.
- **`A wiki that is in sync passes`** and **`The sync changed nothing`**: the sync found a change right after a sync. That is a bug in the generator. Run the same sync twice and compare.
- **`It failed, and said that the wiki changed`**: the third run passed, or failed without the flag. Read `Sync the wiki` in `action.yml`.

If only the 0.10.0 legs fail, the action's handling of the old names broke: zip, image, program or `CODEWIKI_*`. The matrix does not stop at the first failure, so read all six legs.

## Run it locally

The shell steps of the workflow can run on a developer's machine in a bash shell, in an empty working folder. The three steps that call the action with `uses: ./` are not shell commands, so run the action's own commands from `action.yml` by hand, or run `codelore update` on the small repository.

```sh
mkdir -p fixture/src fixture/tools
cd fixture
git init -q -b main
git config user.name "CodeLore action test"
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
codelore --version
git -C fixture add -A
git -C fixture commit -q -m "the wiki"
git -C fixture checkout -q -- obsidian
printf 'pub fn sub(a: i32, b: i32) -> i32 {\n    a - b\n}\n' >> fixture/src/lib.rs
git -C fixture commit -q -am "code without its wiki"
```

What cannot be run locally: the action steps themselves, because they install a released CodeLore from GitHub (a Docker image on Linux, a zip checked against its `.sha256` file on Windows) and read `github.token` and the runner's temporary folder. The Windows run needs a Windows runner.

## See also

- [[_index]]
- [[From Push to Release]]
- [[Build and Test]]
