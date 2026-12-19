//! `codewiki-mcp`, the MCP bridge under its old name, which plugins installed
//! before the rename start: runs `codelore-mcp` beside it on the same stdio,
//! and writes nothing of its own to stdout, which carries the protocol.

fn main() {
    std::process::exit(legacy_names::forward("codelore-mcp", &legacy_names::args()));
}
