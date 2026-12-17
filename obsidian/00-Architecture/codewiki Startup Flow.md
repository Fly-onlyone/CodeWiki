---
tags: [architecture, flow]
---

# codewiki Startup Flow

> Call sequence from the `main` entry point of `codewiki` across 10 parts of the codebase.

## Source

- `crates/codewiki/src/main.rs` — entry point

## How it works

```mermaid
sequenceDiagram
    autonumber
    participant p0 as codewiki
    participant p1 as Hook Module
    participant p2 as Agents Module
    participant p3 as cw-telemetry
    participant p4 as Logs Module
    participant p5 as Commands Module (codewiki)
    participant p6 as Error
    participant p7 as Tool Use Module
    participant p8 as Paths Module
    participant p9 as Agents Off Module
    p0->>p1: run()
    p0->>p2: run()
    p0->>p3: init()
    p0->>p4: init_console()
    p0->>p5: run()
    p0->>p6: user_message()
    p1->>p7: tool_use_hook()
    p0->>p3: sending()
    p0->>p8: data_dir()
    p0->>p3: send_test_report()
    p2->>p9: unreadable()
    p2->>p9: file()
    p2->>p9: normalize()
    p2->>p9: load()
```

`main` parses the command line with clap, then takes one of four paths, in this order.

1. **Hooks.** `hook session-start`, `hook stop` and `hook tool-use` run inside `catch_unwind` with the panic hook silenced. Each starts from `HookPlace::of`: it finds the project folder and the vault root, and reads the folders kept from agents. If a folder is blocked or the list cannot be read, the hook prints nothing. The exit status is always success.
   - `session_start_hook` asks `explain_for` whether to order a batch of notes, prints the briefing and saves the commit it ordered for.
   - `stop_hook` runs at the end of a turn, for Claude Code only. If auto explaining is on and the wiki is behind a commit not yet judged, `briefing::stop` returns an order, printed as JSON. The commit is saved first, so each commit is ordered for once.
   - `tool_use_hook` is the `PreToolUse` hook. `briefing::tool_place` finds where the call works and `briefing::other_project` says whether that is another project. If it has a wiki, the hook prints one `additionalContext` text, once for each agent.
2. **`sentry-test`.** Sends one test report, or panics on request.
3. **`agents`.** Edits or lists the folders kept from coding agents.
4. **Everything else, through `run`.** Only `serve` calls `cw_telemetry::init`, so only it sends error reports. Other commands call `init_console` at warning level. `run` resolves the repository root, loads the saved settings, configures semantic search and calls the matching `cw_wiki` function.

When `run` fails, `serve` logs that the backend stopped. Any other command prints one line, `error:` and `user_message()`, in plain words. Both exit with failure.

`update` ends in `print_report`: counts of notes written, kept, proposed, removed and adopted, the lint warnings by rule, notes that may be behind the code, and a pointer to `/codewiki:write-notes`.

## Depends on

- [[codewiki]]
- [[Hook Module]]
- [[Agents Module]]
- [[cw-telemetry]]
- [[Logs Module]]
- [[Commands Module (codewiki)]]
- [[Error]]
- [[Tool Use Module]]
- [[Paths Module]]
- [[Agents Off Module]]

## Gotchas

- A hook must never disturb an agent session. A panic is caught and hidden, an argument error exits with success when the command line holds `hook`, and any failure prints nothing.
- `hook_input` reads stdin on a helper thread, at most 64 KB, and waits at most one second. With auto explaining off, stdin is not read at all. The tool-use hook reads up to 8 MB, since a tool call can carry a whole file.
- The Stop hook says nothing when: auto explaining is off, no JSON came in, `stop_hook_active` is true, the mode is plan, the session is in a linked git worktree, the folder is closed to agents, there is no wiki, or the commit was judged before. Without the `stop_hook_active` check, every turn would end in the same order.
- If the commit cannot be saved, the Stop hook does not print the order, or it would repeat on every turn.
- The tool-use hook works only for Claude Code, and needs `CLAUDE_PROJECT_DIR` (or `--repo`) and a session id. It is silent for the session's own project, a folder with no wiki, a folder kept from agents, and a linked worktree of the same repository. It marks a project as briefed before it builds the text, so a state that cannot be saved means silence.
- A linked git worktree never gets the order to explain notes. The check also runs on the vault root, because a worktree inside the main checkout finds the main checkout's vault.
- `serve`, `sentry-test`, `agents` and `hook` are handled before the repository path is resolved, so they work outside a repository. Of these, only `serve` sets up error reports.
- `agents on` and `agents off` read the list first. A list that cannot be read is reported and never overwritten.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
