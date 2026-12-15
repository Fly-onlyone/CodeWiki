---
tags: [integration]
---

# rmcp

> External crate `rmcp`, imported by 10 source files.

## What it does

`rmcp` is the Rust SDK for the Model Context Protocol (MCP), the protocol coding agents use to call tools. CodeWiki uses it in the `codewiki-mcp` crate to run a stdio bridge: an agent starts the program, speaks MCP over standard input and output, and the bridge forwards each tool call to the CodeWiki backend. The SDK supplies the server traits, the tool macros, the model types and the stdio transport.

## Used for

Imported by 10 source files. Main users:

- [[codewiki-mcp]] — imports `ErrorData`, `RoleServer`, `ServerHandler`, `ServiceExt` and 11 more
- [[Tools Module]] — imports `ErrorData`, `handler::server::wrapper::Parameters`, `model::CallToolResult`, `tool` and 1 more
- [[Bridge Module]] — imports `ErrorData`, `model::CallToolResponse`, `model::CallToolResult`, `model::ContentBlock` and 1 more
- [[Notes Module]] — imports `ErrorData`, `handler::server::wrapper::Parameters`, `model::CallToolResult`, `tool` and 1 more
- [[Params Module]] — imports `schemars`
- [[Projects Module]] — imports `ErrorData`, `handler::server::wrapper::Parameters`, `model::CallToolResult`, `tool` and 1 more
- [[Review Module (tools)]] — imports `ErrorData`, `handler::server::wrapper::Parameters`, `model::CallToolResult`, `tool` and 1 more

## Configuration

- `crates/codewiki-mcp/Cargo.toml` — declares the dependency: version `3.9.0`, locked `3.13.0`, features `server`, `transport-io`

## Wire-up

`main` creates a `Bridge` and serves it with `ServiceExt::serve(stdio())`. It then waits for the agent to close the connection. `Bridge` implements `ServerHandler` through the `tool_handler` macro in `server.rs`, which also carries the instructions text an agent sees. `tool_router` adds up the tool groups of projects, code, quality, notes and review. Each group is a set of methods marked with the `tool` macro and typed by `Parameters`, with schemas from `schemars` in `params.rs`.

A call reaches the SDK in two steps. `call_tool` first runs `screen` on a blocking thread, which may refuse the call before any backend starts. If it passes, `ToolCallContext` carries the request into the router. A tool's work runs through `Bridge::call` or `call_global`, which connect to the backend lazily and return results as `CallToolResult` text. `answered` turns an error marked as a refusal into a normal text result, so the agent reads the reason.

## Auth mode

The bridge itself does no sign-in. The stdio link is the trust boundary: whoever starts the program is the agent. Access control is a list of folders the owner keeps from coding agents, read from CodeWiki's data folder on every call. The backend connection is found or started by `cw_client::Backend`.

## Gotchas

- Standard output carries the protocol. Nothing else may print there. Logs go to a file and standard error.
- A host that closes the connection before its first message is logged as a warning, not an error, so no useless error report is made.
- Listing tools never starts a backend. It connects on the first real call, and a failed start is retried on the next call.
- A refusal is sent as a successful result with text, not as a protocol error, so an agent reads and obeys it.
- The code asks for version 3.9.0 of the crate and is locked at 3.12.0.

## See also

- [[_index]]
