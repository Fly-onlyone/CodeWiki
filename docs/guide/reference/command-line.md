---
description: Every codelore command, with the options you are most likely to need.
icon: terminal
---

# Command line

`codelore` does everything the app does, from a terminal. Run it inside a repository, or name one with `--repo`. The old name `codewiki` still starts it.

```
codelore [--repo <folder>] [--json] <command>
```

| Option            | Meaning                                                       |
| ----------------- | ------------------------------------------------------------- |
| `--repo <folder>` | The repository to work on. Default: the current folder.       |
| `--json`          | Print JSON instead of text, for scripts.                      |
| `--version`       | Print the version.                                            |
| `--help`          | List the commands. `codelore <command> --help` describes one. |

## Write and update the wiki

| Command               | What it does                                                                                                                          |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `codelore init`       | Indexes the repository and writes the wiki for the first time, into `obsidian\` inside it.                                            |
| `codelore update`     | Indexes again and rewrites only the notes whose source changed. Run it after new commits.                                             |
| `codelore reindex`    | Rebuilds the index and leaves the notes alone.                                                                                        |
| `codelore status`     | Shows the state of the index and the wiki.                                                                                            |
| `codelore migrate-vault [<repo>]` | Renames a wiki's metadata folder `obsidian/.codewiki`, made by CodeWiki, to `obsidian/.codelore`. `<repo>` is the repository's root; without it, `--repo` or the current folder is used. Commit the rename with the notes. CodeWiki 0.10 or older cannot read a renamed wiki. It says so when the wiki already has the new name or when there is no wiki. See [Coming from CodeWiki](../getting-started/coming-from-codewiki.md). |
| `codelore agent-docs` | Writes a short project briefing into `CLAUDE.md` and `AGENTS.md`, between marker comments. Text outside the markers is never changed. |

{% hint style="info" %}
A note you edited is never overwritten. `update` turns the change it wanted to make into a proposal, which waits until you approve or reject it.
{% endhint %}

## Review proposals

| Command                 | What it does                                                |
| ----------------------- | ----------------------------------------------------------- |
| `codelore proposals`    | Lists the proposals that wait for review.                   |
| `codelore approve <id> [--keep <note>]` | Applies a proposal to its note. For a proposal that deletes notes, `--keep <note path>` keeps that note; repeat it for each one. |
| `codelore reject <id>`  | Discards a proposal. The same change is not proposed again. |

The command line decides one proposal at a time. To decide several at once, use the [Review](../the-app/review.md) page in the app.

## Look things up

| Command                         | What it does                                                                                                                                   |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| `codelore search <words>`       | Searches notes, symbols and files. `--kind note`, `symbol` or `file` keeps one kind. `--limit <n>` sets how many hits to show (10 by default). A search of every kind shares the places: of every five hits, two are notes, two are symbols and one is a file. |
| `codelore symbol <name>`        | Looks up symbols by name.                                                                                                                      |
| `codelore why <file or symbol>` | Says why something is the way it is: decision records, recorded rationale and recent commits.                                                  |
| `codelore decisions`            | Lists decision records. `--new <title>` creates one.                                                                                           |
| `codelore workspace`            | Shows every registered repository, and the external packages two or more of them use.                                                          |

## Analyse the code

| Command                           | What it reports                                                                                                                                                                                                                                                                                   |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `codelore hotspots`               | Files that are both large and often changed.                                                                                                                                                                                                                                                      |
| `codelore health`                 | A health score for each source file, worst first.                                                                                                                                                                                                                                                 |
| `codelore risk [file]`            | The risk of changing a file, or of your uncommitted changes when you name none.                                                                                                                                                                                                                   |
| `codelore tests`                  | Tests for each file, and source files no test reaches.                                                                                                                                                                                                                                            |
| `codelore impacted-tests [files]` | The tests to run after changing those files, or after your uncommitted changes, with the commands that run them. It covers every language CodeLore reads in depth.                                                                                                                                |
| `codelore coverage`               | Imports an LCOV or Cobertura report and ranks the least covered files by how often they change and how much depends on them. It finds `lcov.info`, `coverage.xml` and similar names in the repository; `--report <file>` names another. `--limit <n>` sets how many gaps to list (20 by default). |
| `codelore dead-code`              | Symbols nothing refers to, most certain first. Check before you delete.                                                                                                                                                                                                                           |
| `codelore doc-drift`              | Notes that no longer match the code, and how much of the code is documented.                                                                                                                                                                                                                      |
| `codelore security`               | Security patterns in Rust source, test code left out. `--level note`, `warning` or `error` sets the lowest level to show.                                                                                                                                                                         |
| `codelore refactor`               | Refactoring suggestions, each with its evidence and ordered steps. `--limit <n>` sets how many to show (10 by default).                                                                                                                                                                           |
| `codelore contracts`              | The HTTP endpoints the repository provides and the URL paths it calls, read from Rust source. `--workspace` matches the contracts of every registered repository against each other.                                                                                                              |

## Use it in CI

`codelore check` runs every analysis and reports the findings.

```
codelore check --format sarif --output codelore.sarif --fail-on error
```

| Option            | Values                              | Default         |
| ----------------- | ----------------------------------- | --------------- |
| `--format`        | `text`, `sarif`, `junit`            | `text`          |
| `--fail-on`       | `note`, `warning`, `error`, `never` | `error`         |
| `--output <file>` | Write the report to a file          | Standard output |

The command exits with status 1 when a finding is at or above the `--fail-on` level.

Each finding has a rule name. The rules are dead code (`dead-code`), file health (`health/...`), notes that no longer match the code (`doc-drift/...`), stale decision records (`decision/stale`) and security patterns (`security/...`). One more rule is about tests: `tests/unreached` reports a source file that has code, no unit tests and no test file that reaches it. It is a note, so `--fail-on` at its default does not fail on it. The note **Testing** lists the same files.

## Keep agents out of a folder

`codelore agents` keeps coding agents from using CodeLore in a folder. Without a folder, the current one is used.

| Command                             | What it does                                                                                  |
| ----------------------------------- | --------------------------------------------------------------------------------------------- |
| `codelore agents off [<folder>]`    | Adds the folder to the list of folders kept from coding agents.                               |
| `codelore agents on [<folder>]`     | Takes the folder off the list. It exits with status 1 when a folder above it is still listed. |
| `codelore agents list`              | Lists the folders kept from coding agents.                                                    |
| `codelore agents status [<folder>]` | Says whether the folder is kept, and by which entry.                                          |

See [Folders kept from coding agents](../agents/keep-agents-out.md).

## Agent hooks

Coding agents run this command themselves. You run it only to see what an agent sees.

| Command                                         | What it does                                                                                                                                                                                                                                                                                                                                                                                                 |
| ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `codelore hook session-start [--agent <agent>]` | Prints the briefing an agent gets when a session starts: whether the repository has a wiki, whether the wiki is stale, how many proposals and notes wait, and which tools read it. `--agent` is `claude-code` (the default) or `codex`. It writes nothing in the repository. On any error it prints nothing and exits with status 0. See [The session-start briefing](../agents/claude-code-plugin.md#the-session-start-briefing). |
| `codelore hook stop` | What Claude Code runs when a turn ends. With auto explaining on and the wiki behind a commit, it prints the answer that has Claude sync the wiki, once for each commit; otherwise nothing. It reads what Claude Code pipes in, so run by hand it prints nothing. See [The check at the end of a turn](../agents/claude-code-plugin.md#the-check-at-the-end-of-a-turn). |
| `codelore hook stats` | Prints the totals of the facts cards and search reminders the hooks gave agents: counts, sizes and times, never a path or a text. See [A file's facts before an edit](../agents/claude-code-plugin.md#a-files-facts-before-an-edit). |

The Claude Code plugin runs it at the start of each session. The Codex plugin runs it with `--agent codex`; see [Codex](../agents/codex.md).

## Run the backend yourself

`codelore serve` runs the HTTP backend that the app and coding agents use. You rarely need it: the app and the agent bridge start one when none is running. Only one backend serves a data folder: a second `serve` on the same data folder exits, and its clients use the first.

| Option          | Meaning                                                                                   |
| --------------- | ----------------------------------------------------------------------------------------- |
| `--host <ip>`   | The address to listen on. Default: `127.0.0.1`. Any other address needs `CODELORE_TOKEN`. |
| `--port <port>` | The port. Default: `0`, which picks a free port.                                          |

Use it to run the backend on another machine or in Docker, then point the clients at it with `CODELORE_URL` and `CODELORE_TOKEN`, or save it in Settings → Backend.
