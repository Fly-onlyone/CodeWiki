---
tags: [moc, core, cl-index]
---

# Core / cl-index — Map of Content

> Notes for `cl-index`: 8 concepts.

## Notes

- [[cl-index]] — SQLite index: files, symbols, edges, metrics and full-text search for CodeLore.
- [[Document]] — one searchable unit.
- [[Hit]] — `Hit` struct defined in `cl_index::search`.
- [[Index]] — the index: a SQLite database of the structural facts of a repository.
- [[Schema Module]] — database schema.
- [[Search Module]] — Full-text search over notes, symbols and files (SQLite FTS5, BM25).
- [[Store Module]] — reads and writes of structural facts.
- [[Vectors Module]] — embedding vectors for semantic search.

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
