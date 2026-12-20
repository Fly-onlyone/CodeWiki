---
tags: [core, legacy-names]
---

# legacy-names

> Programs under CodeLore's old CodeWiki names, which start the CodeLore program of the same role.

## What it does

CodeLore was called CodeWiki. Installed CodeWiki 0.10 copies update themselves with an updater that knows only the old names, and plugins installed before the rename start `codewiki` and `codewiki-mcp` from `PATH`. This crate builds three small programs with those old names. Each starts the CodeLore program of the same role, which sits beside it, so old installs and plugins keep working after the rename.

The updater requires `codewiki.exe`, `codewiki-mcp.exe` and `codewiki-app.exe` in a package, runs `codewiki.exe --version`, and after the swap starts `codewiki-app.exe`.

## Source

- `crates/legacy-names/Cargo.toml` — package manifest
- `crates/legacy-names/src/lib.rs` — crate root

## How it works

The shims forward in two ways. `codewiki` and `codewiki-mcp` call `forward`: it finds the target beside the running executable (`find`, then `beside`), runs it on the same stdin, stdout and stderr, waits, and returns its exit status. The child gets the same arguments, working folder and environment, plus `CODELORE_LEGACY=1`, which tells CodeLore that an old name asked (the hooks then name the old plugin's tools).

`codewiki-app` calls `start`. It launches the app detached, with null stdio, at normal priority, and returns 0 once it started. It removes the mark with `app_command`, because the app runs for weeks and starts the backend and other programs for which no old plugin asked.

Only `codewiki --version` is answered without starting anything: `version_line` gives `codewiki` and the workspace version, since the update checks it before CodeLore's programs exist.

A missing target or a failed start prints one line on stderr and gives status 1. Nothing else is written, because an MCP server's stdout carries its protocol.

## Items

Modules:

- [[Build Module (legacy-names)]] — embeds CodeLore's icon and version information in each old-name program, so that a taskbar pin or a shortcut that CodeWiki 0.10 left, which starts one of them, shows CodeLore's icon.

Defined at the crate root:

- `pub const LEGACY_ENV: &str` — set to `1` for every program started under an old name.
- `pub fn version_line() -> String` — what `codewiki --version` prints: the program's name and the workspace's version, as clap prints it. CodeWiki 0.10's updater takes the second word of this line as the version and requires it to equal the release's tag.
- `pub fn asks_version(args: &[OsString]) -> bool` — whether `args` (without the program's own name) ask for the version alone.
- `pub fn beside(exe: &Path, target: &str) -> Option<PathBuf>` — the program `target` (a name without `.exe`) in the folder of `exe`, if it is there.
- `pub fn command(target: &Path, args: &[OsString]) -> Command` — the command that starts `target` with `args`, in this process's working folder and environment, plus `LEGACY_ENV`.
- `fn find(target: &str) -> Result<PathBuf, i32>` — the program `target` beside this one. When it is missing, says so in one line on stderr and gives the exit status 1.
- `pub fn run(target: &Path, args: &[OsString]) -> i32` — run `target` with `args` on this program's stdin, stdout and stderr, wait for it, and give its exit status. Nothing is written of this program's own but the one line of a failure, on stderr: an MCP server's stdout carries its protocol.
- `pub fn forward(target: &str, args: &[OsString]) -> i32` — `run` the program `target` that sits beside this one.
- `pub fn app_command(target: &Path, args: &[OsString]) -> Command` — the command that starts the desktop app `target` with `args`, in this process's working folder and environment, without `LEGACY_ENV`: CodeWiki 0.10's updater starts the app, and nothing of the old plugin is behind it. The mark is removed, should this process have it.
- `pub fn start(target: &str, args: &[OsString]) -> i32` — start the desktop app `target` beside this one with `args` and leave it running (`app_command`): status 0 once it started. It runs at normal priority, named, whatever this program's priority.
- `pub fn args() -> Vec<OsString>` — the arguments this program was given, without its own name.

## Depends on

- [[Stage Module]] — uses `program_version`

## Used by

- [[Codewiki Module]] — from `main`
- [[Codewiki App Module]] — from `main`
- [[Codewiki Mcp Module]] — from `main`

## Tested by

6 tests inline in the crate's source files.

- [[Tests of legacy-names]]

```sh
cargo test -p legacy-names
```

## What the tests protect

The tests in `crates/legacy-names/src/lib.rs` hold the small decisions the updater and the plugins depend on: only a lone `--version` or `-V` counts as a version request; the version line is the old name plus the workspace version; a target is found only as a file beside the shim, not as a folder; the forwarded command keeps the arguments untouched and adds only the `CODELORE_LEGACY` mark; and the app command carries no mark. On Windows, a test also checks that `run` returns the child's exit status, that the mark reaches the child, and that a missing program gives 1.

Not protected: `find`, `forward` and `start` end to end, the detached start of the app (null stdio, priority flag), the three `main` functions, and the presence of the target programs in a real package.

## Gotchas

- The updater of CodeWiki 0.10 parses the second word of the version line. Changing its shape or the program name in it breaks updates of old installs.
- Every shim needs its CodeLore target in the same folder. A package without it fails with status 1, not with a crash.
- `CODELORE_LEGACY` is set for the command line and the MCP bridge but never for the app; do not add it there.
- A killed `codewiki-mcp` shim does not stop `codelore-mcp`: it ends when the host's stdin pipe ends.
- The crate is not published (`publish = false`), and its three programs are declared by hand in `Cargo.toml`. A new old name needs an entry there and a call in the build script.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
