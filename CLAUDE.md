# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Read `AGENTS.md` first; it holds the project rules, commands, architecture and how to check the app. `ROADMAP.md` records what is built and what is verified.

## IDE

The project is opened in RustRover. Its MCP server is `mcp__rustrover__execute_tool`. Tool names differ from the IntelliJ ones: use `search_file`, `search_text`, `search_regex`, `search_symbol`, `get_file_problems`, `reformat_file`, `rename_refactoring`.

## Formatting

`reformat_file` formats Rust with RustRover's built-in formatter, not rustfmt, and `cargo fmt --all -- --check` then fails in CI. After editing a `.rs` file, run `get_file_problems`, then `cargo fmt --all`. `reformat_file` is fine for other files.

## Wiki sync before a push

A push that changes code carries its `docs(wiki)` commit (`AGENTS.md`, "CI"). Make the last sync with `cargo run --locked -p codewiki -- update` at the repository root: the MCP tool `sync_wiki` asks the backend that is already running, which may be an older build than this commit's code. If the sync prints `proposal queued for …`, CI's `wiki-check` will fail on it. Read the proposal's `.patch` in `obsidian/.codewiki/proposals/`; when it only refreshes generated facts (kind `sync`), apply it with `cargo run --locked -p codewiki -- approve <id>`, sync again until nothing is queued, and commit the tracked files of `obsidian/` (`git add -u obsidian`). Any other proposal is the owner's to decide.
