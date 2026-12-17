---
tags: [core, cw-core]
---

# Language

> Source language of a file.

## What it does

Names the source language of an indexed file. It decides which parser runs, how a file is described in notes, and which health checks apply. Rust, Python, TypeScript, JavaScript, Java, C#, Go, Kotlin, C and C++ get symbols and edges. Markdown, TOML, JSON and YAML are recorded as files only. Everything else is `Other`, and some `Other` files still get a language name for display (`file_level_name`).

## Source

- `crates/cw-core/src/model.rs` — definition of `Language`

## How it works

`from_path` looks at the extension, lower-cased: for example `rs`, `py` and `pyi`, `ts` `tsx` `mts` `cts`, `js` `jsx` `mjs` `cjs`, `java`, `cs`, `go`, `kt` and `kts`, `c` and `h`, the C++ extensions (`cc`, `cpp`, `hpp`, `inl` and more), `md`, `toml`, `json`, `yml` and `yaml`. No extension, or an unknown one, gives `Other`. A `.gradle.kts` file is a build script, so it is `Other`, as is a Maven `pom.xml`. A `.h` file is C here; the scan tells C++ headers apart because it knows the other files.

`as_str` and `parse` convert to and from the lowercase text stored in the index, where [[Index]] calls `parse`. `has_symbol_support` is true for the ten code languages; callers use it to decide whether symbol-level work makes sense. `is_c_family` groups C and C++, which share headers and names.

`file_level_name` gives a display name such as Swift, Ruby, SQL or Terraform for a source file with no parser. It returns `None` when `from_path` finds a known language, for data and prose, and for unknown extensions. Such a file is mapped by folder, language and size only. A language that gains a parser leaves this table by getting its own `Language` variant.

## Items

Declared as `pub enum Language`.

Members:

- `pub fn from_path(path: &str) -> Self` — detect the language from a repo-relative path.
- `pub fn as_str(self) -> &'static str` — the lowercase name of the language, as it is stored and serialized. `Language::parse` reads it back.
- `pub fn parse(s: &str) -> Self` — the language of a name written by `Language::as_str`; any other text gives `Other`.
- `pub fn has_symbol_support(self) -> bool` — true when symbols and edges are extracted for this language.
- `pub fn is_c_family(self) -> bool` — C and C++ are one family: they share headers, modules and names, and a `.h` file may be either.
- `pub fn file_level_name(path: &str) -> Option<&'static str>` — display name of the language of a source file that CodeWiki has no parser for, read from the extension alone: `C#` for `Program.cs`. Such a file is mapped at file level: its folder, language and size are known, its symbols are not. `None` for a file of a language with symbol support (a parser maps it), for data and prose (Markdown, JSON, YAML, TOML, text, lock files, images) and for anything else. A language that gets a parser leaves this table by giving its extensions a `Language` variant that has symbol support. C and C++ have parsers and are not in the table; `.m` and `.mm` are Objective-C and stay file-level.

## Used by

- [[cw-parse]] — from `by_bare_name`, `lookup_c`, `lookup_from`, `resolve_calls`
- [[cw-wiki]] — from `describe`, `link_units`, `render_crate`, `render_module`
- [[Health Module]] — from `doc_drift`, `file_health`, `is_c_api`, `shared_method_names`
- [[Explain Module]] — from `facts`, `is_rust`, `items`, `name_in`
- [[Testmap Module]] — from `commands_of`, `covers`, `gather`, `language`
- [[Scan Module]] — from `file`, `parse_other`, `resolve`, `take_symbols`
- [[Doctext Module]] — from `blocks`, `doc_body`, `fence_language`, `item_text`
- [[Discover Module]] — from `Ctx`, `dominant_language`, `lock_of`, `new`

## Tested by

3 tests inline in `crates/cw-core/src/model.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/explained.rs`

```sh
cargo test -p cw-core --lib model::
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

Unit tests inside `crates/cw-core/src/model.rs` hold the detection rules in place. One checks the extension table: it is case-blind, `.h` is C, the C++ extensions give C++, Kotlin scripts are Kotlin, a Gradle script (`.gradle.kts`) is `Other`, the written name reads back through `parse` for the checked languages, and `has_symbol_support` and `is_c_family` answer as described. Another checks `file_level_name`: a table of paths with their display names, and a table of paths that must give nothing (parsed languages, data, prose, images, files with no extension).

End to end tests in `crates/cw-wiki/tests/pipeline.rs` run a repository of Swift and AXAML files, and a mixed repository, through the whole pipeline, so a file with a display name is mapped at file level and a Rust file keeps its notes. The health tests in `crates/cw-wiki/tests/health.rs` index small Rust repositories, so they depend on Rust detection and nothing else. The pipeline file that explains notes only passes a `Language` to a stand-in description helper, which ignores it.

Left unprotected: `parse` of every variant (only a few are round-tripped), Java, Python and JavaScript extension lists beyond a sample, and the rule that an unknown name reads back as `Other`.

## Gotchas

- Detection uses the extension, not the content. A `Makefile` or a shebang script is `Other`. The one file-name rule is `.gradle.kts`, which is `Other` and not Kotlin.
- `parse` maps any unknown text to `Other` instead of failing. A language added to the enum but not to `parse` silently reads back as `Other`.
- Adding a variant means updating `from_path`, `as_str`, `parse` and `has_symbol_support` together.
- Do not list a language in `file_level_name` once it has a variant: the function returns `None` for those anyway, and the table would mislead.
- `.m` and `.mm` are Objective-C and stay file-level.

## See also

- [[_index]]
- [[Model Module]]
