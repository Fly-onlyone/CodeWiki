---
tags: [operations, ci-workflow]
---

# CI Workflow (release.yml)

> GitHub Actions workflow in `.github/workflows/release.yml`, named `Release`: 1 job, started by `push`, `pull_request`, and `workflow_dispatch`.

## What it checks

This workflow builds the Windows package of CodeLore, and on a version tag it publishes it as a GitHub Release. The package is a zip, which the app uses to update itself and which can be installed by hand, and a setup program, with a `.sha256` file for each. A second zip under the old name, `CodeWiki-<version>-windows-x64.zip`, is a byte-identical copy: the updater of CodeWiki 0.10 looks for that name, so a release carries six files.

On a tag that starts with `v`, a green run means four things. The tag matches the workspace version in `Cargo.toml`. The package built, with its setup program (a release must not go out without it). The old-name zip has the same bytes as the new one. The release exists, with the files, their checksums and the release notes. When the repository has a Sentry token, the debug files were also uploaded, so crash reports can name the functions.

On a pull request, on a push to `main` that changes the packaging scripts or this workflow, and on a manual run, it builds the same package as a dry run. The files are kept as a workflow artifact for seven days and nothing is published. A green dry run says that the packaging still works. A tag always runs, because GitHub does not read path filters for tags.

## Source

- `.github/workflows/release.yml` — workflow file

## Triggers

- `push` — tags: `v*`; branches: `main`; paths: `scripts/package.ps1`, `scripts/install.ps1`, `scripts/uninstall.ps1`, `scripts/setup/**`, `scripts/release-notes.ps1`, `.github/workflows/release.yml`.
- `pull_request` — paths: `scripts/package.ps1`, `scripts/install.ps1`, `scripts/uninstall.ps1`, `scripts/setup/**`, `scripts/release-notes.ps1`, `.github/workflows/release.yml`.
- `workflow_dispatch`

## Jobs

Environment variables for every job: `CARGO_TERM_COLOR`.

- `package`: Runs on `windows-latest`. Points at [[CodeWiki (codewiki-python)]] and [[Scripts Folder]]. Secrets: `SENTRY_AUTH_TOKEN`. Environment variables: `IS_TAG`, `CODELORE_SENTRY_DSN`, `ZIP`, `LEGACY_ZIP`, `SETUP`, `GH_TOKEN`, `VERSION`, `SENTRY_AUTH_TOKEN`, `SENTRY_ORG`, `SENTRY_PROJECT`, `RELEASE`, and `SYMBOLS`.
  - `actions/checkout@v7`
  - `dtolnay/rust-toolchain@stable`
  - `Read the version`
  - `Build and package`
  - `Write the release notes`
  - `actions/upload-artifact@v7`
  - `Publish the release`
  - `Look for a Sentry token`
  - `Send the debug files to Sentry`

## When it fails

- **`Read the version`**: on a tag, the tag does not match the version in `Cargo.toml`. Change the version or push a matching tag. It also fails when `Cargo.toml` has no workspace version line.
- **`Build and package`**: `scripts/package.ps1` failed, the setup program was not built, or a zip, setup file or `.sha256` is missing. The setup program is missing when no Inno Setup compiler was found on the runner. A message that the old-name zip is not a copy means `package.ps1` wrote two different zips. Read the output of the script above that line. The build is a release build with no cache and a 90 minute limit, so a timeout means the build itself grew slow.
- **`Write the release notes`**: a failure in `scripts/release-notes.ps1`. The notes read the history and the tags, which need the full checkout the job makes, and expect the highlights file for the version under `docs/releases`.
- **Upload of the artifact**: it fails when a file is missing, because the step treats that as an error.
- **`Publish the release`**: runs only on a tag. A failure usually means the release for that tag already exists, or the tag does not exist (`--verify-tag`).
- **The two Sentry steps**: a separate step looks for the token. If the upload fails, read the message of the `sentry-cli` call named in the error. A repository without the token skips the upload, and the release is still published.

## Run it locally

The workflow runs PowerShell on a Windows runner. On a Windows machine with Rust and Inno Setup, the build and the notes can be tried from the repository root in PowerShell:

```sh
./scripts/package.ps1
./scripts/release-notes.ps1 @tag -OutFile dist/release-notes.md
```

The second line needs `$tag` set first. The workflow sets it to `@{ Tag = $env:GITHUB_REF_NAME }` on a tag and to `@{}` otherwise, and the script takes the version from `Cargo.toml` when no tag is given. The workflow also sets `ZIP`, `LEGACY_ZIP` and `SETUP` for the package step from the version. Leave the Sentry variable unset, and the programs built never report.

What cannot be run locally: the publish step, which needs the job's token and an existing tag, and the upload of debug files, which needs the secret `SENTRY_AUTH_TOKEN`. The runner image, which has the Inno Setup compiler, is also not the same as a developer machine.

## See also

- [[_index]]
- [[From Push to Release]]
- [[Build and Test]]
