---
tags: [moc, core, cl-vault]
---

# Core / cl-vault — Map of Content

> Notes for `cl-vault`: 17 concepts.

## Notes

- [[cl-vault]] — Obsidian vault model for CodeLore: notes, manifest, name registry, linter, lifecycle and proposals.
- [[Explanation Module]] — who writes which part of a note, and how the two parts are put together.
- [[Gone]] — why a note is still in the vault although what it describes is gone from the repository.
- [[Lifecycle Module]] — note lifecycle: what may be done to a note given its state on disk.
- [[Lint Module]] — style linter for vault notes.
- [[Manifest Module]] — machine metadata stored in `obsidian/.codelore/`.
- [[Migrate Module]] — `codelore migrate-vault`: rename a vault's meta folder from the name it had under CodeWiki (`LEGACY_MANIFEST_DIR`) to `MANIFEST_DIR`.
- [[Note Module]] — parsing of a note's structure: frontmatter, title, summary, sections, links.
- [[NoteEntry]] — `NoteEntry` struct defined in `cl_vault::manifest`.
- [[NoteKind]] — what a note documents.
- [[Proposal Module]] — the review queue: proposed changes to human-edited notes.
- [[Registry]] — maps note names (file stem, compared case-insensitively because Windows file names and Obsidian links are) to entries.
- [[Registry Module]] — the note-name registry.
- [[RegistryEntry]] — `RegistryEntry` struct defined in `cl_vault::registry`.
- [[Section]] — `Section` struct defined in `cl_vault::note`.
- [[SourceRef]] — A source file a note describes, with the content hash seen at generation.
- [[VaultMeta]] — everything under `.codelore/`, loaded.

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
