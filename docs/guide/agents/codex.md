---
description: >-
  Give Codex the wiki and the session-start briefing with the CodeLore plugin
  for Codex.
icon: plug
---

# Codex

The CodeLore plugin for Codex gives Codex the same tools and the same session-start briefing as the Claude Code plugin. It adds three things:

* **The `codelore` MCP server.** It runs `codelore-mcp`, the bridge Claude Code uses too, and gives Codex the 31 tools. See [MCP tools](mcp-tools.md).
* **A session-start briefing.** On `startup`, `resume`, `clear` and `compact`, a hook runs `codelore hook session-start --agent codex`. Codex adds what it prints as developer context. See [The session-start briefing](claude-code-plugin.md#the-session-start-briefing).
* **Three skills.** `write-notes` writes the explanations of waiting notes. `using-codelore` says which tool to call at each step of a change. `wiki-note-style` holds the house style of CodeLore's notes, for when Codex edits a note in `obsidian/` by hand.

{% hint style="info" %}
The plugin's files are checked against Codex's source and by a test. It has not yet been run in a Codex session.
{% endhint %}

## Install the plugin

{% stepper %}
{% step %}
### Install CodeLore

Follow [Install](../getting-started/install.md). Then open a new terminal, so that `codelore` and `codelore-mcp` are on your `PATH`.
{% endstep %}

{% step %}
### Add the marketplace and the plugin

```
codex plugin marketplace add "%LOCALAPPDATA%\Programs\CodeLore\plugins"
codex plugin add codelore@codewiki
```

In PowerShell the folder is `"$env:LOCALAPPDATA\Programs\CodeLore\plugins"`.

Without the Windows package, add the repository instead:

```
codex plugin marketplace add Fly-onlyone/CodeWiki --sparse .agents/plugins --sparse plugins/codex
```

With `--sparse`, Codex downloads only the marketplace file and the plugin's folder, not the whole repository. A marketplace added from GitHub without `--sparse` holds the whole repository with its history. Run `codex plugin marketplace remove codewiki`, then add it again with this command.
{% endstep %}

{% step %}
### Trust the hook once

Codex skips a hook that comes with a plugin until you trust it. Run `/hooks` in Codex and trust the `SessionStart` hook that runs `codelore hook session-start --agent codex`. Do it again after an update changes the hook.
{% endstep %}

{% step %}
### Start a new Codex session

Start a new session in the repository.
{% endstep %}
{% endstepper %}

{% hint style="warning" %}
The hook needs `--agent codex`. Without it, the hook gives the order that Claude Code follows, and Codex cannot follow that. The plugin sets it for you.
{% endhint %}

## Writing notes with Codex

With [auto explaining](writing-notes.md#auto-explaining) on, the briefing tells Codex to use the `write-notes` skill after your first request, for as many notes as **Notes per session** says (20 by default, or Unlimited). Codex lists 20 notes at a time. Codex has no background agent: it writes the notes itself, after it finishes your request.

When the wiki is behind the latest commit and no note waits yet, the briefing tells Codex to call `sync_wiki` after your first request, and to explain what waits after it. Codex has no check at the end of a turn, so a commit made in a session is picked up when the next session starts.

## Update or remove the plugin

Codex installs a copy of the plugin. After you install a new CodeLore version, replace the copy:

```
codex plugin remove codelore@codewiki
codex plugin add codelore@codewiki
```

When the marketplace came from GitHub, run `codex plugin marketplace upgrade codewiki` first, so that Codex fetches the new version.

To remove the plugin and the marketplace:

```
codex plugin remove codelore@codewiki
codex plugin marketplace remove codewiki
```

## How it finds the repository

* Codex starts the MCP server in the folder the session runs in. Every tool except `list_repos` and `get_workspace` uses that folder unless it is given a `repo` path.
* The hook looks for the wiki in the same folder and in the folders above it, so a session started in a subfolder still gets the briefing. It reads the wiki's manifest and asks git for `HEAD`. It does not start the backend. On any error it prints nothing and exits with status 0, so it cannot fail a session.

The bridge starts a local backend on first use. To use a backend in Docker or on another machine, set `CODELORE_URL` and `CODELORE_TOKEN` in the environment Codex runs in, or save it in Settings → Backend.

## Without the plugin

You can set up the same by hand, in `~/.codex/config.toml`:

```toml
[mcp_servers.codelore]
command = "codelore-mcp"
args = []

[[hooks.SessionStart]]
matcher = "startup|resume|clear|compact"

[[hooks.SessionStart.hooks]]
type = "command"
command = "codelore hook session-start --agent codex"
timeout = 10
```

`codex mcp add codelore -- codelore-mcp` adds the server alone. A hook added this way also waits for `/hooks` before it runs.

To use a backend on another machine, add `env = { CODELORE_URL = "http://127.0.0.1:7411", CODELORE_TOKEN = "<token>" }` to the `[mcp_servers.codelore]` table.

{% hint style="warning" %}
Do not use the plugin and this setup together. Codex would start two `codelore` servers.
{% endhint %}
