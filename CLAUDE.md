# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Read `AGENTS.md` first; it holds the project's rules, commands and pointers. How the code works is in the wiki (`obsidian/`, through the CodeLore tools). `ROADMAP.md` records what is built and what is verified.

## Formatting

After editing a `.rs` file, run `cargo fmt --all`: CI fails on `cargo fmt --all -- --check`.

## Wiki sync before a push

A push that changes code carries its `docs(wiki)` commit. `AGENTS.md`, "CI", has the rule and what to do when the sync queues a proposal. Make the last sync with `cargo run --locked -p codelore -- update` at the repository root, not with the MCP tool `sync_wiki`: the tool asks the backend that is already running, which may be an older build than this commit's code. Commit with `git add -u obsidian`.
