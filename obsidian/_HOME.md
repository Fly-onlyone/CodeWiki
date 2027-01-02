---
tags: [moc, home]
---

# CodeWiki Wiki

Notes about the code, each linked to those it has to do with. **Start with how it fits together**, then read about the packages you need.

> **CodeWiki** is a Rust and Python codebase of 18 crates, 1 Python package and 415 source files. 40 source files in PowerShell and Batch are mapped at file level: CodeLore has no parser for them yet. The notes say what each part is for and how the parts fit together.

## 🧭 Start here — Architecture flows

- [[codelore-app Startup Flow]] — what happens when `codelore-app` starts, step by step, through 12 parts of the code.
- [[Crate Dependency Flow]] — how the 19 packages of the repository depend on each other, from entry points down to shared foundations.
- [[codelore Startup Flow]] — what happens when `codelore` starts, step by step, through 11 parts of the code.
- [[codelore-mcp Startup Flow]] — what happens when `codelore-mcp` starts, step by step, through 9 parts of the code.

→ [[00-Architecture/_index|All architecture concepts]]

## 📦 Core

- [[01-Core/cl-client/_index|cl-client/]] — client for the CodeLore backend: discovery, autostart and HTTP calls.
- [[01-Core/cl-core/_index|cl-core/]] — shared identifiers, hashing, configuration and error types for CodeLore.
- [[01-Core/cl-embed/_index|cl-embed/]] — text embeddings for CodeLore's semantic search: a word-form hashing embedder and HTTP providers.
- [[01-Core/cl-graph/_index|cl-graph/]] — graph construction, metrics, community detection and layout for CodeLore.
- [[01-Core/cl-illustrate/_index|cl-illustrate/]] — the pictures of a CodeLore note: their components, their limits and the file that keeps them.
- [[01-Core/cl-index/_index|cl-index/]] — SQLite index: files, symbols, edges, metrics and full-text search for CodeLore.
- [[01-Core/cl-mermaid/_index|cl-mermaid/]] — Mermaid diagram rendering for CodeLore.
- [[01-Core/cl-parse/_index|cl-parse/]] — source parsing and symbol extraction for CodeLore.
- [[01-Core/cl-server/_index|cl-server/]] — HTTP API of the CodeLore backend.
- [[01-Core/cl-telemetry/_index|cl-telemetry/]] — error reports of CodeLore's programs to Sentry: opt-in, scrubbed of paths and request data.
- [[01-Core/cl-update/_index|cl-update/]] — Self-update of an installed CodeLore: release check, download, verification and file swap.
- [[01-Core/cl-vault/_index|cl-vault/]] — Obsidian vault model for CodeLore: notes, manifest, name registry, linter, lifecycle and proposals.
- [[01-Core/cl-wiki/_index|cl-wiki/]] — concept selection and wiki generation pipeline for CodeLore.
- [[01-Core/codelore-app/_index|codelore-app/]] — CodeLore desktop app for Windows.
- [[01-Core/codelore-mcp/_index|codelore-mcp/]] — MCP stdio bridge between coding agents and the CodeLore backend.
- [[01-Core/codelore/_index|codelore/]] — CodeLore command line and backend server.
- [[01-Core/legacy-names/_index|legacy-names/]] — programs under CodeLore's old CodeWiki names, which start the CodeLore program of the same role.
- [[01-Core/openui-lang/_index|openui-lang/]] — parser and static evaluator for OpenUI Lang.

→ [[01-Core/_index|All of the code]], with the tests and the tools

## 🔌 External Integrations

→ [[03-Integrations/_index|All integrations]] — axum, gpui_kit, gpui_mui, rmcp, rusqlite, semver, sentry, serde, serde_json, sha2.

## 🧩 Patterns

→ [[04-Patterns/_index|All patterns]] — Implementing Embedder Pattern, Implementing PackageInfo Pattern, Implementing TestLanguage Pattern.

## 🛠️ Operations

→ [[05-Operations/_index|All operations]] — Build and Test, CI Workflow (action-test.yml), CI Workflow (ci.yml), CI Workflow (docker.yml), CI Workflow (release.yml), CI Workflow (security.yml), CI Workflow (upstream.yml), From Push to Release, Testing.

## 🎯 Reading paths

**New contributor:** [[codelore-app Startup Flow]] → [[cl-core]] → [[Error]] → [[Build and Test]]
