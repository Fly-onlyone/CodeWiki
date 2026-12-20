---
description: What changes for you now that CodeWiki is CodeLore, and what keeps its old name.
icon: arrow-right-arrow-left
---

# Coming from CodeWiki

CodeWiki is now CodeLore, with a new icon. An update from 0.10.x keeps your settings, repositories and indexes, and moves the Start Menu entry and the autostart entry. An upgraded installation keeps its folder `%LOCALAPPDATA%\Programs\CodeWiki`; a new one goes to `Programs\CodeLore`.

## What to do

* **Claude Code plugin.** It renames itself to `codelore@codewiki` after `claude plugin marketplace update codewiki`. The marketplace keeps its name, `codewiki`. A permission allow-list that names `mcp__plugin_codewiki_codewiki__*` needs the prefix `mcp__plugin_codelore_codelore__*`. The command is now `/codelore:write-notes`.
* **Codex plugin.** Reinstall it as `codelore@codewiki`. See [Codex](../agents/codex.md).
* **A new install of the plugin.** `claude plugin marketplace add Fly-onlyone/CodeWiki`, then `claude plugin install codelore@codewiki`. See [Claude Code plugin](../agents/claude-code-plugin.md).

## What still works

* **Variables.** `CODEWIKI_*` variables still work; `CODELORE_*` wins when both are set.
* **Old program names.** `codewiki`, `codewiki-mcp` and `codewiki-app` start the CodeLore programs for now.
* **Wikis.** An existing `.codewiki` wiki keeps working, and so does a `.codewikiignore` file.

## Rename a wiki's folder

`codelore migrate-vault [<repo>]` renames the wiki's metadata folder `obsidian/.codewiki` to `obsidian/.codelore`. Commit the rename with the notes.

{% hint style="warning" %}
CodeWiki 0.10 or older cannot read a renamed wiki. Migrate a repository only when everyone who works on it has CodeLore.
{% endhint %}

## What keeps the old name

The repository `Fly-onlyone/CodeWiki` and this guide's address keep the old name for now, and so does the plugin marketplace, `codewiki`.
