---
tags: [core, cw-update, module]
---

# Release Module

> Asking GitHub for the latest release.

## What it does

Asks GitHub for the latest release of the CodeLore repository and says whether it is newer than the running program. If the repository under the new name has no release, it asks the old CodeWiki repository too, so an install from before the rename still finds updates. The answer is a `Check`: a newer [[Release]], up to date, or unavailable with a reason. It also holds the shared HTTP agent and User-Agent string that [[Download Module]] reuses.

## Source

- `crates/cw-update/src/release.rs` — module `cw_update::release`

## How it works

`check` parses the current version, then goes through `REPOSITORIES` in order. For each one it sends `GET /repos/<repository>/releases/latest` to `api_base`, through `latest`. The base is GitHub's API in production and a local stand-in in tests.

- 404 means this repository has no release: `check` asks the next one. A 404 from the last one means there is no release yet: `UpToDate`.
- 403 or 429 means a rate limit: `Unavailable`, with no further repository asked.
- Any other failure, such as no network, is `Unavailable` with the error text.

On success `from_repository` wraps `parse`. `parse` reads the JSON. It returns `UpToDate` for a draft, a pre-release, a pre-release tag, or a version not above the current one. It strips a leading `v` from the tag. It then looks for a package and its checksum: first `CodeLore-<version>-windows-x64.zip` with the same name plus `.sha256`, else the same pair under the name `CodeWiki-`, for a release made before the rename. Both files of a pair must exist, and a zip is never taken with the other name's checksum. If neither pair exists the result is `Unavailable`, naming the CodeLore file.

`from_repository` then checks the file addresses, see Gotchas.

## Items

- [[Release]] — A release newer than the running program.
- `pub enum Check` — the answer to a check.
- `pub(crate) fn agent(https_only: bool) -> ureq::Agent` — `https_only` refuses any request that is not https, a redirect included. It is on for every https address, so that an answer from GitHub cannot send a download on to plain http; a stand-in on http has it off.
- `pub(crate) fn user_agent() -> String` — internal function, returns `String`; called by `get`, `latest`.
- `pub fn check(api_base: &str, current: &str) -> Check` — ask `api_base` (GitHub's API, or a stand-in) for the latest release of CodeLore and compare it with `current`. Each of `REPOSITORIES` is asked in turn while GitHub answers 404 (no such repository, or no release in it); only the last one's 404 means that there is no release yet.
- `enum Latest` — what GitHub answered about the latest release of one repository.
- `fn latest(api_base: &str, repository: &str) -> Latest` — private function, returns `Latest`; called by `check`.
- `fn from_repository(api_base: &str, check: Check) -> Check` — A release that GitHub described must have its files among the release downloads of one of `REPOSITORIES` at GitHub. The package is run before it is installed (`codelore.exe --version`), and its checksum comes from the same answer, so the address is what says whose package it is. A stand-in (another `api_base`) may serve its files from anywhere.
- `pub(crate) fn parse(text: &str, current: &Version) -> Check` — read GitHub's answer to `GET /repos/{owner}/{repo}/releases/latest`.

And 2 more private items with no comment.

## Depends on

- [[cw-update]] — uses `GITHUB_API`, `REPOSITORIES`
- [[Release]] — uses `Release`

## Used by

- [[Wire Tests Module]] — from `a_newer_release_is_found_and_downloaded_through_a_redirect`, `a_rate_limit_is_not_an_answer`, `another_failure_under_the_new_name_is_not_passed_over`, `no_network_is_not_an_answer`
- [[Update Module]] — from `check`, `from_check`
- [[codelore-app]] — from `show_check`
- [[Download Module]] — from `get`

## Tested by

7 tests inline in `crates/cw-update/src/release.rs`.

- [[Tests of legacy-names]] — `crates/legacy-names/tests/shims.rs`

```sh
cargo test -p cw-update --lib release::
cargo test -p legacy-names --test shims
```

## What the tests protect

Inline tests hold the reading of GitHub's answer and the rule about whose files may be installed:

- A release must name its files at one of this project's own release download addresses when the real GitHub API is used. The old and the new repository name both pass. A file elsewhere, on plain http, in another account's repository, or not under `releases/download` makes it unavailable. A stand-in API may serve from anywhere, and an up-to-date answer passes unchanged.
- A newer release names its package and checksum from the asset list.
- The CodeLore package is preferred when both names are present, the CodeWiki one is taken when it is the only pair, and a package is never mixed with the other name's checksum.
- The same or an older release is up to date, and pre-releases are never offered, even when marked as a full release.
- A release without the package or its checksum cannot be installed, and says which file is missing.
- An unreadable answer or a tag that is no version is unavailable.

The wire tests add `check` against a local stand-in: a newer release found, the new repository name asked first and the old one never asked when the new one answers, a 404 under the new name leading to the old one, another failure such as 429 under the new name not passed over, no release under either name as up to date, a rate limit as unavailable with "try again later", and no listener as unavailable.

The legacy-names shim tests reach this crate only through the updater's version parse and check nothing here.

Unprotected: an unreadable current version, a draft release, the connect and read timeouts, and the https-only setting of `agent`, because the stand-in runs on plain http.

## Gotchas

- With real GitHub as `api_base`, both file addresses must start with a release download address of one of `REPOSITORIES` (compared in lower case). Otherwise the release is `Unavailable`. The reason: the package is run before it is installed, and its checksum comes from the same answer, so the address is what proves whose package it is. A stand-in on another `api_base` is exempt.
- Only a 404 moves on to the old repository name. A 403 or 429 stops the check at once, even under the new name.
- A release made before the rename carries `CodeWiki-` file names, so `Release.zip_name` may start with `CodeWiki`, not `CodeLore`.
- `agent` turns `https_only` on for every https address, so a redirect to plain http fails.
- The agent sets no total time limit, since a download may take minutes. It limits only connect (15 seconds) and each read (30 seconds).
- A pre-release is never offered, even if the answer marks it as a full release. The check looks at the tag too.
- An unreadable current version gives `Unavailable`, not a panic.

## See also

- [[_index]]
- [[cw-update]]
