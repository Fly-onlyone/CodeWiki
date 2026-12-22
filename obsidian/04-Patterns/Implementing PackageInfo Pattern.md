---
tags: [pattern]
---

# Implementing PackageInfo Pattern

> Add a new `PackageInfo` by implementing the trait; 4 types already follow this shape.

## When to apply

When adding a type that must act as a `PackageInfo`. Existing implementations: [[Machine]], `NoPackageInfo`, `OnlyAxum`, and `KnowsSerde`.

## The pattern

```rust
impl PackageInfo for NewType {
    fn describe(&self, language: Language, package: &str, version: Option<&str>) -> Option<String> {
        todo!()
    }
    fn describe_in( &self, language: Language, package: &str, version: Option<&str>, _dirs: &[&str], ) -> Option<String> {
        todo!()
    }
}
```

## Why

The repository's build files say which package version is asked for and locked. They do not say what the package is. That answer lives in files a machine may or may not have: cargo's registry cache, `node_modules`, the NuGet package folder. The `PackageInfo` trait puts that lookup behind one method, `describe`, so the wiki code does not care where the text comes from.

`describe_in` is the same question for a JavaScript package that a workspace installed under its own `node_modules`. It gets the folders to look in, and by default it calls `describe`. An implementation overrides it only when folders matter.

`Machine` reads the local files and never uses the network. It answers for Rust, JavaScript and TypeScript, and C# packages, and returns `None` for other languages. `NoPackageInfo` knows nothing, so tests and runs on a clean machine still work. A test type such as `OnlyAxum` can answer for one package.

The free function `describe` takes the repository's units, its lock data and its imports, with no `Repo`. It calls the trait with the published name, the locked version and the folders of the JavaScript units, and keeps the answers in `packages.json` in the vault's metadata folder (found through `cl_core::vault_meta::dir`, which also knows the older folder name). What the machine finds wins. What it does not find comes from the saved file. This way a machine without the cache writes the same notes as one with it. The file holds exactly the packages named in the call that have a description, and it is written only when that differs from what it held. When no package has one, the file is removed.

## Don't

- Do not read the network from `describe`. The answer must not depend on being online.
- Do not return an empty string for an unknown package. Return `None`, so the saved description is kept.
- Do not return more than one line. The text goes into a note as a short summary.
- Do not write to the vault from the implementation. Only the free `describe` function saves `packages.json`.
- Do not assume a version is present. `version` is `None` when there is no lock file.
- Do not rely on `describe_in` being called alone. A caller may use `describe` only, so the two must give the same answer when `dirs` is empty.

## See also

- [[_index]]
- [[Manifests Module]]
