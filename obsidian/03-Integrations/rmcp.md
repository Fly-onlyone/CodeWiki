---
tags: [integration]
---

# rmcp

> `rmcp` is the Rust SDK for the Model Context Protocol (MCP), the protocol coding agents use to call tools.

## What it does

`rmcp` is the Rust SDK for the Model Context Protocol (MCP), the protocol coding agents use to call tools. CodeLore uses it in the `codelore-mcp` crate to run a stdio bridge: an agent starts the program, speaks MCP over standard input and output, and the bridge forwards each tool call to the CodeLore backend. The SDK supplies the server traits, the tool macros, the model types and the stdio transport.

## Used for

Imported by 10 source files. Main users:

- [[Tools Module]] — imports `ErrorData`, `handler::server::wrapper::Parameters`, `model::CallToolResult`, `tool` and 1 more
- [[codelore-mcp]] — imports `ErrorData`, `ServiceExt`, `handler::server::wrapper::Parameters`, `model::CallToolResponse` and 3 more
- [[Bridge Module]] — imports `ErrorData`, `model::CallToolResponse`, `model::CallToolResult`, `model::ContentBlock` and 1 more
- [[Notes Module]] — imports `ErrorData`, `handler::server::wrapper::Parameters`, `model::CallToolResult`, `tool` and 1 more
- [[Params Module]] — imports `schemars`
- [[Projects Module]] — imports `ErrorData`, `handler::server::wrapper::Parameters`, `model::CallToolResult`, `tool` and 1 more
- [[Review Module (tools)]] — imports `ErrorData`, `handler::server::wrapper::Parameters`, `model::CallToolResult`, `tool` and 1 more
- [[Server Module]] — imports `ErrorData`, `RoleServer`, `ServerHandler`, `handler::server::router::tool::ToolRouter` and 10 more

## Configuration

- `crates/codelore-mcp/Cargo.toml` — declares the dependency: version `3.9.0`, locked `3.16.0`, features `server`, `transport-io`

## Wire-up

`main` first renames the legacy data folders of a CodeWiki install (`move_legacy_folders`), starts telemetry, then creates a `Bridge` and serves it with `ServiceExt::serve(stdio())`. It then waits for the agent to close the connection. `Bridge` implements `ServerHandler` through the `tool_handler` macro in `server.rs`. `get_info` names the server `codelore` and sends the instructions text an agent sees. That text names the skill `using-codelore`, or `using-codewiki` when the launch belongs to the plugin of before the rename. `tool_router` adds up the tool groups of projects, code, quality, notes and review. Each group is a set of methods marked with the `tool` macro and typed by `Parameters`, with schemas from `schemars` in `params.rs`.

A call reaches the SDK in two steps. `call_tool` first runs `screen` on a blocking thread, which may refuse the call before any backend starts. If it passes, `ToolCallContext` carries the request into the router. A tool's work runs through `Bridge::call` or `call_global`, which connect to the backend lazily and return results as `CallToolResult` text. `answered` turns an error marked as a refusal into a normal text result, so the agent reads the reason.

## Auth mode

The bridge itself does no sign-in. The stdio link is the trust boundary: whoever starts the program is the agent. Access control is a list of folders the owner keeps from coding agents, read from CodeLore's data folder on every call. The backend connection is found or started by `cl_client::Backend`.

## Gotchas

- Standard output carries the protocol. Nothing else may print there. Logs go to a file and standard error.
- A host that closes the connection before its first message is logged as a warning, not an error, so no useless error report is made.
- Listing tools never starts a backend. It connects on the first real call, and a failed start is retried on the next call.
- A refusal is sent as a successful result with text, not as a protocol error, so an agent reads and obeys it.
- `#[tool_handler]` writes `call_tool` only when the impl has none. The bridge writes its own, so that the screen runs before the router sees a call.
- The manifest asks for `rmcp` 3.9.0 or newer in the 3 line; the lock file decides the exact version, which `Configuration` shows.

## See also

- [[_index]]
