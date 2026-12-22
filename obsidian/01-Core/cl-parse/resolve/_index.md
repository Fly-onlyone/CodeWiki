---
tags: [moc, core, resolve]
---

# Core / cl-parse / resolve — Map of Content

> Notes for `resolve`: 5 concepts.

## Notes

- [[C Module (resolve)]] — how C and C++ code is resolved: modules, includes and the names a file sees.
- [[Comp]] — A strongly connected component of the graph of glob targets (a target leads to the targets its module globs).
- [[Comp Module]] — the components of the graph of glob targets, and the index of a barrel.
- [[Edges Module]] — every edge of the repository: what each fact of a file points at.
- [[Lookup Module]] — resolving a path written at a use site, and a name that has no path.

## See also

- [[_HOME]]
- [[01-Core/cl-parse/_index|cl-parse]]
