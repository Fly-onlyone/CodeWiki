---
tags: [core, cw-client, test-suite]
---

# Tests of cw-client

> Tests of the `cw-client` crate in `crates/cw-client/tests`: 1 file, 1 test.

## What it protects

This suite guards one promise of the backend client: a request leaves no secret in the log, at any log level. The bearer token, the query string of a URL and the body of a request must never be written, and no line from the HTTP client libraries (`ureq`, `rustls`) may appear. The client's own lines, with method, route and status, must be there, so the test also proves the log was really at the most detailed level. It is an end to end test of the client against a small fake server, with real files and a real socket.

## Source

- `crates/cw-client/tests/log_secrets.rs` — test file

## How it works

The test binds a TCP listener on a free local port and serves every request with an empty JSON object from a thread. A helper reads each request to its end, head and body, because closing the connection early would fail the client's call. The test then sets the environment variables for the log folder, the log level (trace), the data folder, the backend address and the token, all under the `CODELORE_` names. It starts the process logger with `cw_core::logs::init`, checks that the level is Trace, and connects `cw_client::Backend`. It sends one GET with a search word in its query and one PUT with the same word in its body. Then it reads the log file back and checks it.

The suite has its own test program, because it installs the process logger and sets the environment. Run it with the command in `Tests`; there is only one test.

## Tests

- `crates/cw-client/tests/log_secrets.rs` — 1 test: `a_request_leaves_no_token_query_or_body_in_the_log`. Run: `cargo test -p cw-client --test log_secrets`.

## Protects

- [[Backend]]
- [[Logs Module]]
- [[Remote Module]]

## Gotchas

- It sets environment variables for the whole process. This is only safe because the program holds one test; adding a second test to the file would race on them.
- It checks that no log line comes from `ureq` or `rustls`, by the target name of the line. A new HTTP library with another module name would slip past that check, though the token and word checks would still catch a leak. These checks hold because `cw_core::logs` keeps no Debug or Trace line from other crates.
- The test relies on the exact text of the client's own log lines, so changing that wording fails it without any leak.
- It writes a folder under the system temporary folder, named by process id, and removes it at the end. A test that panics early leaves the folder behind.

## See also

- [[_index]]
- [[cw-client]]
- [[Testing]]
