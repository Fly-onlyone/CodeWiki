# CodeLore plugin for Codex

Gives Codex the repository's wiki and structural index. The plugin adds:

- **The `codelore` MCP server.** It runs `codelore-mcp`, the same bridge Claude Code uses, and gives Codex the 33 tools listed in `plugins/claude-code/README.md`.
- **A session-start briefing.** On `startup`, `resume`, `clear` and `compact`, a hook runs `codelore hook session-start --agent codex`. Codex adds what it prints to the session as developer context: whether the repository has a wiki, whether the wiki is stale against `HEAD`, how many proposals wait for review, whether the repository has a list of features, and which tools to call first.
- **A hook before tool calls.** A `PreToolUse` hook runs `codelore hook tool-use --agent codex` before each `apply_patch` and shell (`Bash`) call, with a 5 second timeout. In the session's own project, when it has a wiki, it gives Codex a short card of wiki facts about a file at its first edit: the first paragraph of "What it does", the "Gotchas", the tests the note names and the notes that cite the file, taken from the wiki note and never an order; each line of the note is quoted with `> `, and the card ends with an end line. Codex names no project folder to a hook: the session's folder is the `cwd` of the hook's input. At the first search command in the project (`rg`, `grep`, `find`, `findstr`, `Select-String`, also after `cd <dir> &&`, `NAME=value` or PowerShell's `&`) of an agent it reminds Codex of `search_codebase` and `get_symbol`, once. It never blocks a call. One switch turns off both: Settings → Repositories in the app (the file `agents-facts.txt` in the data directory, on by default). The note about another project that has a wiki is Claude Code's only: for Codex the hook says nothing outside the session's project. The hook has not yet been run in a live Codex session. The two switches "Agents may open new projects" and "Agents may close projects" (Settings → Repositories in the app) decide, for Codex too, whether the `open_project` and `close_project` tools may change CodeLore's project list, and whether any tool may add a folder to it.
- **Five skills.** `review-proposals` reviews the proposals that wait when auto review is on (the app's switch, the file `proposal-review.txt` in the data directory): through `get_proposals` and `decide_proposal` it approves a proposal it has checked against the code, and holds the others, with a reason, for the user; it never rejects, and it always holds a proposal that deletes notes. The briefing tells Codex to use it after the user's first request. `write-notes` writes the explanations of waiting notes through the MCP tools, as the Claude Code skill does; with auto explaining on, the briefing tells Codex to use it after the user's first request, for as many notes as "Notes per session" in the app says (20 by default, or Unlimited), listing 20 at a time. When the wiki is behind `HEAD` and no note waits yet, the briefing tells Codex to call `sync_wiki` after the user's first request and to explain what waits after it: only a sync finds the notes behind the code and removes the notes of code that is gone. Codex has no hook at the end of a turn, so a commit made in a session is picked up by the next session. `write-features` writes the list of what the software does, by feature, through `get_feature_brief` and `submit_features`; with auto explaining on, the briefing tells Codex to use it after the user's first request when the repository has no list, or when more than a tenth of the notes about code are in no feature. `using-codelore` says which tool to call at each step of a change, and when to write or refresh the wiki with `sync_wiki`. `wiki-note-style` holds the house style of CodeLore's notes, for when Codex edits a note in `obsidian/` by hand.

## Requirements

`codelore` and `codelore-mcp` must be on `PATH`. The setup program and the release zip's `install.cmd` both put them there (see Install in the root `README.md`); open a new terminal afterwards. To build them from source instead:

```
cargo install --path crates/codelore
cargo install --path crates/codelore-mcp
```

## Install

```
codex plugin marketplace add "%LOCALAPPDATA%\Programs\CodeLore\plugins"
codex plugin add codelore@codewiki
```

The first line adds the `plugins` folder of an installation made with the setup program or the release zip (in PowerShell: `"$env:LOCALAPPDATA\Programs\CodeLore\plugins"`). Codex reads its marketplace from `.agents/plugins/marketplace.json` in that folder.

Without that installation, add the repository in its place, or the folder of a clone:

```
codex plugin marketplace add Fly-onlyone/CodeWiki --sparse .agents/plugins --sparse plugins/codex
```

With `--sparse`, Codex downloads only the marketplace file and this plugin's folder, not the whole repository. A marketplace added from GitHub without `--sparse` holds the whole repository with its history: run `codex plugin marketplace remove codelore`, then add it again with this command.

Then start a new Codex session in the repository.

**Trust the hook once.** Codex skips a hook that comes with a plugin until you review and trust it. Run `/hooks` in Codex, and trust the `SessionStart` hook that runs `codelore hook session-start --agent codex` and the `PreToolUse` hook that runs `codelore hook tool-use --agent codex`. Do it again after an update changes the hook. A hook you trusted before its command ended in `--agent codex` needs your trust again.

## Update or remove

Codex installs a copy of the plugin. After you install a new CodeLore version, replace the copy:

```
codex plugin remove codelore@codewiki
codex plugin add codelore@codewiki
```

When the marketplace came from GitHub, run `codex plugin marketplace upgrade codelore` first, so that Codex fetches the new version.

To remove the plugin and the marketplace:

```
codex plugin remove codelore@codewiki
codex plugin marketplace remove codelore
```

## How it finds the repository

- The MCP server has no `cwd` in `.mcp.json`, so Codex starts it in the folder the session runs in. Every tool except `list_repos`, `get_workspace` and `close_project` uses that folder unless it is given a `repo` path; `close_project` needs one.
- The hook looks for the wiki in the same folder and in the folders above it, so a session started in a subfolder still gets the briefing. It reads the vault's manifest and asks git for `HEAD`. It does not start the backend. On any error it prints nothing and exits with status 0, so it cannot fail a session.

The bridge starts a local backend on first use. To use a backend in Docker or on another machine, set `CODELORE_URL` and `CODELORE_TOKEN` in the environment Codex runs in.

## Without the plugin

The same setup by hand, in `~/.codex/config.toml`:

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

[[hooks.PreToolUse]]
matcher = "apply_patch|Bash"

[[hooks.PreToolUse.hooks]]
type = "command"
command = "codelore hook tool-use --agent codex"
timeout = 5
```

Without `--agent codex` the hook gives the Claude Code order, which Codex cannot follow. Auto explaining is the switch `auto-explain.txt` in CodeLore's data directory (Settings → Repositories → "Auto explaining" in the app); it is on unless the file says `off`. `auto-explain-count.txt` beside it holds how many notes a session explains, a number or `all` ("Notes per session" in the app); without it, 20. `codex mcp add codelore -- codelore-mcp` adds the server alone. A hook added this way also waits for `/hooks` before it runs. Do not use the plugin and this setup together: Codex would start two `codelore` servers.

## Status

The plugin's files are checked against Codex's source and by `crates/codelore/tests/plugins.rs`. It has not yet been run in a Codex session; that holds for the `PreToolUse` hook too, which is tested on input shaped as Codex's source defines it.
