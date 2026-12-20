---
tags: [core, codelore, module]
---

# Vault Module

> `codelore migrate-vault`.

## What it does

This module is the handler of `codelore migrate-vault`. A vault made by CodeWiki keeps its metadata in `obsidian/.codewiki`; CodeLore reads `obsidian/.codelore`. The command renames the old folder so the repository can be used after the rename, and tells the user what it did.

## Source

- `crates/codelore/src/commands/vault.rs` — module `codelore::commands::vault`

## How it works

`migrate_vault` resolves the repository path to its real location with `canonicalize` (a failure becomes an I/O error naming the path), then asks `migrate` in [[Migrate Module]] to act on the vault's meta folder. It prints one of three answers:

- moved: the old and new paths, then a reminder to commit the rename together with the notes;
- already new: the vault already keeps its metadata in the new folder;
- no vault: the folder holds no CodeLore or CodeWiki vault, so nothing is renamed.

It returns success in all three cases. The refusal when both folders exist comes from `migrate`, as an error.

## Items

- `pub(super) fn migrate_vault(repo: &Path) -> Result<()>` — rename the meta folder of the vault of the repository at `repo` from `.codewiki` to `.codelore`, and say what was done.

## Depends on

- [[cw-core]] — uses `VAULT_DIR`
- [[Error Module]] — uses `Result`
- [[Paths Module]] — uses `strip_verbatim`
- [[Migrate Module]] — uses `migrate`
- [[Error]] — uses `io`

## Used by

- [[Commands Module (codelore)]] — from `run`

## Tested by

No test reaches this code.

## Gotchas

- The rename changes tracked files in the repository, so the user must commit it; the command says so but does not commit.
- "No vault" is not an error and exits with success.
- The path is taken from `--repo` after `canonicalize`, so a repository path that does not exist is an error before any rename is tried.

## See also

- [[_index]]
- [[codelore]]
