---
tags: [moc, home]
---

# CodeWiki — Knowledge Vault

A graph-linked tour of the codebase. **Start with the architecture flows**, then drill into packages, modules and patterns.

> **CodeWiki** is a Rust and Python codebase of 18 crates, 1 Python package and 622 source files. 38 source files in PowerShell and Batch are mapped at file level: CodeLore has no parser for them yet. This vault maps its architecture, modules and conventions.

## 🧭 Start here — Architecture flows

- [[Crate Dependency Flow]] — how the 19 packages of the repository depend on each other, from entry points down to shared foundations.
- [[codelore Startup Flow]] — call sequence from the `main` entry point of `codelore` across 11 parts of the codebase.
- [[codelore-app Startup Flow]] — call sequence from the `main` entry point of `codelore-app` across 13 parts of the codebase.
- [[codelore-mcp Startup Flow]] — call sequence from the `main` entry point of `codelore-mcp` across 9 parts of the codebase.

→ [[00-Architecture/_index|All architecture concepts]]

## 📦 Core

- [[01-Core/codelore-app/_index|codelore-app/]] — CodeLore desktop app for Windows.
- [[01-Core/codelore-mcp/_index|codelore-mcp/]] — MCP stdio bridge between coding agents and the CodeLore backend.
- [[01-Core/codelore/_index|codelore/]] — CodeLore command line and backend server.
- [[01-Core/cw-client/_index|cw-client/]] — client for the CodeLore backend: discovery, autostart and HTTP calls.
- [[01-Core/cw-core/_index|cw-core/]] — shared identifiers, hashing, configuration and error types for CodeLore.
- [[01-Core/cw-embed/_index|cw-embed/]] — text embeddings for CodeLore's semantic search: a word-form hashing embedder and HTTP providers.
- [[01-Core/cw-graph/_index|cw-graph/]] — graph construction, metrics, community detection and layout for CodeLore.
- [[01-Core/cw-illustrate/_index|cw-illustrate/]] — the pictures of a CodeLore note: their components, their limits and the file that keeps them.
- [[01-Core/cw-index/_index|cw-index/]] — SQLite index: files, symbols, edges, metrics and full-text search for CodeLore.
- [[01-Core/cw-mermaid/_index|cw-mermaid/]] — Mermaid diagram rendering for CodeLore.
- [[01-Core/cw-parse/_index|cw-parse/]] — source parsing and symbol extraction for CodeLore.
- [[01-Core/cw-server/_index|cw-server/]] — HTTP API of the CodeLore backend.
- [[01-Core/cw-telemetry/_index|cw-telemetry/]] — error reports of CodeLore's programs to Sentry: opt-in, scrubbed of paths and request data.
- [[01-Core/cw-update/_index|cw-update/]] — Self-update of an installed CodeLore: release check, download, verification and file swap.
- [[01-Core/cw-vault/_index|cw-vault/]] — Obsidian vault model for CodeLore: notes, manifest, name registry, linter, lifecycle and proposals.
- [[01-Core/cw-wiki/_index|cw-wiki/]] — concept selection and wiki generation pipeline for CodeLore.
- [[01-Core/legacy-names/_index|legacy-names/]] — programs under CodeLore's old CodeWiki names, which start the CodeLore program of the same role.
- [[01-Core/openui-lang/_index|openui-lang/]] — parser and static evaluator for OpenUI Lang.
- [[01-Core/codewiki/_index|CodeWiki/]] — Python package `CodeWiki (codewiki-python)` with 2 modules.
- [[01-Core/codewiki-files/_index|CodeWiki/]] — PowerShell and Batch source of the repository with 38 source files, mapped at file level.

## 🔌 External Integrations

→ [[03-Integrations/_index|All integrations]] — axum, gpui_kit, gpui_mui, rmcp, rusqlite, semver, sentry, serde, serde_json, sha2.

## 🧩 Patterns

→ [[04-Patterns/_index|All patterns]] — Implementing Embedder Pattern, Implementing PackageInfo Pattern, Implementing TestLanguage Pattern.

## 🛠️ Operations

→ [[05-Operations/_index|All operations]] — Build and Test, CI Workflow (action-test.yml), CI Workflow (ci.yml), CI Workflow (docker.yml), CI Workflow (release.yml), CI Workflow (security.yml), CI Workflow (upstream.yml), From Push to Release, Testing.

## 🎯 Reading paths

**New contributor:** [[Crate Dependency Flow]] → [[cw-core]] → [[Error]] → [[Build and Test]]
