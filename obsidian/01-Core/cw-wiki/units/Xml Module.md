---
tags: [core, cw-wiki, module]
---

# Xml Module

> A small reader for the XML of C# project files.

## Source

- `crates/cw-wiki/src/units/xml.rs` — module `cw_wiki::units::xml`

## How it works

1. `central_version` and `package_references` in [[Manifests Module]], and 3 more, call `xml_elements`.
2. `central_version` and `package_references` in [[Manifests Module]], and 3 more, call `xml_attribute`.
3. `package_references` in [[Manifests Module]] and `Ctx::add_group` in [[Discover Module]], and 1 more, call `xml_element`.

## Items

- `pub(crate) fn xml_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str>` — text of the first `<tag>` element of `xml`, trimmed.
- `pub(crate) fn xml_elements<'a>(xml: &'a str, tag: &str) -> Vec<(&'a str, &'a str)>` — every element named `tag` in `xml` with its attribute text and, for one that is not self-closing, its inner text.
- `pub(crate) fn xml_attribute(attributes: &str, name: &str) -> Option<String>` — the value of attribute `name` in the attribute text of an element.

## Used by

- [[Manifests Module]] — from `central_version`, `package_references`
- [[Csharp Module (testmap)]] — from `command`
- [[Units Module]] — from `reads_the_xml_of_project_files`
- [[Detect Module]] — from `references_a_test_framework`
- [[Discover Module]] — from `add_group`
- [[Deps Module]] — from `csharp_deps`
- [[Machine]] — from `nuget_description`

## Tested by

- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`

```sh
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[cw-wiki]]
