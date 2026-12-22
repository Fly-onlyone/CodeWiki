---
tags: [core, cl-update, module]
---

# Stage Module

> Unpacking a verified package and checking that its programs start.

## What it does

Takes the verified zip from [[Download Module]], unpacks it into a staging folder, and proves the result is usable before anything is swapped in. It checks that every program is present and that the new `codelore.exe` starts and reports the expected version.

## Source

- `crates/cl-update/src/stage.rs` — module `cl_update::stage`

## How it works

`stage` empties the target folder if it exists, creates it, and extracts the zip. It then checks that each name in `PROGRAMS` is a file there. Next it calls `program_version` on the new `codelore.exe` and compares the result to the version of the release. Any mismatch is an error.

`program_version` runs `<exe> --version` with no input, captures standard output, and polls `try_wait` every 50 ms. If the program is still running after `VERSION_TIMEOUT` (20 seconds), it is killed and an error returns. A non-zero exit is an error. `parse_version_line` takes the second word of the line, as in `codelore 0.2.0`, and parses it as a version.

`install` in [[cl-update]] also calls `program_version` directly.

## Items

- `const VERSION_TIMEOUT: Duration` — how long `codelore --version` may take. It prints at once; a virus scan of a program never run before can hold it for a few seconds.
- `pub fn stage(zip: &Path, to: &Path, version: &Version) -> Result<(), String>` — unpack `zip` into an empty `to` and check that it is a CodeLore package of `version` whose `codelore.exe` starts on this machine.
- `pub fn program_version(exe: &Path) -> Result<Version, String>` — the version `<exe> --version` prints. The program is started without a console window and stopped if it does not answer in time.
- `fn parse_version_line(text: &str) -> Option<Version>` — the version in clap's `--version` line, `codelore 0.2.0`.

## Depends on

- [[cl-update]] — uses `PROGRAMS`

## Used by

- [[cl-update]] — from `install`
- [[legacy-names]] — from `the_version_is_the_line_the_old_updater_reads_and_nothing_runs`

## Tested by

3 tests inline in `crates/cl-update/src/stage.rs`.

- [[Tests of legacy-names]] — `crates/legacy-names/tests/shims.rs`

```sh
cargo test -p cl-update --lib stage::
cargo test -p legacy-names --test shims
```

## What the tests protect

The inline tests are small and cover the edges of staging, not a full successful install.

- The version line of `--version` is read as clap prints it. A line with no version, or empty text, gives nothing.
- A zip without the programs is not a package: `stage` fails with a message that names `codelore.exe`, and the unpacked files stay in the folder.
- A program that does not exist has no version.

The legacy-names shim tests use `program_version` on a copy of the old `codewiki.exe` shim. They check that the line it prints (`codewiki <version>`) is read as the workspace's version, which is what an old updater expects. That is the one test that runs `program_version` on a real program, and it covers only the success case.

Unprotected: a real package whose `codelore.exe` starts and prints the expected version through `stage`; a program that prints a different version than the release; a non-zero exit; the 20 second time limit with the kill; the no-window flag; and emptying a folder that already exists.

## Gotchas

- On Windows the child starts with the no-window flag. Without it the desktop app would flash a terminal window.
- The 20-second limit is deliberate: a virus scan of a program never run before can delay the first start by seconds.
- A failed stage leaves the unpacked files in place. The test shows a zip without programs still leaves its `LICENSE` in the folder. The next `stage` call empties the folder first.
- `parse_version_line` takes the second word and ignores the first, so any program name works. The old `codewiki` shim prints `codewiki <version>` and passes.
- Running the new program is a real check on the machine, but it executes downloaded code. That is why [[Release Module]] checks where the package comes from and [[Download Module]] checks its hash first.

## See also

- [[_index]]
- [[cl-update]]
