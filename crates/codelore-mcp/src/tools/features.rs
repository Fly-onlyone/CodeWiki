//! The tools an agent writes the list of features with: what the software
//! does, in plain words, and which notes belong to each thing it does.

use cl_client::encode;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{ErrorData as McpError, tool, tool_router};
use serde_json::json;

use crate::bridge::{Bridge, text};
use crate::format::{features_brief_text, features_outcome_text, folder_notes_text};
use crate::params::{FeatureBriefParams, SubmitFeaturesParams};

#[tool_router(router = features_tools, vis = "pub(crate)")]
impl Bridge {
    #[tool(
        description = "Get what you need to write or update the list of features: what the software does for its users, in plain words, each with the wiki notes that belong to it. The brief holds the packages with what each is for, the menu entries, commands and routes found in the code, the present list with the notes no feature holds yet, and the limits. Pass `folder` to get the notes of one folder of the wiki, for a large package that holds several features and for the paths of the notes your steps name. Then call submit_features with the `base` value from this brief. Use it when the user asks for the features of a project, or when the list leaves many notes out."
    )]
    pub(crate) async fn get_feature_brief(
        &self,
        Parameters(p): Parameters<FeatureBriefParams>,
    ) -> Result<CallToolResult, McpError> {
        let folder = p.folder.filter(|folder| !folder.trim().is_empty());
        let query = match &folder {
            Some(folder) => format!("?folder={}", encode(folder)),
            None => String::new(),
        };
        let brief = self
            .call(p.repo, move |b, id| {
                b.get(&format!("/v1/repos/{id}/features/brief{query}"))
            })
            .await?;
        text(match folder {
            Some(folder) => folder_notes_text(&folder, &brief),
            None => features_brief_text(&brief),
        })
    }

    #[tool(
        description = "Send the whole list of features you wrote: each feature with its name, one plain sentence, its members, its parts and the steps through the code. It replaces the present list, so send every feature, also the ones you did not change. The answer is `saved` with what is not placed yet, or a list of faults to fix and send again, or a request to read the brief again. A list a person edited is not replaced: yours is queued for them to review. After `saved`, call sync_wiki, which writes one note for each feature."
    )]
    pub(crate) async fn submit_features(
        &self,
        Parameters(p): Parameters<SubmitFeaturesParams>,
    ) -> Result<CallToolResult, McpError> {
        let body = json!({
            "base": p.base,
            "model": p.model,
            "project": p.project,
            "features": p.features,
            "behind": p.behind.unwrap_or_default(),
        });
        let outcome = self
            .call(p.repo, move |b, id| {
                b.put(&format!("/v1/repos/{id}/features"), &body)
            })
            .await?;
        text(features_outcome_text(&outcome))
    }
}
