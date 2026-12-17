use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{
    BehaviorReferenceCatalogResponse, BehaviorReferenceGroup, ReferenceCatalog,
};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::LandscapeApiResp;
use crate::error::LandscapeApiResult;

pub fn get_reference_catalog_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new().routes(routes!(get_reference_catalog))
}

#[utoipa::path(
    get,
    path = "/reference-catalog",
    tag = "ACL L7 Rules",
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorReferenceCatalogResponse>))
)]
async fn get_reference_catalog() -> LandscapeApiResult<BehaviorReferenceCatalogResponse> {
    let catalog = ReferenceCatalog::builtin();
    LandscapeApiResp::success(reference_catalog_response(&catalog))
}

fn reference_catalog_response(catalog: &ReferenceCatalog) -> BehaviorReferenceCatalogResponse {
    let to_groups = |map: &std::collections::BTreeMap<String, Vec<String>>| {
        map.iter()
            .map(|(id, members)| BehaviorReferenceGroup {
                id: id.clone(),
                members: members.clone(),
            })
            .collect::<Vec<_>>()
    };
    BehaviorReferenceCatalogResponse {
        address_objects: to_groups(&catalog.address_objects),
        ip_mac_groups: to_groups(&catalog.ip_mac_groups),
        protocol_cidr_extensions: to_groups(&catalog.protocol_cidr_extensions),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_catalog_exposes_address_and_ip_mac_groups() {
        let response = reference_catalog_response(&ReferenceCatalog::builtin());
        assert!(response.address_objects.iter().any(|g| g.id == "address:office"));
        assert!(response.ip_mac_groups.iter().any(|g| g.id == "ipmac:printers"));
    }
}
