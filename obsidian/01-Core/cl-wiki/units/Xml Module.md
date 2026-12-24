---
tags: [core, cl-wiki, module]
---

# Xml Module

> A small reader for the XML of C# project files.

## What it does

C# project files (`.csproj`, `Directory.Packages.props`) are XML, and CodeLore needs only a few facts from them: package references, project references, and a version. This module is a tiny text reader for that, so the crate needs no XML parser. It finds an element's text, lists every element of a given name, and reads one attribute.

## Source

- `crates/cl-wiki/src/units/xml.rs` — module `cl_wiki::units::xml`

## How it works

`xml_element` returns the trimmed text between the first `<tag>` and `</tag>`. `xml_elements` scans for `<tag`, skips names that only start with the tag (`PackageReferenceX`), and returns each element as a pair: its attribute text and its inner text. A self-closing element has an empty inner text. An element with no closing tag is returned with empty text, and the scan goes on. `xml_attribute` looks for `name=` that follows whitespace, then reads the quoted value with either quote style. Callers chain them: find all `PackageReference` elements, then read `Include` from each.

## Items

- `pub(crate) fn xml_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str>` — text of the first `<tag>` element of `xml`, trimmed.
- `pub(crate) fn xml_elements<'a>(xml: &'a str, tag: &str) -> Vec<(&'a str, &'a str)>` — every element named `tag` in `xml` with its attribute text and, for one that is not self-closing, its inner text.
- `pub(crate) fn xml_attribute(attributes: &str, name: &str) -> Option<String>` — the value of attribute `name` in the attribute text of an element.

## Used by

- [[Manifests Module]] — from `central_version`, `package_references`
- [[Csharp Module (testmap)]] — from `command`
- [[Detect Module]] — from `references_a_test_framework`
- [[Discover Module]] — from `add_group`
- [[Deps Module]] — from `csharp_deps`
- [[Machine]] — from `nuget_description`

## Tested by

- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`

```sh
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

A unit test in `crates/cl-wiki/src/units/tests.rs` aims at the three functions. It holds that `xml_elements` finds both self-closing and paired elements and skips a longer name such as `PackageReferenceGroup`, that `xml_attribute` reads either quote style and does not take `IncludeAssets` for `Include`, and that `xml_element` returns trimmed text.

The pipeline tests that the note's `Tested by` names run whole syncs and assert nothing about XML. Other pipeline tests parse C# project fixtures, so a break would show as wrong packages or references in a C# vault.

Not covered: comments, CDATA, namespaces, an element with no closing tag, and spaces around the equals sign of an attribute.

## Gotchas

- This is text matching, not XML parsing. A tag inside an XML comment is still found.
- `xml_element` finds only the exact form `<tag>`, with no attributes.
- An attribute whose name ends with the searched name (`XInclude`) is skipped because it must follow whitespace, but `Include = "a"` with spaces around the equals sign works.

## See also

- [[_index]]
- [[cl-wiki]]
