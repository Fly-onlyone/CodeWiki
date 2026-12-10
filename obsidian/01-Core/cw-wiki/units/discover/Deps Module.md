---
tags: [core, cw-wiki, module]
---

# Deps Module

> The last step of discovery: which unit depends on which.

## Source

- `crates/cw-wiki/src/units/discover/deps.rs` — module `cw_wiki::units::discover::deps`

## How it works

1. `Ctx::link_units` in [[cw-wiki]] calls `csharp_deps`. `csharp_deps` calls `parent_dir` in [[Units Module]], then `xml_elements`, then `xml_attribute` (both in [[Xml Module]]), then `resolve_relative` in [[Units Module]].
2. `Ctx::link_units` in [[cw-wiki]] calls `go_deps`. `go_deps` calls `parse_go_mod` in [[Gomod Module]], then `resolve_relative` in [[Units Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `fn csharp_deps(units: &Units) -> Vec<(usize, Vec<String>)>` — A C# project depends on the projects it references. One that names none, or whose file was not read, is read from its imports like the units of other languages.
- `fn go_deps(units: &Units, go_unit_paths: &[(usize, String)]) -> Vec<(usize, Vec<String>)>` — A Go module depends on the modules of the repository its `go.mod` requires, or replaces by a path of this machine.

## Depends on

- [[Units Module]] — uses `parent_dir`, `resolve_relative`
- [[Xml Module]] — uses `xml_attribute`, `xml_elements`
- [[Gomod Module]] — uses `parse_go_mod`
- [[Units]] — uses `Units`

## Used by

- [[cw-wiki]] — from `link_units`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[cw-wiki]]
