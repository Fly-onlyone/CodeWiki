---
tags: [operations, ci-workflow]
---

# CI Workflow (docker.yml)

> GitHub Actions workflow in `.github/workflows/docker.yml`, named `Docker`: 1 job, started by `push`, `pull_request`, and `workflow_dispatch`.

## What it checks

This workflow builds the backend Docker image from `Dockerfile`, and on a version tag it also publishes the image. The image is what the CodeLore GitHub Action runs on Linux, so a broken image breaks the action for every user.

On a pull request that changes what the image is built from (`Dockerfile`, `.dockerignore`, `Cargo.lock`, `rust-toolchain.toml` or this workflow), it only builds the image and pushes nothing. A green run says the image still builds. On a tag that starts with `v`, it builds and pushes the image to the GitHub Container Registry under the version and the major and minor numbers, and under both names: `codelore`, and the old name `codewiki`, which pinned CodeWiki users and the action for versions before 0.11.0 still pull. A manual run builds without a tag, so its metadata gives no version tag. A pre-release tag gets only its own version.

A change that touches none of those files does not start it on a pull request, so the image is not rebuilt for ordinary code changes.

## Source

- `.github/workflows/docker.yml` — workflow file

## Triggers

- `push` — tags: `v*`.
- `pull_request` — paths: `Dockerfile`, `.dockerignore`, `Cargo.lock`, `rust-toolchain.toml`, `.github/workflows/docker.yml`.
- `workflow_dispatch`

## Jobs

- `image`: Runs on `ubuntu-latest`. Secrets: `GITHUB_TOKEN`.
  - `actions/checkout@v7`
  - `docker/setup-buildx-action@v4`
  - `docker/login-action@v4`
  - `docker/metadata-action@v6`
  - `docker/build-push-action@v7`

## When it fails

- **Checkout, `setup-buildx-action` or `login-action`**: a runner or registry problem. Run the job again first. The login runs only when the event is not a pull request, and it uses the job's own token, so a failure there on a tag usually means the job lost the `packages: write` permission.
- **`metadata-action`**: the tag is not a version. The `semver` patterns need a tag like `v0.11.0`.
- **`build-push-action`**: the image build failed. Read the build log for the failing `Dockerfile` step, then build the same image locally and fix it there. A change to `Cargo.lock` or `rust-toolchain.toml` can break it without a `Dockerfile` change. The push fails when the registry refuses a name or the permission. Both image names go out in one push, so one refused name fails the run.

The job stops after 60 minutes. The build cache is stored by GitHub Actions. A strange build error that does not repeat locally may be a stale cache: run it again.

## Run it locally

The workflow has no shell commands of its own: every step is an action. The build it runs can be tried with Docker from the repository root:

```sh
docker build .
```

This is the build the workflow starts with `context: .`, without the cache and without a push. The tags and labels come from `docker/metadata-action`, which has no local equivalent.

What cannot be run locally: the push to the registry, which needs the job's token with `packages: write`, the tags that the metadata step makes from a pushed version tag, and the GitHub Actions build cache.

## See also

- [[_index]]
- [[From Push to Release]]
- [[Build and Test]]
