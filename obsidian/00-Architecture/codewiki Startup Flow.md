---
tags: [architecture, flow]
---

# codewiki Startup Flow

> Call sequence from the `main` entry point of `codewiki` across 8 parts of the codebase.

## Source

- `crates/codewiki/src/main.rs` — entry point

## How it works

```mermaid
sequenceDiagram
    autonumber
    participant p0 as codewiki
    participant p1 as cw-telemetry
    participant p2 as Logs Module
    participant p3 as Auto Explain Module
    participant p4 as Briefing Module
    participant p5 as Hook Head Module
    participant p6 as Paths Module
    participant p7 as Agents Off Module
    p0->>p1: init()
    p0->>p2: init_console()
    p0->>p3: load()
    p0->>p3: load_count()
    p0->>p4: explain_for()
    p0->>p4: brief()
    p0->>p5: save()
    p0->>p5: load()
    p0->>p4: stop()
    p0->>p1: sending()
    p0->>p6: data_dir()
    p0->>p1: send_test_report()
    p0->>p7: unreadable()
    p0->>p7: file()
```

`main` first parses the command line with clap. Then it picks one of four paths, in this order.

1. **Hooks.** `codewiki hook session-start` and `codewiki hook stop` (each with `--agent claude-code` or `codex`) run inside `catch_unwind`, with the panic hook silenced. Both start from `HookPlace::of`. It finds the project folder (from `CLAUDE_PROJECT_DIR` when `--repo` is the default), finds the vault root, and reads the list of folders kept from agents. If the session folder or the vault root is blocked, or the list cannot be read, the hook prints nothing. The exit status is always success.
   - `session_start_hook` reads the auto explain switch and count, asks `explain_for` whether to order a batch of notes, and prints the briefing. It saves the commit it ordered for with `hook_head::save`.
   - `stop_hook` runs at the end of a turn. Only Claude Code has it. If auto explaining is on and the wiki is behind a commit not yet judged, `briefing::stop` returns an order, and the hook prints a JSON block with a reason. It saves the commit first, so each commit is ordered for once.
2. **`sentry-test`.** Calls `cw_telemetry::init`, checks `sending()`, and sends one report with `send_test_report`, or panics on request.
3. **`agents`.** Edits or lists the folders kept from coding agents.
4. **Everything else, through `run`.** `serve` calls `cw_telemetry::init`, the only command that sends error reports. Every other command calls `init_console` at warning level. `run` then resolves the repository root, loads settings through `data_dir`, and dispatches to the matching `cw_wiki` function.

The `update` command ends in `print_report`. It lists the notes whose explanation may be behind the code in two groups: those an agent can explain, and, on separate lines, those edited by hand, marked as the owner's to update. The diagram lists only calls into other documented parts.

## Depends on

- [[codewiki]]
- [[cw-telemetry]]
- [[Logs Module]]
- [[Auto Explain Module]]
- [[Briefing Module]]
- [[Hook Head Module]]
- [[Paths Module]]
- [[Agents Off Module]]

## Gotchas

- A hook must never disturb an agent session. A panic is caught and hidden, an argument error exits with success when the command line holds `hook`, and any failure prints nothing.
- `hook_input` reads stdin on a helper thread, at most 64 KB, and waits at most one second. A host that keeps stdin open cannot hold up the hook. With auto explaining off, stdin is not read at all.
- The Stop hook says nothing when: auto explaining is off, no JSON came in, `stop_hook_active` is true (the agent is already held by an order), the mode is plan, the session is in a linked git worktree, the folder is closed to agents, there is no wiki, or the commit was judged before. Without the `stop_hook_active` check, every turn would end in the same order.
- If the commit cannot be saved, the Stop hook does not print the order. Otherwise it would repeat on every turn.
- A folder closed to coding agents gets no briefing. The same holds for a closed vault root and an unreadable list file: when in doubt, the hook says nothing.
- A linked git worktree never gets the order to explain notes. The check also runs on the vault root, because a worktree inside the main checkout finds the main checkout's vault.
- Only `serve` starts error reporting. Other commands send nothing.
- `serve`, `sentry-test`, `agents` and `hook` are handled before the repository path is resolved, so they work outside a repository. The later `unreachable!` arms depend on that order.
- `agents on` and `agents off` read the list first. A list that cannot be read is reported and never overwritten.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
