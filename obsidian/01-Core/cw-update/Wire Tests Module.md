---
tags: [core, cw-update, module]
---

# Wire Tests Module

> Drives the check and the download against a stand-in for GitHub, so no network is needed.

## What it does

Tests for the check and the download that run through real HTTP, but against a small server in the test process instead of GitHub. No network is needed. The module exists only in test builds.

## Source

- `crates/cw-update/src/wire_tests.rs` — module `cw_update::wire_tests`

## How it works

`serve` binds a local port, spawns a thread, and answers each request by looking up its path in a shared route table. A route is either a status with a body or a 302 redirect. Unknown paths get 404. Routes can be added after the server starts, because the test needs the address first.

`github_at` builds a stand-in that offers version 0.2.0 at a chosen `releases/latest` path. Its answer names a zip and a `.sha256` file under the stand-in's address. The zip sits behind a redirect, as GitHub sends assets to another host. `github` is the same with the release under the old repository name only, so the new name answers 404. `release_at` runs `check` against it.

The tests cover:

- a newer release found and downloaded through the redirect, leaving no `.part` file;
- a wrong checksum, which deletes the download;
- a package over a tiny limit (through `download_limited`), which is refused;
- the repository under its new name asked first, and the old name asked after a 404 only;
- no release under either name (404), a rate limit (403) and no listener at all, which are up to date or unavailable.

## Items

- `fn serve() -> (String, Routes)` — answer requests by path until the test ends. Routes can be added after the server is bound, once its address is known.
- `const LATEST_NEW: &str` — where the release is asked for: the repository under its new name first, then under its old one.
- `fn github(package: &[u8], sha256: &str) -> String` — A stand-in that offers 0.2.0 under the repository's old name: `package`, behind a redirect, and a `.sha256` file naming `sha256`. The new name has no release (404).
- `fn github_at(latest: &str, package: &[u8], sha256: &str) -> (String, Routes)` — `github`, with the release at `latest`. Returns the stand-in's address and its routes.

And 15 more private items with no comment.

## Depends on

- [[Logs Module]] — uses `flush`
- [[Download Module]] — uses `download_limited`
- [[Release Module]] — uses `check`
- [[Key]] — uses `path`
- [[Release]] — uses `Release`

## Tested by

9 tests inline in `crates/cw-update/src/wire_tests.rs`.

```sh
cargo test -p cw-update --lib wire_tests::
```

## What the tests protect

This module is made of tests, so it protects the update check and download as a whole over real HTTP, against a local stand-in for GitHub.

What a failing test would tell you:

- The check finds a newer release, follows the redirect GitHub uses for assets, and keeps the exact bytes under the real name, with no `.part` file left. It also says up to date when the version is already the latest.
- The renamed repository is asked first. When it has a release, the old name is never asked. A 404 there moves on to the old name, and a release found only under the old name can still be downloaded. Any other failure under the new name, such as status 429, is reported as unavailable and not passed over.
- A package whose hash differs from its `.sha256` file is refused with a checksum message and deleted.
- A package over the size limit is refused while streaming and leaves nothing behind.
- No release under either name is up to date, a rate limit is unavailable with a retry hint, and a closed port is unavailable.

What they leave unprotected: anything that needs https, so the https-only redirect rule and the repository-address rule are not reached here (inline tests in the release module cover the address rule). Also unprotected: a broken connection mid-download, a draft release, a missing checksum file, a release that has only the CodeWiki-named package, and unpacking or installing, which other modules own.

## Gotchas

- The stand-in uses http, so `agent` turns `https_only` off for it. The redirect, https-only and repository-address checks are not exercised here. `from_repository` skips any `api_base` other than GitHub's, so the stand-in may serve files from anywhere.
- The server thread never stops. It lives until the test process ends.
- Each `github` call starts its own server and port, so tests do not share routes.
- The two repository paths (`LATEST_NEW` and `LATEST`) are hard-coded. If the names in `REPOSITORIES` change, these tests fail with 404 answers, which read as up to date.
- The stand-in's old-name route only answers when the new name gives 404, so a test that sets a different status under the new name changes which path is taken.

## See also

- [[_index]]
- [[cw-update]]
