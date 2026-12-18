---
tags: [core, cw-update]
---

# cw-update

> Self-update of an installed CodeWiki: release check, download, verification and file swap.

## What it does

Lets an installed CodeWiki update itself. The desktop app asks GitHub for the latest release. If the user accepts, this crate downloads the package, verifies it, unpacks it, checks that the new program starts, stops the backend and swaps the files in. Only a copy set up by `install.ps1` updates itself; a development build or an unpacked package does not.

## Source

- `crates/cw-update/Cargo.toml` — package manifest
- `crates/cw-update/src/lib.rs` — crate root

## How it works

`installed_dir` finds the installation: the folder of the running program, if `is_installation` says it holds `uninstall.ps1` and no `install.ps1`. `api_base` gives the API address, which an environment variable can override for tests.

`install` runs the whole update inside the `.update` folder:

1. `download` in [[Download Module]] fetches and verifies the zip.
2. `stage` in [[Stage Module]] unpacks it and checks its version.
3. If the installed `codewiki.exe` already has this version or a newer one (another app copy updated first), it returns `AlreadyCurrent`.
4. It calls the `stop_backend` function the caller passed in.
5. `swap` in [[Swap Module]] replaces the files. Windows lets a running program be renamed but not replaced, so each replaced file is first renamed to `<name>.old`, and programs still running keep running from it.
6. `record_version` in [[Apps Entry Module]] updates the version shown in Windows Settings.

A failure up to and including the swap leaves the installation as it was, and the message says "nothing was changed". The one exception is a swap that could not be undone. `recover_and_clean`, run when the app starts, undoes an interrupted swap and deletes the `.old` files. `relaunch` starts the new app with the installation as working folder, at normal priority. Checking for a release is done by `check` in [[Release Module]].

## Items

Modules:

- [[Apps Entry Module]] — the setup program's entry in Windows Settings > Apps.
- [[Download Module]] — downloading a package and checking it against its `.sha256` file.
- [[Release Module]] — asking GitHub for the latest release.
- [[Stage Module]] — unpacking a verified package and checking that its programs start.
- [[Swap Module]] — replacing the files of an installation, and undoing it.
- [[Wire Tests Module]] — drives the check and the download against a stand-in for GitHub, so no network is needed.

Defined at the crate root:

- `pub const REPOSITORY: &str` — GitHub repository whose releases are offered.
- `pub const URL_ENV: &str` — overrides the GitHub API address, for tests against a stand-in server.
- `pub(crate) const GITHUB_API: &str` — internal constant; used by `api_base`, `from_repository`.
- `pub const UPDATE_DIR: &str` — folder inside the installation that holds downloads, the unpacked package and the swap journal. Inside the installation, so every move is a rename on one volume.
- `pub const PROGRAMS: [&str; 3]` — the programs a package must hold.
- `pub fn api_base() -> String` — address of the GitHub API: `URL_ENV` when set, otherwise GitHub's.
- `pub fn is_installation(dir: &Path) -> bool` — whether `dir` is an installation made by `install.ps1`. It copies `uninstall.ps1` but not `install.ps1`; an unpacked package holds both and a development build neither.
- `pub fn installed_dir() -> Option<PathBuf>` — the installation this program runs from, if it was installed.
- `pub enum Installed` — what `install` did.
- `install` — download, verify and unpack `release`, then stop the backend with `stop_backend` and swap the files of the installation at `install`. On an error before the swap, or in it, the installation is left as it was and the message says so; the one exception, a swap that could not be undone, says that instead.
- `pub fn relaunch(install: &Path, args: &[OsString]) -> Result<(), String>` — start the installed app with `args`, the way the Start Menu shortcut does.

## Depends on

- [[Apps Entry Module]] — uses `APPS_ENTRY`, `record_version`
- [[Stage Module]] — uses `program_version`, `stage`
- [[Download Module]] — uses `download`
- [[Swap Module]] — uses `swap`
- [[Release]] — uses `Release`

## Used by

- [[Swap Module]] — from `journal_path`, `leftovers`, `recover_and_clean`
- [[codewiki-app]] — from `install_update`, `start_updates`
- [[Autostart Module]] — from `enabled`, `set`
- [[Release Module]] — from `check`, `from_repository`
- [[Update Module]] — from `check`
- [[Stage Module]] — from `stage`

## Tested by

30 tests inline in the crate's source files.

```sh
cargo test -p cw-update
```

## What the tests protect

All tests live inside the crate and need no network: GitHub is replaced by a local stand-in server.

What they hold in place:

- Which folders count as an installation: only a copy with the uninstall script and without the install script. A development build and an unpacked package do not.
- The check and download, end to end over HTTP: a newer release is found and downloaded through a redirect, a bad checksum or a too-large package is refused and leaves nothing behind, and no release, a rate limit or no network gives an answer that is not an update. Inline release tests add the rule that real GitHub files must come from this repository.
- Staging: the version line is read, and a zip without the programs is rejected.
- The swap: every file replaced with the old one set aside, a failed swap rolled back, a swap cut short undone at the next start, leftovers cleaned, and the old graphics-card worker folder removed.
- The Apps entry is written only when it exists (Windows only).

Unprotected: `install` itself, the whole sequence of download, stage, version check, backend stop, swap and Apps update, is not run by any test. The same holds for `relaunch`, `installed_dir`, `api_base`, the `AlreadyCurrent` shortcut, and the rule that a failed backend stop leaves everything unchanged. The pieces are tested one by one, so a wrong order in `install` would pass.

## Gotchas

- Folder `.update` lives inside the installation on purpose, so every move is a rename on one volume.
- A failed Apps-entry update is only logged. It does not undo a working update.
- `relaunch` starts the new app with the installation folder as working directory. The app treats a working folder that is a repository as the one to open, so the old app's folder must not be passed on.
- `relaunch` sets the normal priority class on Windows. The old app may run at idle priority in efficiency mode, and a child process would inherit that.
- `.old` files stay until the next start of the app, because the running programs still use them.
- `install` takes the backend stop as a closure, so this crate does not know how the backend runs.
- `PROGRAMS` lists the three programs a package must hold. A package missing one is rejected before any file is replaced.
- The download uses `ureq`, the zip is read with deflate only, and the Apps entry needs `windows-registry` (version 0.6, the same as the desktop app uses), which is built on Windows only. On other systems the entry step finds nothing to update.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
