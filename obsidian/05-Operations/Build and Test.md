---
tags: [operations]
---

# Build and Test

> Commands and automation that build, check and test the repository.

## Source

- `.github/workflows/action-test.yml` — CI workflow
- `.github/workflows/ci.yml` — CI workflow
- `.github/workflows/docker.yml` — CI workflow
- `.github/workflows/release.yml` — CI workflow
- `.github/workflows/security.yml` — CI workflow
- `.github/workflows/upstream.yml` — CI workflow
- `Cargo.toml` — workspace manifest
- `Dockerfile` — container image
- `deny.toml` — license and advisory policy
- `rust-toolchain.toml` — pinned toolchain

## How it works

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
python .github/scripts/upstream_check.py
```

Six GitHub workflows run the checks.

- CI runs on pushes to main and on pull requests. The `check` job runs on Windows: `cargo fmt --all -- --check`, then clippy with warnings as errors, then the tests, the last two with `--locked`. The `deny` job runs on Linux in two parts, `advisories` and `bans sources`, and neither cancels the other. The `wiki-check` job runs on Linux with the full git history. It runs CodeLore's own `check` and uploads the SARIF result to code scanning, which never fails the build. Then it runs `update` and fails when the committed `obsidian/` folder differs from what the code generates. Dependabot pull requests skip that step.
- Action tests `action.yml` as another repository would use it, on Ubuntu and Windows, with the newest release and with 0.10.0 (CodeWiki). It runs only when the action or its workflow changes.
- Security runs gitleaks on pushes and pull requests, and weekly with the RustSec advisory check.
- Docker builds the backend image. A version tag pushes it as `codelore` and as `codewiki`. A pull request that touches the image inputs builds it without pushing.
- Release runs on a version tag. It builds the Windows package and publishes six files: the zip and setup program, and a copy of the zip under the old CodeWiki name. A pull request that changes packaging runs it as a dry run.
- Upstream runs every Monday. `upstream_check.py` compares `gpui-kit`, `gpui-mui` and `gpui-kinetic` in `Cargo.lock` with crates.io, and keeps one issue labelled `upstream` open while any is newer. With `DRY_RUN=1` it calls no `gh`.

The toolchain is `stable`. The workspace needs Rust 1.100, because GPUI 0.3.0 calls an API that release made stable, and edition 2024. A release build uses thin LTO and one codegen unit. The `spikes` and `vendor` folders are outside the workspace.

## Depends on

- [[codelore-app]] — builds a binary
- [[codelore-mcp]] — builds a binary
- [[codelore]] — builds a binary
- [[legacy-names]] — builds a binary
- [[CodeWiki (codewiki-python)]] — runs from `upstream_check.py`

## Gotchas

- A bare `cargo deny check` also runs the license check. `deny.toml` lists no allowed licenses (by the owner's decision), so it refuses every crate. Run `cargo deny check advisories bans sources`.
- A new RustSec advisory can fail CI with no change in the repository. Fix the dependency, or add the ID to `ignore` in `deny.toml` with a reason. The current ignores are unmaintained notices for crates that `gpui-kit` pulls in, and one for `chrono`. Remove an entry when its crate leaves the tree.
- Code changed without its wiki fails CI. Run `cargo run -p codelore -- update` in a tree with no stray files and commit `obsidian/` as a `docs(wiki)` commit.
- Source files are hashed with CRLF read as LF, so a Windows checkout does not mark notes behind.
- A release tag must match the workspace version in `Cargo.toml` (now 0.11.0), or the Release job stops. A tag with a pre-release part, such as `-rc.1`, is published as a pre-release.
- The Release job fails if the setup program was not built. It needs the Inno Setup compiler.
- Dev builds keep only line tables for our crates, no debug information for dependencies, and no incremental cache. Debug builds once grew past 40 GB.
- `vendor/gpui-base` is `gpui-base` 1.0.0 plus a patch (`[patch.crates-io]` in the root manifest). When `gpui-kit` is bumped, drop the patch or port it again.
- The Dockerfile copies `vendor`, because Cargo reads every `[patch]` of the workspace. The image's program is `codelore`, with `codewiki` as a symlink, and it still sets `CODEWIKI_DATA_DIR`. The server refuses to start on a public address without `CODELORE_TOKEN`.
- Runs on a pull request cancel older runs of the same branch. Runs on main are never cancelled.
- Dependabot leaves `gpui-kit` alone, since it is pinned exactly.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
