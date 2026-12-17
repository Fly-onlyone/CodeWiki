---
tags: [moc, home]
---

# CodeWiki — Knowledge Vault

A graph-linked tour of the codebase. **Start with the architecture flows**, then drill into packages, modules and patterns.

> **CodeWiki** is a Rust and Python codebase of 17 crates, 1 Python package and 583 source files. 29 source files in PowerShell and Batch are mapped at file level: CodeWiki has no parser for them yet. This vault maps its architecture, modules and conventions.

## 🧭 Start here — Architecture flows

- [[Crate Dependency Flow]] — how the 18 packages of the repository depend on each other, from entry points down to shared foundations.
- [[codewiki Startup Flow]] — call sequence from the `main` entry point of `codewiki` across 10 parts of the codebase.
- [[codewiki-app Startup Flow]] — call sequence from the `main` entry point of `codewiki-app` across 13 parts of the codebase.
- [[codewiki-mcp Startup Flow]] — call sequence from the `main` entry point of `codewiki-mcp` across 5 parts of the codebase.

→ [[00-Architecture/_index|All architecture concepts]]

## 📦 Core

- [[01-Core/codewiki-app/_index|codewiki-app/]] — CodeWiki desktop app for Windows.
- [[01-Core/codewiki-mcp/_index|codewiki-mcp/]] — MCP stdio bridge between coding agents and the CodeWiki backend.
- [[01-Core/codewiki/_index|codewiki/]] — CodeWiki command line and backend server.
- [[01-Core/cw-client/_index|cw-client/]] — client for the CodeWiki backend: discovery, autostart and HTTP calls.
- [[01-Core/cw-core/_index|cw-core/]] — shared identifiers, hashing, configuration and error types for CodeWiki.
- [[01-Core/cw-embed/_index|cw-embed/]] — text embeddings for CodeWiki's semantic search: a word-form hashing embedder and HTTP providers.
- [[01-Core/cw-graph/_index|cw-graph/]] — graph construction, metrics, community detection and layout for CodeWiki.
- [[01-Core/cw-illustrate/_index|cw-illustrate/]] — the pictures of a CodeWiki note: their components, their limits and the file that keeps them.
- [[01-Core/cw-index/_index|cw-index/]] — SQLite index: files, symbols, edges, metrics and full-text search for CodeWiki.
- [[01-Core/cw-mermaid/_index|cw-mermaid/]] — Mermaid diagram rendering for CodeWiki.
- [[01-Core/cw-parse/_index|cw-parse/]] — source parsing and symbol extraction for CodeWiki.
- [[01-Core/cw-server/_index|cw-server/]] — HTTP API of the CodeWiki backend.
- [[01-Core/cw-telemetry/_index|cw-telemetry/]] — error reports of CodeWiki's programs to Sentry: opt-in, scrubbed of paths and request data.
- [[01-Core/cw-update/_index|cw-update/]] — Self-update of an installed CodeWiki: release check, download, verification and file swap.
- [[01-Core/cw-vault/_index|cw-vault/]] — Obsidian vault model for CodeWiki: notes, manifest, name registry, linter, lifecycle and proposals.
- [[01-Core/cw-wiki/_index|cw-wiki/]] — concept selection and wiki generation pipeline for CodeWiki.
- [[01-Core/openui-lang/_index|openui-lang/]] — parser and static evaluator for OpenUI Lang.
- [[01-Core/codewiki-python/_index|CodeWiki/]] — weekly check: is a newer release out of what this repository follows?
- [[01-Core/codewiki-files/_index|CodeWiki/]] — PowerShell and Batch source of the repository with 29 source files, mapped at file level.

## 🔌 External Integrations

→ [[03-Integrations/_index|All integrations]] — axum, gpui_kit, gpui_mui, rmcp, rusqlite, semver, sentry, serde, serde_json, sha2.

## 🧩 Patterns

→ [[04-Patterns/_index|All patterns]] — Implementing Embedder Pattern, Implementing PackageInfo Pattern, Implementing TestLanguage Pattern.

## 🛠️ Operations

→ [[05-Operations/_index|All operations]] — Build and Test, CI Workflow (action-test.yml), CI Workflow (ci.yml), CI Workflow (docker.yml), CI Workflow (release.yml), CI Workflow (security.yml), CI Workflow (upstream.yml), From Push to Release, Testing.

## 🎯 Reading paths

**New contributor:** [[Crate Dependency Flow]] → [[cw-core]] → [[Error]] → [[Build and Test]]
