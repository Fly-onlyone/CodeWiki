//! What the server tells an agent that connects, and how it answers a call to
//! a tool.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler, tool_handler};

use crate::bridge::{Bridge, answered};

impl Bridge {
    /// Every tool of the bridge, from the groups of `crate::tools`.
    pub(crate) fn tool_router() -> ToolRouter<Self> {
        Self::projects_tools()
            + Self::code_tools()
            + Self::quality_tools()
            + Self::notes_tools()
            + Self::features_tools()
            + Self::review_tools()
    }
}

/// What the server tells an agent about its tools. The plugin-qualified name
/// in it, the skill `using-codelore`, is CodeLore's: [`instructions`] gives
/// the old plugin's for a launch under CodeWiki's names.
const INSTRUCTIONS: &str = "CodeLore serves a maintained wiki and a structural index of the repository. Call get_overview first in an unfamiliar codebase. Before editing a file or symbol, call get_context on it. Use search_codebase to locate things and read_note for a note; read_note leaves out the walk-through of calls unless you pass full: true. After editing, call get_impacted_tests to learn which tests to run. Call sync_wiki after substantial code changes. Other tools answer by task: get_blast_radius, get_change_risk and get_risk before a change; get_why and list_decisions for the reasons behind code; get_answer for a question in words; get_architecture, get_dependency_path, get_contracts and get_workspace for structure; get_health, get_hotspots, get_dead_code, get_coverage, get_security_findings and get_refactoring_plan for quality; get_symbol for one definition; the using-codelore skill, where the host has it, maps each task to its tool. open_project adds a folder to CodeLore's project list and close_project removes one, which deletes nothing on disk; the user's settings can switch either off. In a folder kept from coding agents every tool refuses. One exception: `open_project` with another folder in `repo` adds that folder to CodeLore's project list, when the user asks for it. CodeLore writes each note's facts and you write its explanation: list_waiting_notes shows the notes that wait, get_note_brief gives one note with the sections that are yours, submit_note sends what you wrote. get_feature_brief and submit_features do the same for the list of what the software does, by feature, when the user asks for it. get_proposals and decide_proposal are for the agent that reviews wiki proposals when the user turned on auto review.";

/// The server's instructions for the plugin of this launch: the skill is
/// `using-codelore`, or `using-codewiki` in a session the plugin of before
/// the rename started (`legacy`, `cl_core::env::legacy_launch`), whose host
/// has only that skill.
pub(crate) fn instructions(legacy: bool) -> String {
    INSTRUCTIONS.replace(
        "using-codelore",
        &format!("using-{}", cl_core::env::plugin_name(legacy)),
    )
}

#[tool_handler]
impl ServerHandler for Bridge {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("codelore", env!("CARGO_PKG_VERSION")))
            .with_instructions(instructions(cl_core::env::legacy_launch()))
    }

    /// Refuse before the router sees the call, so a closed folder starts no
    /// backend. `#[tool_handler]` writes `call_tool` only when it is absent;
    /// this one is the macro's own body behind the screen.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let bridge = self.clone();
        let (tool, arguments) = (request.name.clone(), request.arguments.clone());
        let refused = tokio::task::spawn_blocking(move || bridge.screen(&tool, arguments.as_ref()))
            .await
            .map_err(|e| McpError::internal_error(format!("tool task failed: {e}"), None))?;
        if let Some(text) = refused {
            return Ok(CallToolResult::success(vec![ContentBlock::text(text)]).into());
        }
        let call = ToolCallContext::new(self, request, context);
        answered(Self::tool_router().call(call).await)
    }
}
