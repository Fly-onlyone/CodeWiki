---
tags: [core, cw-client, module]
---

# Win32 Module (cw-client)

> The Win32 calls of the client, its only `unsafe` code: ending the process of a backend that hung and that no running program started (`crate::local`).

## What it does

This is the only module of the client that uses `unsafe` code. It ends the process of a backend that hung when no running program started it, so the client cannot use a `Child` handle. It is used only by the replace path in [[Local Module]], and only on Windows.

## Source

- `crates/cw-client/src/win32.rs` — module `cw_client::win32`

## How it works

`end_process_of` opens the process with the rights to terminate, query and wait. A null handle (the process ended, or belongs to another user) gives false. `image_file` asks Windows for the full path of the program the process runs. If the file name does not match `program` (ignoring case), the process is left alone. Otherwise `TerminateProcess` is called and the function waits up to five seconds for the process to be gone. The handle is wrapped in `Process`, which closes it when dropped.

## Items

- `const END_WAIT_MS: u32` — how long `end_process_of` waits for an ended process to be gone.
- `struct Process` — A process handle, closed when dropped.
- `pub(crate) fn end_process_of(pid: u32, program: &str) -> bool` — end the process `pid` when its program's file is named `program`, without regard to case, and wait a few seconds for it to be gone. False when the process cannot be opened (it ended, or it is not this user's), runs another program, or could not be ended.
- `fn image_file(process: &Process) -> Option<String>` — the full path of the program `process` runs.

## Used by

- [[Local Module]] — from `end_backend_process`

## Tested by

1 test inline in `crates/cw-client/src/win32.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cw-client --lib win32::
cargo test -p codelore --test plugins
```

## What the tests protect

The one test starts a `ping` process. It checks that asking to end it as `codelore.exe` does nothing and leaves it running, and that asking with its real name (in upper case) ends it. So the guard that only the named program is ended, and the case-insensitive match, are held in place. The failure paths (no access, a path that cannot be read, a process that does not end in time) have no test.

## Gotchas

- Process ids are reused: the program-name check is what keeps this from killing an unrelated program. Do not remove it.
- The path buffer holds 32,768 wide characters, the longest a Windows path can be.
- A process of another user, or a protected one, cannot be opened, and the answer is false, not an error.

## See also

- [[_index]]
- [[cw-client]]
