---
tags: [operations, ci-workflow]
---

# CI Workflow (release.yml)

> GitHub Actions workflow in `.github/workflows/release.yml`, named `Release`: 1 job, started by `push`, `pull_request`, and `workflow_dispatch`.

## What it checks

This workflow builds the Windows package of CodeWiki, and on a version tag it publishes it as a GitHub Release. The package is a zip, which the app uses to update itself and which can be installed by hand, and a setup program, with a `.sha256` file for each.

On a tag that starts with `v`, a green run means three things. The tag matches the workspace version in `Cargo.toml`. The package built, with its setup program (a release must not go out without it). The release exists, with the files, their checksums and the release notes. When the repository has a Sentry token, the debug files were also uploaded, so crash reports can name the functions.

On a pull request, on a push to `main` that changes the packaging scripts or this workflow, and on a manual run, it builds the same package as a dry run. The files are kept as a workflow artifact for seven days and nothing is published. A green dry run says that the packaging still works. A tag always runs, because GitHub does not read path filters for tags.

## Source

- `.github/workflows/release.yml` — workflow file

## Triggers

- `push` — tags: `v*`; branches: `main`; paths: `scripts/package.ps1`, `scripts/install.ps1`, `scripts/uninstall.ps1`, `scripts/setup/**`, `scripts/release-notes.ps1`, `.github/workflows/release.yml`.
- `pull_request` — paths: `scripts/package.ps1`, `scripts/install.ps1`, `scripts/uninstall.ps1`, `scripts/setup/**`, `scripts/release-notes.ps1`, `.github/workflows/release.yml`.
- `workflow_dispatch`

## Jobs

Environment variables for every job: `CARGO_TERM_COLOR`.

- `package`: Runs on `windows-latest`. Points at `Cargo.toml` and [[Scripts Folder]]. Secrets: `SENTRY_AUTH_TOKEN`. Environment variables: `IS_TAG`, `CODEWIKI_SENTRY_DSN`, `SETUP`, `ZIP`, `GH_TOKEN`, `VERSION`, `SENTRY_AUTH_TOKEN`, `SENTRY_ORG`, `SENTRY_PROJECT`, `RELEASE`, and `SYMBOLS`.
  - `actions/checkout@v7`
  - `dtolnay/rust-toolchain@stable`
  - `Read the version`
  - `Build and package`
  - `Write the checksums`
  - `Write the release notes`
  - `actions/upload-artifact@v7`
  - `Publish the release`
  - `Look for a Sentry token`
  - `Send the debug files to Sentry`

## When it fails

- **`Read the version`**: on a tag, the tag does not match the version in `Cargo.toml`. Change the version or push a matching tag. It also fails when `Cargo.toml` has no workspace version line.
- **`Build and package`**: `scripts/package.ps1` failed, or the setup program was not built. The step says the setup program was not built when no Inno Setup compiler was found on the runner. Read the output of the script above that line. The build is a release build with no cache and has a long timeout, so a timeout means the build itself grew slow.
- **`Write the checksums` and `Write the release notes`**: a missing zip or setup file, or a failure in `scripts/release-notes.ps1`. The notes read the history and the tags, which need the full checkout the job makes. The notes also expect the highlights file for the version under `docs/releases`.
- **Upload of the artifact**: it fails when a file is missing, because the step is set to treat that as an error.
- **`Publish the release`**: runs only on a tag. A failure usually means the release for that tag already exists, or the tag does not exist (`--verify-tag`).
- **The two Sentry steps**: the token is found by a separate step. If the upload fails, read the message of the `sentry-cli` call named in the error. A repository without the token skips the upload, and the release is still published.

## Run it locally

The workflow runs PowerShell on a Windows runner. On a Windows machine with Rust and Inno Setup, the build and the notes can be tried from the repository root in PowerShell:

```sh
./scripts/package.ps1
./scripts/release-notes.ps1 @tag -OutFile dist/release-notes.md
```

The second line needs `$tag` set first. The workflow sets it to `@{ Tag = $env:GITHUB_REF_NAME }` on a tag and to `@{}` otherwise, and the script takes the version from `Cargo.toml` when no tag is given. Leave `SENTRY_DSN` unset, and the programs built never report.

What cannot be run locally: the publish step, which needs the job's token and an existing tag, and the upload of debug files, which needs the secret `SENTRY_AUTH_TOKEN`. The runner image, which has the Inno Setup compiler, is also not the same as a developer machine.

## See also

- [[_index]]
- [[From Push to Release]]
- [[Build and Test]]
