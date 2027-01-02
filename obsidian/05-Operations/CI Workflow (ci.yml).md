---
tags: [operations, ci-workflow]
---

# CI Workflow (ci.yml)

> GitHub Actions workflow in `.github/workflows/ci.yml`, named `CI`: 4 jobs, started by `push`, `pull_request`, and `workflow_dispatch`.

## What it checks

This is the main gate for the repository's own code. When it is green, the Rust code is formatted as `cargo fmt` wants, builds without a clippy warning, and passes the whole test suite of the workspace on Windows, with the lock file respected. The dependencies pass `cargo deny`: no known security advisory, no banned crate and no unlisted source. The committed wiki in `obsidian/` is exactly what this commit's code generates, and CodeLore's own report on this repository has been sent to code scanning.

It runs on every push to `main` and on every pull request. A push to another branch does not start it: start it by hand there with `gh workflow run ci.yml --ref <branch>`. A new push to a pull request cancels the run it replaces. A run on `main`, or one started by hand, is not cancelled that way.

The release and Docker workflows are separate. [[From Push to Release]] shows how they follow from this one.

## Source

- `.github/workflows/ci.yml` — workflow file

## Triggers

- `push` — branches: `main`.
- `pull_request`
- `workflow_dispatch` — inputs: `programs`.

## Jobs

Environment variables for every job: `CARGO_TERM_COLOR`.

- `check`: Runs on `windows-latest`. Step labels: format, lint, and test.
  - `actions/checkout@v7`
  - `dtolnay/rust-toolchain@stable`
  - `Swatinem/rust-cache@v2`
  - `cargo fmt --all -- --check` — format
  - `cargo clippy --locked --workspace --all-targets -- -D warnings` — lint
  - `cargo test --locked --workspace` — test
- `deny`: Runs on `ubuntu-latest`. Matrix: `checks` = `advisories, bans sources`.
  - `actions/checkout@v7`
  - `EmbarkStudios/cargo-deny-action@v2`
- `programs`: Runs on `windows-latest`. Step labels: build. Points at [[codelore]], [[codelore-app]], and [[codelore-mcp]].
  - `actions/checkout@v7`
  - `dtolnay/rust-toolchain@stable`
  - `Swatinem/rust-cache@v2`
  - `cargo build --locked --release -p codelore -p codelore-app -p codelore-mcp` — build
  - `actions/upload-artifact@v7`
- `wiki-check`: Runs on `ubuntu-latest`. Points at [[codelore]]. Environment variables: `CODELORE_DATA_DIR`.
  - `actions/checkout@v7`
  - `dtolnay/rust-toolchain@stable`
  - `Swatinem/rust-cache@v2`
  - `cargo run --locked -p codelore -- check --format sarif --fail-on never --output …`
  - `github/codeql-action/upload-sarif@v4`
  - `The wiki is in sync with the code`

## When it fails

- **`check`**: read which of the three commands failed. A format failure means a file is not formatted: run `cargo fmt --all` and commit. A lint failure is a clippy warning, which this workflow makes an error: fix it and do not allow it. A test failure is a real test: run the same command and read the first failing test. The job runs on Windows, so a path or line-ending problem may show only here. The job stops after 45 minutes.
- **`deny`**: the matrix has two legs, `advisories` and `bans sources`, and neither cancels the other. The advisories leg can fail with no change in the repository, when a new advisory is published. Update the dependency, or add the advisory's ID to `ignore` in `deny.toml` with a reason. A failure of `bans sources` means a dependency or a source that `deny.toml` does not allow.
- **`wiki-check`**: the last step, `The wiki is in sync with the code`, fails when the code changed without its wiki. Its message says what to run. Run `cargo run -p codelore -- update` at the repository root, in a tree with no stray files, and commit `obsidian/` as `docs(wiki)`. If the earlier `check` step fails, the backend does not build on Linux. A pull request from Dependabot skips the last step, but the push to `main` that merges it does not.

The upload to code scanning is skipped for a pull request from a fork, which has a read-only token. It keeps the category `codewiki` on purpose: GitHub keys alerts by it, and a new name would leave every alert of the old one open.

## Run it locally

The commands of the `check` job run as they are on any machine with Rust, and Windows is the one that matches the runner:

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

The `deny` job gives `cargo deny check` the words of its matrix, `advisories` and `bans sources`. Run `cargo deny check advisories` and `cargo deny check bans sources` with `cargo-deny` installed.

The `wiki-check` job runs the commands below. Give the first a scratch folder in place of `${{ runner.temp }}` for the report, and set `CODELORE_DATA_DIR` to a scratch folder for both runs:

```sh
cargo run --locked -p codelore -- check --format sarif --fail-on never --output "${{ runner.temp }}/codelore.sarif"
cargo run --locked -p codelore -- update
git diff --exit-code -I'"last_indexed_commit"' -- obsidian
git ls-files --others --exclude-standard -- obsidian
```

The wiki check is green when the `git diff` is clean and the last command lists nothing.

What cannot be run locally: the upload to code scanning, which needs the repository's token, and the Windows runner on another system. The check step reads git history (the job fetches all of it), so a shallow clone is not enough.

## See also

- [[_index]]
- [[From Push to Release]]
- [[Testing]]
- [[Build and Test]]
