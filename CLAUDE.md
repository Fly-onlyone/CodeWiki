# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Read `AGENTS.md` first; it holds the project's rules, commands and pointers. How the code works is in the wiki (`obsidian/`, through the CodeLore tools). `ROADMAP.md` records what is built and what is verified.

## IDE

The project is opened in RustRover. Its MCP server is `mcp__rustrover__execute_tool`. Tool names differ from the IntelliJ ones: use `search_file`, `search_text`, `search_regex`, `search_symbol`, `get_file_problems`, `reformat_file`, `rename_refactoring`.

## Formatting

`reformat_file` formats Rust with RustRover's built-in formatter, not rustfmt, and `cargo fmt --all -- --check` then fails in CI. After editing a `.rs` file, run `get_file_problems`, then `cargo fmt --all`. `reformat_file` is fine for other files.

## Wiki sync before a push

A push that changes code carries its `docs(wiki)` commit. `AGENTS.md`, "CI", has the rule and what to do when the sync queues a proposal. Make the last sync with `cargo run --locked -p codelore -- update` at the repository root, not with the MCP tool `sync_wiki`: the tool asks the backend that is already running, which may be an older build than this commit's code. Commit with `git add -u obsidian`.

Until the owner's installed app is 0.11.0, the session's CodeLore/CodeWiki MCP tools (`mcp__plugin_codewiki_codewiki__*`) are the installed old release.
