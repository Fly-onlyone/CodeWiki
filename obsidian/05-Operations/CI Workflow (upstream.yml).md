---
tags: [operations, ci-workflow]
---

# CI Workflow (upstream.yml)

> GitHub Actions workflow in `.github/workflows/upstream.yml`, named `Upstream`: 1 job, started by `schedule` and `workflow_dispatch`.

## What it checks

It does not guard the code. It tells the owner when the UI crates the app is built on have a newer release: `gpui-kit`, `gpui-mui` and `gpui-kinetic`, as `Cargo.lock` resolves them, against crates.io. `gpui-kit` is pinned exactly and ignored by Dependabot, so without this check nobody would notice a new one.

It runs every Monday at 06:00 and on a manual start. When any crate is newer it opens or edits one issue labelled `upstream`; when all are current it closes that issue. It never builds against the new version: compatible updates of `gpui-mui` and `gpui-kinetic` come from Dependabot's pull requests, which run the full CI. See [[CodeWiki (codewiki-python)]] for the script.

## Source

- `.github/workflows/upstream.yml` — workflow file

## Triggers

- `schedule` — cron: `0 6 * * 1`.
- `workflow_dispatch`

## Jobs

- `versions`: Runs on `ubuntu-latest`. Points at [[CodeWiki (codewiki-python)]]. Environment variables: `GH_TOKEN`.
  - `actions/checkout@v7`
  - `python3 .github/scripts/upstream_check.py --crate gpui-kit --crate gpui-mui --cr…`

## When it fails

The workflow has one job, `versions`, with a 10 minute limit.

- The script exits with "Cargo.lock has no crates.io package" when a named crate is gone from the lock file, for example after a rename or a switch to a path copy. Fix the `--crate` list in the workflow or the dependency.
- A network error or a crates.io answer that changed shape stops the script in `get_json` or `crates_io_latest`. Run the job again; if it repeats, call the crates.io address by hand.
- A `gh` failure (label, issue list, create, edit or close) means the token lacks `issues: write`, or issues are off for the repository. The job's own permissions block grants it, so check the repository's Actions settings for a read-only default that overrides it.
- A red run is not a newer release. A newer release shows as an open `upstream` issue and a table in the run's summary.

## Run it locally

```sh
python3 .github/scripts/upstream_check.py --crate gpui-kit --crate gpui-mui --crate gpui-kinetic
```

Run it from the repository root. Set `DRY_RUN=1` first: the script then prints the table and the issue text and calls no `gh`. Without it the script needs the `gh` command signed in, because it edits issues. `GH_TOKEN` is `${{ github.token }}` in the workflow. `PIN_OVERRIDE_<NAME>` replaces the version this repository is at, to try a newer-release case.

The schedule, the `GH_TOKEN` and the issue permission exist only on GitHub.

## See also

- [[_index]]
- [[From Push to Release]]
- [[Build and Test]]
