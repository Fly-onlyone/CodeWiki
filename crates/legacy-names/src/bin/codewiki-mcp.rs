//! `codewiki-mcp`, the MCP bridge under its old name, which plugins installed
//! before the rename start: runs `codelore-mcp` beside it on the same stdio,
//! and writes nothing of its own to stdout, which carries the protocol.

// No Job Object ties `codelore-mcp` to this program: it inherits this
// program's standard input, the host's pipe itself, and ends when that pipe
// ends (`crates/codelore-mcp/tests/stdin_eof.rs`). Killed, this shim leaves it
// serving the host until the host closes the connection or exits, never
// longer.
fn main() {
    std::process::exit(legacy_names::forward("codelore-mcp", &legacy_names::args()));
}
