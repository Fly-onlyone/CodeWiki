---
tags: [operations, ci-workflow]
---

# CI Workflow (security.yml)

> GitHub Actions workflow in `.github/workflows/security.yml`, named `Security`: 2 jobs, started by `push`, `pull_request`, `schedule`, and `workflow_dispatch`.

## What it checks

This workflow looks for two kinds of security problem: a secret committed to the repository, and a known advisory against a dependency.

The `gitleaks` job scans for committed secrets. On a push to `main` or a pull request it scans the new commits. On the weekly run (Mondays at 06:00 UTC) and on a manual run it scans the whole history. On a pull request it can also comment when it finds a secret. When it is green, no scanned commit holds something that looks like a key or a token.

The `advisories` job runs only on the weekly and the manual run. It checks the dependencies against the RustSec advisories, so a new advisory is seen without waiting for the next push. A push or a pull request gets the same check from the `deny` job of `ci.yml`.

A new push to a pull request cancels the run it replaces.

## Source

- `.github/workflows/security.yml` — workflow file

## Triggers

- `push` — branches: `main`.
- `pull_request`
- `schedule` — cron: `0 6 * * 1`.
- `workflow_dispatch`

## Jobs

- `gitleaks`: Runs on `ubuntu-latest`. Secrets: `GITHUB_TOKEN`. Environment variables: `GITHUB_TOKEN`.
  - `actions/checkout@v7`
  - `gitleaks/gitleaks-action@v3`
- `advisories`: Runs on `ubuntu-latest`.
  - `actions/checkout@v7`
  - `EmbarkStudios/cargo-deny-action@v2`

## When it fails

- **`gitleaks`**: it found something that looks like a secret. Read the step's output for the file, the commit and the rule. A real secret stays in the history even after a later commit removes it, so rotate it first, then clean up. A confirmed false positive goes in `.gitleaksignore` by its fingerprint. The job needs `GITHUB_TOKEN` and the full history, which the checkout step fetches. An organization account would also need a licence secret.
- **`advisories`**: a new advisory was published against a dependency, with no change in the repository. Update the dependency, or add the advisory's ID to `ignore` in `deny.toml` with a reason.

The weekly run is the only run that can fail with no change of ours, so a red Monday run is usually a new advisory.

## Run it locally

The workflow has no shell commands of its own: both jobs use actions. The advisory check can be run on a machine with `cargo-deny` installed, from the repository root:

```sh
cargo deny check advisories
```

This is the command the `advisories` job gives the action as `check advisories`. The secret scan can be tried with a `gitleaks` binary on the working copy, with its default settings, which may differ from the action's.

What cannot be run locally: the pull request comment, which needs the job's token with `pull-requests: write`, and the weekly schedule.

## See also

- [[_index]]
- [[From Push to Release]]
- [[Build and Test]]
