---
tags: [integration]
---

# semver

> The `semver` crate parses and compares version numbers such as `0.5.0`.

## What it does

The `semver` crate parses and compares version numbers such as `0.5.0`. The self-update code uses it to decide whether a GitHub release is newer than the running program, and to check that an unpacked package holds the version it should.

## Used for

Imported by 3 source files. Main users:

- [[Release Module]] — imports `Version`
- [[Stage Module]] — imports `Version`
- [[cl-update]] — imports `Version`

## Configuration

- `crates/cl-client/Cargo.toml`, `crates/cl-update/Cargo.toml`, `crates/legacy-names/Cargo.toml` — declare the dependency: version `1.0.28`, locked `1.0.28`

## Wire-up

`cl-update` re-exports `Version` from its root, so other crates use `cl_update::Version`.

Three places use it.

- `check` in the release module reads the running version with `Version::parse`, then asks each of the `REPOSITORIES` (CodeLore's, then CodeWiki's) for its latest release while GitHub answers 404. `parse` reads the release's tag, with a leading `v` removed, and compares the two. The package name is built from the new version: `CodeLore-<version>-windows-x64.zip` with its `.sha256` file. When the release has no such pair, `CodeWiki-<version>-windows-x64.zip` with its own `.sha256` is taken instead.
- `stage` unpacks a package, checks that it holds every program of `PROGRAMS`, and calls `program_version`. That runs `codelore.exe --version`, reads the second word of the output with `parse_version_line`, and checks it equals the expected `Version`.
- `install` calls `program_version` again on the installed `codelore.exe`. When that version is the release's or higher, because another copy of the app updated first, it returns `AlreadyCurrent` and swaps nothing.

## Auth mode

No sign-in. The crate only parses text and compares values, and it needs no secret.

## Gotchas

- A release counts as newer only when its version is higher and has no pre-release part. A tag such as `1.0.0-rc.1` gives `UpToDate`. A release GitHub marks as draft or pre-release is skipped before that.
- A tag that is not a valid version gives `Unavailable` with the reason, not a crash. So does a running version that cannot be read.
- A package name counts only with its own checksum file: a CodeLore zip with a CodeWiki checksum is `Unavailable`.
- The text `--version` prints must hold the version as its second word, as clap prints it. A different format fails the stage step.
- If the package's own version differs from the release's, `stage` refuses it.
- `program_version` stops a program that does not answer within 20 seconds, since a virus scan can hold a program that never ran before.
- If the installed program's version cannot be read, `install` does not take the `AlreadyCurrent` shortcut and goes on to swap.

## See also

- [[_index]]
