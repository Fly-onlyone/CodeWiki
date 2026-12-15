---
tags: [operations]
---

# From Push to Release

> How a push becomes a checked, built and released version: the workflows and what starts each.

## Source

- `.github/dependabot.yml` — Dependabot configuration
- `.github/workflows/ci.yml` — workflow file
- `.github/workflows/security.yml` — workflow file
- `.github/workflows/action-test.yml` — workflow file
- `.github/workflows/docker.yml` — workflow file
- `.github/workflows/release.yml` — workflow file
- `.github/workflows/upstream.yml` — workflow file

## How it works

```mermaid
flowchart LR
    e0["push, pull_request"]
    e1["workflow_dispatch"]
    e2["schedule"]
    w0["action-test.yml"]
    w1["ci.yml"]
    w2["docker.yml"]
    w3["release.yml"]
    w4["security.yml"]
    w5["upstream.yml"]
    e0 --> w0
    e1 --> w0
    e0 --> w1
    e0 --> w2
    e1 --> w2
    e0 --> w3
    e1 --> w3
    e0 --> w4
    e2 --> w4
    e1 --> w4
    e2 --> w5
    e1 --> w5
```

The diagram shows which events start which workflow. No workflow calls another, so each one starts on its own from its events, and none waits for another.

**On a push to `main`**, [[CI Workflow (ci.yml)]] and [[CI Workflow (security.yml)]] always run. [[CI Workflow (action-test.yml)]] runs only when `action.yml` or its own file changed, and [[CI Workflow (release.yml)]] only when the packaging scripts or its own file changed.

**On a pull request**, the same workflows run on the same path rules. [[CI Workflow (docker.yml)]] joins them when the image inputs change, and it builds without pushing. A new push to a pull request cancels the older run of the same workflow. Runs on `main` are not cancelled.

**On a tag** that starts with `v`, [[CI Workflow (release.yml)]] builds the Windows package and publishes the GitHub Release, and [[CI Workflow (docker.yml)]] builds and pushes the image to the container registry.

**On a schedule**, two workflows run every Monday. [[CI Workflow (security.yml)]] scans the history for secrets and checks the dependencies for advisories. [[CI Workflow (upstream.yml)]] compares the locked `gpui-kit`, `gpui-mui` and `gpui-kinetic` with crates.io and keeps one issue labelled `upstream` open while any is newer.

**On a manual start**, every workflow that lists `workflow_dispatch` can be run by hand. `ci.yml` cannot.

**Dependabot** opens pull requests every week for the GitHub Actions and the Rust dependencies. Actions updates come in one group, minor and patch Rust updates in another, with at most five Rust pull requests open. `gpui-kit` is ignored: it is pinned exactly and bumped by hand, and the Upstream issue tells the owner a newer one is out. `gpui-mui` and `gpui-kinetic` are not ignored. Each pull request runs the checks above, so `cargo deny` can refuse a dependency that brings an advisory.

## Depends on

- [[CI Workflow (action-test.yml)]] — started by `push`, `pull_request`, and `workflow_dispatch`
- [[CI Workflow (ci.yml)]] — started by `push` and `pull_request`
- [[CI Workflow (docker.yml)]] — started by `push`, `pull_request`, and `workflow_dispatch`
- [[CI Workflow (release.yml)]] — started by `push`, `pull_request`, and `workflow_dispatch`
- [[CI Workflow (security.yml)]] — started by `push`, `pull_request`, `schedule`, and `workflow_dispatch`
- [[CI Workflow (upstream.yml)]] — started by `schedule` and `workflow_dispatch`

## Gotchas

- Nothing in the workflows makes a release wait for `ci.yml`. A tag starts `release.yml` and `docker.yml` whether or not the checks on that commit are green. Wait for green on `main` before you push the tag.
- The tag must match the version in `Cargo.toml`, or the release job stops at its first step.
- A change that touches none of the listed paths starts neither `release.yml` nor `action-test.yml`, so a broken packaging script is found only when it changes or on a tag.
- `release.yml` builds a dry run on a pull request, and it publishes nothing. Only a tag publishes.
- Dependabot cannot write the wiki. The wiki step of `ci.yml` skips its pull requests, but the push to `main` that merges one must carry a `docs(wiki)` commit or that run fails.
- The Sentry upload needs a repository secret. Without it the release is published and the upload is skipped.
- `ci.yml` tests this repository's code. `action-test.yml` tests only the action's steps, with a released CodeWiki, so a bug fixed in the code reaches the action only after the next release.
- `upstream.yml` needs `issues: write` and, as a scheduled workflow, runs only from the default branch. It reports; it never opens a pull request or builds against the newer version.

## See also

- [[_index]]
- [[Build and Test]]
- [[Testing]]
