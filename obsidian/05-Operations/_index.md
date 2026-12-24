---
tags: [moc, operations]
---

# Operations — Map of Content

> How to build, test and run the project.

## Notes

- [[Build and Test]] — commands and automation that build, check and test the repository.
- [[CI Workflow (action-test.yml)]] — GitHub Actions workflow in `.github/workflows/action-test.yml`, named `Action`: 1 job, started by `push`, `pull_request`, and `workflow_dispatch`.
- [[CI Workflow (ci.yml)]] — GitHub Actions workflow in `.github/workflows/ci.yml`, named `CI`: 3 jobs, started by `push`, `pull_request`, and `workflow_dispatch`.
- [[CI Workflow (docker.yml)]] — GitHub Actions workflow in `.github/workflows/docker.yml`, named `Docker`: 1 job, started by `push`, `pull_request`, and `workflow_dispatch`.
- [[CI Workflow (release.yml)]] — GitHub Actions workflow in `.github/workflows/release.yml`, named `Release`: 1 job, started by `push`, `pull_request`, and `workflow_dispatch`.
- [[CI Workflow (security.yml)]] — GitHub Actions workflow in `.github/workflows/security.yml`, named `Security`: 2 jobs, started by `push`, `pull_request`, `schedule`, and `workflow_dispatch`.
- [[CI Workflow (upstream.yml)]] — GitHub Actions workflow in `.github/workflows/upstream.yml`, named `Upstream`: 1 job, started by `schedule` and `workflow_dispatch`.
- [[From Push to Release]] — how a push becomes a checked, built and released version: the workflows and what starts each.
- [[Testing]] — how the tests of the repository run, and the code they leave out.

## See also

- [[_HOME]]
