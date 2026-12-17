use axum::extract::Query;
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{
    ProtocolLeaf, ProtocolTree, ProtocolTreeGroup, ProtocolTreeResponse,
};
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::LandscapeApiResp;
use crate::error::LandscapeApiResult;

pub fn get_protocol_tree_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new().routes(routes!(get_protocol_tree))
}

#[derive(Debug, Default, serde::Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProtocolTreeQuery {
    /// optional keyword; matches keep their ancestor groups
    pub keyword: Option<String>,
}

#[utoipa::path(
    get,
    path = "/protocol-tree",
    tag = "ACL L7 Rules",
    params(ProtocolTreeQuery),
    responses((status = 200, description = "Success", body = CommonApiResp<ProtocolTreeResponse>))
)]
async fn get_protocol_tree(
    Query(query): Query<ProtocolTreeQuery>,
) -> LandscapeApiResult<ProtocolTreeResponse> {
    let tree = ProtocolTree::builtin();
    let tree = match query.keyword.as_deref() {
        Some(keyword) => tree.search(keyword),
        None => tree,
    };
    LandscapeApiResp::success(protocol_tree_response(&tree))
}

fn protocol_tree_response(tree: &ProtocolTree) -> ProtocolTreeResponse {
    let groups = tree
        .groups
        .iter()
        .map(|group| ProtocolTreeGroup {
            id: group.id.clone(),
            name: group.name.clone(),
            children: group
                .children
                .iter()
                .map(|child| ProtocolLeaf {
                    id: child.id.clone(),
                    name: child.name.clone(),
                    group_ids: vec![group.id.clone()],
                })
                .collect(),
        })
        .collect();
    ProtocolTreeResponse {
        version: tree.version.clone(),
        groups,
        leaves: tree.leaves(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_tree_search_keeps_ancestor_path() {
        let tree = ProtocolTree::builtin().search("短视频");
        assert_eq!(tree.groups.len(), 1);
        assert_eq!(tree.groups[0].id, "g.video");
        assert_eq!(tree.groups[0].children.len(), 1);
    }

    #[test]
    fn protocol_tree_response_has_version_leaves() {
        let tree = ProtocolTree::builtin();
        let response = protocol_tree_response(&tree);
        assert_eq!(response.version, "2026-12-17");
        assert_eq!(response.leaves.len(), 5);
        assert_eq!(response.leaves[0].group_ids, vec!["g.video".to_string()]);
        assert_eq!(response.groups[0].id, "g.video");
        assert_eq!(response.groups[0].children.len(), 2);
    }
}
