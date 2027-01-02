# CodeLore plugin for Claude Code

Registers the `codelore` MCP server so Claude Code can read the repository's wiki and structural index, a `SessionStart` hook that tells Claude the wiki is there, a `Stop` hook that has Claude sync the wiki after a commit when auto explaining is on, a `PreToolUse` hook that gives Claude a file's wiki facts at its first edit and tells it about another project's wiki when its work moves there, the skill `using-codelore`, which maps each task to the tool that answers it, the skill `write-notes`, with which Claude writes the explanations of the notes, the agent `note-writer`, which writes them in the background when auto explaining is on, the skill `write-features`, with which Claude writes the list of what the software does, by feature, the agent `feature-writer`, which does that in the background when auto explaining is on and the list is missing or leaves too much out, and the agent `proposal-reviewer`, which reviews the proposals that wait in the background when auto review is on: it approves what it has checked against the code and holds the rest, with a reason, for the user. It never rejects, it never edits a note, and it always holds a proposal that deletes notes (`agents/proposal-reviewer.md`: Sonnet, tools `Read`, `Grep`, `Glob` and the CodeLore tools `get_proposals`, `decide_proposal`, `read_note` and `get_context`).

## Requirements

`codelore` and `codelore-mcp` must be on `PATH`. The setup program and the release zip's `install.cmd` both put them there (see Install in the root `README.md`); open a new terminal afterwards. To build them from source instead:

```
cargo install --path crates/codelore
cargo install --path crates/codelore-mcp
```

The bridge starts a local backend on first use. To use a backend running in Docker or on another machine instead, set `CODELORE_URL` and `CODELORE_TOKEN` in the environment Claude Code runs in.

## Install

```
claude plugin marketplace add "%LOCALAPPDATA%\Programs\CodeLore\plugins"
claude plugin install codelore@codewiki
```

The first line adds the `plugins` folder of an installation made with the setup program or the release zip (in PowerShell: `"$env:LOCALAPPDATA\Programs\CodeLore\plugins"`). The folder holds the plugin and nothing else. Claude Code reads it where it is, so nothing is downloaded and git is not needed.

Without that installation, add the repository in its place, or the folder of a clone:

```
claude plugin marketplace add Fly-onlyone/CodeWiki --sparse .claude-plugin plugins/claude-code
```

With `--sparse`, Claude Code checks out only the marketplace file and this plugin's folder, not the whole repository. It needs git. A marketplace added from GitHub without `--sparse` holds the whole repository: run `claude plugin marketplace remove codelore`, then add it again with this command.

The plugin is installed for your user; `--scope project` on the install records it in the repository's `.claude/settings.json` instead.

Then start Claude Code, or run `/reload-plugins` in a session that is already open. `/mcp` lists the server as `plugin:codelore:codelore`.

To update or remove it:

```
claude plugin update codelore@codewiki        # then restart Claude Code
claude plugin uninstall codelore@codewiki
claude plugin marketplace remove codelore
```

## Tools

| Tool | Use |
|---|---|
| `get_overview` | Home note, the features of the software and index status. Start here. |
| `get_context` | What to know before touching a file or symbol, with the feature it belongs to. |
| `get_symbol` | Definition, members, dependencies and users of a symbol. |
| `search_codebase` | Full-text search over notes, symbols and files. |
| `get_answer` | Best-matching note summaries for a question. |
| `get_dependency_path` | Shortest dependency chain between two symbols. |
| `get_architecture` | Architecture flow notes in full. |
| `read_note` | One note: what the thing is for, its items, its gotchas and what it depends on. `full: true` adds the walk-through of calls under `How it works`. |
| `get_why` | Why a file or symbol is the way it is: decision records that cite it, rationale recorded in notes, and the latest commits that touched it. |
| `list_decisions` | Decision records with their status, and which are stale because the code they cite changed. |
| `get_risk` | Risk of changing one file, 0 to 100, with the reasons. |
| `get_change_risk` | Risk of a set of changed files taken together (by default the uncommitted changes), files that usually change with them but are missing, and files outside the change that depend on it. |
| `get_blast_radius` | Files affected if a file changes its behavior: direct dependents, then further hops. |
| `get_impacted_tests` | Tests to run after a change (by default the uncommitted changes), nearest first, with the commands that run them (`cargo test` for Rust, `dotnet test` for C#, `go test` for Go, `gradle` or `mvn` for Java and Kotlin, `ctest` or the test executable for C and C++, `pytest` or `python -m unittest` for Python, `vitest`, `jest`, `mocha`, `playwright`, `ava`, `node --test` or `bun test` through the package's own manager (`npm`, `pnpm`, `yarn`, `bun`) for TypeScript and JavaScript), plus changed files no test reaches. Every language CodeLore maps is covered. |
| `get_hotspots` | Files that are both large and often changed, with main author and bus factor. |
| `get_dead_code` | Symbols nothing refers to, marked `likely` or `possible`. Verify before deleting. |
| `get_health` | Files scoring below 10 with the findings behind the score, plus documentation coverage and drift. |
| `get_coverage` | Line coverage from an LCOV or Cobertura report, with the least covered files ranked by how often they change and how much depends on them. `report` imports a new report. |
| `get_security_findings` | Security pattern findings in Rust source, test code excluded: hard-coded secrets, shell commands and SQL built with `format!`, disabled TLS verification, `unsafe` blocks with no `// SAFETY:` comment and more. |
| `get_refactoring_plan` | Refactoring suggestions, highest priority first, each with its evidence and ordered steps. No model is involved. |
| `get_contracts` | HTTP endpoints a repository provides and the URL paths it calls. With `workspace: true`, matched across all registered repositories. |
| `sync_wiki` | Re-index and update the wiki. Notes a person edited are never overwritten; changes to them wait as proposals. Says how many notes wait for an explanation. |
| `list_waiting_notes` | The notes that wait for an agent to explain them: those whose explanation may be behind the code first, then those never explained, then those that lack only the section `What the tests protect` (`why` is `incomplete`). `folder` and `files` narrow the list. |
| `get_note_brief` | What an agent needs to explain one note: the note, which sections are the agent's, the source files to read, and the limits of text and pictures. |
| `submit_note` | Send the sections an agent wrote for a note, with pictures. CodeLore checks them and puts them into the note; it answers `saved` or the faults to fix. A note a person edited is not written: the text waits as a proposal. |
| `get_feature_brief` | What an agent needs to write the list of features: the packages with what each is for, the menu entries, commands and routes found in the code, the present list with the notes no feature holds, and the icons. `folder` gives the notes of one folder of the wiki instead. |
| `submit_features` | Send the whole list of features. CodeLore checks it and saves it; it answers `saved` with what is not placed yet, or the faults to fix. A list a person edited is not replaced: the new one waits as a proposal. |
| `get_proposals` | For auto review: the proposals that wait for a decision, one line each (id, kind `sync`, `agent` or `retire`, note, reason, and who held it and why), or with `id` one proposal in full: the notes a retire proposal would delete and the diff, cut at 400 lines. |
| `decide_proposal` | For auto review: `approve` or `hold` one pending proposal. `hold` needs a `reason`, one line the user reads; `model` is the reviewer's own name. It never rejects. A retire proposal, which deletes notes, is always held. While auto review is not on it answers that the user decides. |
| `list_repos` | Repositories the backend manages. |
| `open_project` | Add a folder to CodeLore's project list, or find it there, and say whether it has a wiki. Writes only CodeLore's own list, nothing in the folder. Refuses a folder that is not in the list while "Agents may open new projects" is off in the app. The one tool that answers in a folder kept from coding agents, for another folder in `repo`. |
| `close_project` | Remove a project from the list. `repo` (id, name or path) is required. Deletes nothing on disk: the folder, its wiki and the index stay, and `open_project` brings the project back. Refuses while "Agents may close projects" is off, which it is until the user turns it on. |
| `get_workspace` | Every registered repository at a glance, and the external packages two or more of them use. |

Every tool except `list_repos`, `get_workspace` and `close_project` takes an optional `repo` path and defaults to the directory Claude Code runs in. `close_project` needs a `repo`: without one it would not know which project to remove.

Two switches in the app (Settings → Repositories → "Agents and the project list") decide what the tools may do with the list. "Agents may open new projects" (the file `agents-open.txt` in the data directory, on by default): while it is off, no tool adds a folder, so every tool, `open_project` and the default folder included, answers only in projects already in the list, by path, id or name, and says that the user can open the folder in the app or turn the switch on. "Agents may close projects" (`agents-close.txt`, off by default): `close_project` refuses until it is on. A missing file means the default; a file that exists but cannot be read, or says anything but `on` or `off`, counts as off for both. The bridge reads both at every call; the tools stay in the list either way. With opening off, a folder inside a listed project (the same git checkout, or neither a repository) is answered for that project, a path that does not exist on this machine is matched by name (a remote backend's projects), and a linked git worktree of a listed project is refused with a clause that says it is a project of its own. `close_project` refuses a name that two projects share, listing each id and path; a project open in the app stays on its screen until the app reloads its list.

## Using the tools

The skill `using-codelore` tells Claude which tool to call at each step: where to start in an unfamiliar repository, what to read before an edit, how to judge the risk of a change, why code is the way it is, how the parts connect, and how healthy the code is. Claude loads it when it reads, changes or reviews code in a repository that has a wiki, or when you ask which CodeLore tool fits a task. Claude Code defers MCP tools, so the skill also says how to load them: one `ToolSearch` call with `select:` and the full tool names, which start with `mcp__plugin_codelore_codelore__`. The server's own instructions name the same tools by task and point to the skill.

## Writing notes

CodeLore writes each note's facts from the code: where the thing is, its items, what it depends on. What the thing is for, how it works and what can go wrong is written by Claude, through the skill `write-notes`. CodeLore itself calls no AI model.

```
/codelore:write-notes                      the first 5 notes that wait
/codelore:write-notes waiting 12           the first 12
/codelore:write-notes waiting all          every note that waits, 20 at a time
/codelore:write-notes 01-Core/cl-parse/    the waiting notes of one folder
/codelore:write-notes "Scan Module"        one note
/codelore:write-notes changed              the notes about the files you changed
```

For each note Claude reads the note's source files, writes the sections that are its own, and sends them with `submit_note`. CodeLore checks what it gets and puts it into the note. Claude cannot change a fact: it sends sections, never a whole note.

- **Pictures.** Claude may add a picture to a section: boxes joined by arrows that show what happens from a cause to its result, and marked key points. The app draws them. `skills/write-notes/pictures.md` lists the components and their limits.
- **By itself.** After a code change, Claude writes the notes about the files it changed, at most three. The count of waiting notes in the session briefing does not start it on its own; auto explaining does (below).
- **Auto explaining** is on by default and is switched in the app (Settings → Repositories → "Auto explaining"; the file `auto-explain.txt` in the data directory, where `off` is off and a missing file is on). Under the switch, "Notes per session" sets how many notes a session explains: 5, 10, 20 (the default), 50, 100 or Unlimited (the file `auto-explain-count.txt`, a number or `all`; a missing or unreadable file means 20). When it is on, a session that starts fresh (`startup`, `resume` or `clear`) and is not in a linked git worktree gets an order in the briefing. The hook leaves the order out when the host reports plan mode; the order itself tells the agent to skip it in plan mode. The order says: when the user sends the first message, launch the `codelore:note-writer` agent in the background (`agents/note-writer.md`: Sonnet, tools `Read`, `Grep`, `Glob`, `Skill` and the CodeLore MCP tools, the `write-notes` skill preloaded) to explain that many waiting notes, stale first, and tell the user in one line. An agent writes at most 20 notes, so a larger count launches one agent for each 20: 50 notes take three agents (20, 20 and 10) at once. No more than eight run at a time: Unlimited with 203 notes waiting takes eleven agents, eight at once and the next one each time one finishes. Each agent lists its notes once, with `claim: true`, so that the other agents, and another session's, get other notes; a claim lasts 30 minutes. It edits no file and ends with one line: how many notes it saved, proposed or failed. A folder kept from coding agents gets no briefing and no agent. Each note uses your Claude usage allowance, and several agents at once use it faster.
- **Permissions.** The agent runs in the background, yet each CodeLore tool call it makes asks you in the main session unless `mcp__plugin_codelore_codelore__*` is allowed in your permission rules. Allow it to let the agent work without prompts.
- **A note you edited** is never written. Claude's text waits in the review queue as a proposal.
- **Tests.** Notes about code that tests reach have a `Tested by` section that CodeLore writes, and Claude writes `What the tests protect`: the behaviour the tests hold in place and what they leave unprotected. A test suite note (`Tests of <unit>`) and the `Testing` operations note are explained the same way. A note that lacks only that section waits as `incomplete` and gets that section alone.
- **CI.** A workflow note (`CI Workflow (<file>)`) has `Source`, `Triggers` and `Jobs` from CodeLore, and Claude writes `What it checks`, `When it fails` and `Run it locally` from the workflow file, its local actions and the scripts it runs. Secrets and environment variables are named, never valued. The `From Push to Release` operations note keeps the diagram CodeLore draws, and Claude explains the path from a push to a release in words.
- **After a code change** with no agent running, `sync_wiki` and `codelore update` refresh the facts of an explained note and keep its explanation. The note is marked as possibly behind and comes first in the list of waiting notes.

Writing many notes uses your Claude usage allowance: each note is a few file reads and one or two tool calls.

## The list of features

What the software does, in 5 to 20 features for somebody who has never seen the code: each with a name in plain words, one sentence, the wiki notes that belong to it, its parts and the steps through the code. Claude writes it through the skill `write-features`:

```
/codelore:write-features                                   write the list, or place what it leaves out
/codelore:write-features "split Editing into two features"  change that, and keep the rest
```

Claude reads the brief (`get_feature_brief`), then the notes of the large packages, and sends the whole list (`submit_features`). CodeLore refuses a list with words of the code in a name or a sentence, a member or a step that names no note, or more than a tenth of the notes about code in no feature, and names every fault. The next sync writes one note for each feature, in `obsidian/Features/`, and moves no other. For a large repository of 2,500 notes this reads about 20,000 tokens and writes about 5,000.

- **Members are rules.** A feature names folders of the wiki, so a new note of such a folder finds its feature by itself.
- **By itself.** With auto explaining on, a fresh session in a repository that has a wiki and no list launches the agent `codelore:feature-writer` in the background (`agents/feature-writer.md`: Sonnet, the `write-features` skill preloaded) to write it. Once more than a tenth of the notes about code are in no feature, it is launched to update the list. It follows the same rules as the `note-writer`: one order for a session, none in plan mode, in a linked git worktree or in a folder kept from coding agents. "Notes per session" does not count it.
- **A list you edited** (`obsidian/.codelore/features.json`) is never replaced. Claude's new one waits in the review queue, and no session is ordered to write another while it waits.

## Session-start hook

`hooks/hooks.json` runs `codelore hook session-start` on the `SessionStart` event: when a session starts or resumes, and after `/clear` and compaction. Claude Code adds what the command prints to Claude's context. The briefing is four to six lines, or two when the repository has no wiki yet:

- whether the repository has a wiki, and where its home note is (`obsidian/_HOME.md`);
- whether the wiki is up to date with `HEAD` or stale. It is stale only when files a sync reads changed since the commit the wiki was generated at; committing the wiki itself, a file named in `.codeloreignore` or an editor's folder does not make it stale. If git no longer knows that commit (after a rebase, or in a shallow clone), the wiki counts as stale. With auto explaining on, a fresh session and no note waiting, the stale line ends with the order to launch one `codelore:note-writer` "to sync the wiki and explain up to 20 of the notes that wait after it";
- how many proposals wait for review;
- how many notes wait for an explanation, when any does. The line states the count. It tells Claude to write notes when you ask or for files it changed; with auto explaining on and a fresh session, it orders the note-writer instead;
- that the repository has no list of features, and that the `write-features` skill writes one. With auto explaining on and a fresh session, the line orders the `codelore:feature-writer` instead, also when the list leaves more than a tenth of the notes about code out. There is no such line once a list holds them, or while a new list waits for your review;
- that the `get_overview` and `get_context` tools answer from the wiki.

For example:

```
CodeLore: this repository has a maintained wiki of 123 notes in `obsidian/`. Its home note is `obsidian/_HOME.md`.
The wiki is stale: it was generated at commit 3f2a9c1b7e, and HEAD is 9d04e6a1c2. The MCP tool `sync_wiki` brings it up to date.
Pending proposals: 2 (changes to human-edited notes that wait for review; those notes may lag behind the code).
Notes waiting for an explanation: 14 (3 whose explanation may be behind the code, 9 never explained, 2 without the section about their tests). CodeLore writes each note's facts from the code; what the thing is for and how it works is written by a coding agent, with the MCP tools `list_waiting_notes`, `get_note_brief` and `submit_note`. This line says what waits; write notes when the user asks, or for files you changed.
Features: this repository has no list of what the software does, by feature. The `write-features` skill writes one; use it when the user asks for the features.
The CodeLore MCP tools `get_overview` (architecture and index status) and `get_context` (what to know before touching a file or symbol) answer from this wiki. Call them before exploring the code by hand.
```

The command reads the vault's manifest, its proposals and its list of features, and asks git for `HEAD`. It does not start the backend, does not open the index, and writes nothing in the repository. It looks for the vault in the project folder (`CLAUDE_PROJECT_DIR`, otherwise the working directory) and its parent folders. It cannot fail a session: on any error it prints nothing and exits with status 0. The hook has a 10 second timeout; a run takes well under a second.

With auto explaining on and a fresh session, the end of the notes line is the order instead. With the default of 20 notes:

```
The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, launch the `codelore:note-writer` agent in the background to explain up to 20 waiting notes, stale first, tell the user in one line that it is writing wiki notes, then go on with their request. Do not write these notes yourself.
```

With 50 notes:

```
The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, launch 3 `codelore:note-writer` agents in the background at once, in one message, and tell 2 of them to explain 20 waiting notes each and the last to explain 10, stale first; tell the user in one line that 3 agents are writing wiki notes, then go on with their request. Do not write these notes yourself.
```

The line about the features orders in the same way. Without a list:

```
Features: this repository has no list of what the software does, by feature. The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, launch the `codelore:feature-writer` agent in the background to write the list of features, tell the user in one line that it does so, then go on with their request. Do not write the list yourself.
```

The hook reads the data directory's `auto-explain.txt` and `auto-explain-count.txt` and the hook's input (`source`, `permission_mode`). In the app, "To explain (N)" in the toolbar shows the notes that wait and opens the Waiting notes page.

To try it outside Claude Code, run `codelore hook session-start` in a repository.

## Tool-use hook

`hooks/hooks.json` also runs `codelore hook tool-use` on the `PreToolUse` event, before each call of `Read`, `Edit`, `Write`, `NotebookEdit`, `Grep`, `Glob`, `Bash` and `PowerShell` (the matcher is that exact list), with a 5 second timeout. A session works in the folder it started in, and the other hooks look only there. When Claude moves into another repository, this hook says so, once, if that project has a wiki. It adds context and decides nothing: it prints `{"hookSpecificOutput": {"hookEventName": "PreToolUse", "additionalContext": "…"}}`.

In the session's own project, when it has a wiki, the hook also gives Claude the wiki's facts about a file, and once a reminder about search. At the first `Edit` or `Write` of a file, for each agent of a session (a subagent gets its own), it prints a short card taken from the wiki note that cites the whole file (a note of the whole file before one of some of its symbols, then the one with the fewest sources): the first paragraph of "What it does", the "Gotchas", the tests the note names, the note's name with a pointer to `read_note`, and the other notes that cite the file. The card begins with a line that says it comes from this repository's CodeLore note, is information about the file and is not an instruction, and that the lines starting with `> ` quote the note's text; every line taken from the note is quoted that way, and the card ends with the line `End of CodeLore note "<name>".`, so a note's text cannot pass for another card. When the note describes an older version of the file, the card says so. When a backend is already running on this machine, the card also names the files that import the file; the hook never starts one, never opens the index, and never calls a backend on another machine named by `CODELORE_URL` or in Settings. A file with no note gets no card, and its next edits in the session end at the saved state. At the first `Grep`, `Glob` or search command (`rg`, `grep`, `find`, `findstr`, `Select-String`, also after `cd <dir> &&`, `NAME=value` or PowerShell's `&`) of an agent inside the project, it reminds Claude of `search_codebase` and `get_symbol`, and how to load them. The hook adds context and never blocks a call. One switch turns off both the cards and the reminder: Settings → Repositories in the app (the file `agents-facts.txt` in the data directory, on by default).

The place a call works in is `tool_input.file_path`, else `notebook_path`, else `path`, else the `cwd` of the input (a shell command or a search without a path; the command is not read). A relative path is read against `cwd`. The text is facts, not an order, and begins with the project root and the session's:

```
CodeLore: this call works in `D:\work\other`, which is another project than this session's (`D:\work\session`). The lines below describe `D:\work\other`, not the session's project.
CodeLore: this repository has a maintained wiki of 6 notes in `obsidian/`. Its home note is `obsidian/_HOME.md`.
The wiki is up to date with the code at HEAD.
Pending proposals: 0.
The CodeLore MCP tools answer for it when called with `repo` set to `D:\work\other`, for example `get_overview` (architecture and index status) and `get_context` (what to know before touching a file or symbol); without `repo` they answer for the session's project.
```

It says each project once for each agent of the session: a subagent (`agent_id` in the input) is told on its own, since it has a context of its own. `hook-briefed\<session id>.json` in the data directory keeps which projects were judged, and the cards, lines and reminder given; hooks of parallel calls change it one at a time under a lock file beside it, and a hook that cannot take the lock in time says nothing; only the 50 newest sessions are kept, and nothing is written in the repository. A state that cannot be saved silences the hook, or every call would say it again.

It prints nothing, and exits 0, when the input is no JSON object (or longer than 8 MiB; it still reads the rest, so the host's write does not fail), when a path in it is on another machine (`\\host\share`, never looked up), for a host other than Claude Code and Codex, for a place in the session's own project that needs no card or reminder (a file already carded, a file with no note, an agent already reminded, the switch off), in a session whose project has no wiki (nothing is saved for it either), in a folder without a wiki, in a folder kept from coding agents (or when the session's folder is kept, or the list cannot be read), for a project it already judged for that agent, for a linked git worktree, for the main checkout of the worktree the session works in, for a vault with no notes or home note yet, and on any error. The checks run cheapest first: no git call before the last two, and no index or backend at all. It is not switched by "Agents may open new projects": it only prints facts.

## Stop hook

`hooks/hooks.json` also runs `codelore hook stop` on the `Stop` event, when Claude finishes a turn. A commit made during a session leaves the wiki behind the code, and only a sync finds which notes are behind and which describe code that is gone; the briefing at the start is over by then.

With auto explaining on and the wiki behind `HEAD`, the command prints `{"decision": "block", "reason": "…"}`, which makes Claude go on with the reason:

```
CodeLore: the wiki is behind the code (generated at commit 3f2a9c1b7e, HEAD is 9d04e6a1c2). The user turned on auto explaining: call the MCP tool `sync_wiki` once. If its answer says that notes wait for an explanation, launch the `codelore:note-writer` agent in the background to explain up to 20 waiting notes, stale first. Then tell the user in one line what was done, and stop. Do not write these notes yourself. If `sync_wiki` fails, say so in one line and stop.
```

It asks once for each commit: the commit a hook last judged is kept in `hook-head\<repository id>.txt` in the data directory, and the session-start hook writes the same file when its briefing orders a sync, so one commit is never ordered for by both. The next fresh session asks again.

It prints nothing when auto explaining is off, when Claude is already going on because of a hook (`stop_hook_active`), in plan mode, in a linked git worktree, in a folder kept from coding agents, without a wiki, for changes that are not committed, for a commit of the wiki alone or of files a sync never reads, and on any error. It reads the hook's input, so run by hand it prints nothing. The hook has a 10 second timeout; a run usually costs one call to git.
