---
tags: [core, cl-update]
---

# Release

> A release newer than the running program.

## What it does

`Release` describes one update the app can install: its version, the zip file name, the address of the zip and the address of its `.sha256` file. It exists only when a newer release was found, so holding one means an update is available.

## Source

- `crates/cl-update/src/release.rs` — definition of `Release`

## How it works

`parse` in [[Release Module]] builds it from GitHub's answer. The zip name is `CodeLore-<version>-windows-x64.zip`. When the release has no such package with its checksum, `parse` takes `CodeWiki-<version>-windows-x64.zip` instead, which is how a release made before the rename is found. The two addresses are the download links of the assets with the matching names. [[Download Module]] reads `sha256_url` and `zip_url`. `install` in [[cl-update]] passes the version on to unpacking.

## Items

Declared as `pub struct Release`.

## Used by

- [[Download Module]] — from `download`, `download_limited`
- [[Release Module]] — from `Check`, `parse`
- [[Update Module]] — from `State`, `available`
- [[cl-update]] — from `install`
- [[Wire Tests Module]] — from `release_at`
- [[Settings Pages Module]] — from `updates_offer_what_the_state_allows`

## Tested by

7 tests inline in `crates/cl-update/src/release.rs`.

- [[Tests of legacy-names]] — `crates/legacy-names/tests/shims.rs`

```sh
cargo test -p cl-update --lib release::
cargo test -p legacy-names --test shims
```

## What the tests protect

`Release` has no logic of its own; the tests check what is built into it.

- A newer release gets the version from the tag, the package name `CodeLore-<version>-windows-x64.zip`, and the zip and checksum addresses from the matching assets.
- When both names are offered the CodeLore one is used. When only the CodeWiki pair exists, that pair is used. A zip is never combined with the checksum of the other name.
- A release missing the zip or its checksum gives no `Release`, only an unavailable answer that names the missing file.
- Pre-releases and older versions give no `Release`.
- A `Release` from a real GitHub answer must point at this project's downloads, under the new or the old repository name. This rule is tested on `Release` values built by hand.
- In the wire tests the found `Release` is used by the download from end to end.

The legacy-names shim tests do not build a `Release`.

Unprotected: the field values for a tag that disagrees with its asset names, because only the matching names are looked up, and equality of two releases, which the tests use but do not check by itself.

## Gotchas

- A `Release` is never built without both addresses. A release with the zip but no checksum file is reported as unavailable, not as a half-filled `Release`.
- The version comes from the tag with a leading `v` removed, and the asset names are built from that version, so a tag and an asset name that disagree give no `Release`.
- `zip_name` may start with `CodeWiki` for an old release. Code that builds a path from it must not assume the new name.

## See also

- [[_index]]
- [[Release Module]]
