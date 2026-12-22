use axum::extract::{Path, Query, State};
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{
    BehaviorModuleRecord, BehaviorModuleRecordInput, BehaviorModuleRecordPage,
};
use landscape_common::database::ServiceConfigError;
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::{JsonBody, LandscapeApiResp};
use crate::behavior::modules::is_known_module;
use crate::error::{LandscapeApiError, LandscapeApiResult};

pub fn get_module_record_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        .routes(routes!(list_module_records, add_module_record))
        .routes(routes!(update_module_record, delete_module_record))
}

#[derive(Debug, Default, serde::Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ModuleRecordQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

fn invalid(reason: &str) -> LandscapeApiError {
    LandscapeApiError::ServiceConfig(ServiceConfigError::InvalidConfig { reason: reason.into() })
}

fn validate(module: &str, payload: &str) -> Result<(), LandscapeApiError> {
    if !is_known_module(module) {
        return Err(LandscapeApiError::ServiceConfig(ServiceConfigError::NotFound {
            service_name: "behavior_module",
        }));
    }
    if serde_json::from_str::<serde_json::Value>(payload).is_err() {
        return Err(invalid("module record payload must be valid JSON"));
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/module-records/{module}",
    tag = "Behavior Module Records",
    params(ModuleRecordQuery, ("module" = String, Path, description = "behavior module id")),
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorModuleRecordPage>))
)]
async fn list_module_records(
    State(state): State<LandscapeApp>,
    Path(module): Path<String>,
    Query(query): Query<ModuleRecordQuery>,
) -> LandscapeApiResult<BehaviorModuleRecordPage> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 200);
    let (items, total) =
        state.managed.behavior_module_record_store.list(&module, page, page_size).await?;
    LandscapeApiResp::success(BehaviorModuleRecordPage { items, total, page, page_size })
}

#[utoipa::path(
    post,
    path = "/module-records/{module}",
    tag = "Behavior Module Records",
    params(("module" = String, Path, description = "behavior module id")),
    request_body = BehaviorModuleRecordInput,
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorModuleRecord>))
)]
async fn add_module_record(
    State(state): State<LandscapeApp>,
    Path(module): Path<String>,
    JsonBody(input): JsonBody<BehaviorModuleRecordInput>,
) -> LandscapeApiResult<BehaviorModuleRecord> {
    validate(&module, &input.payload)?;
    let now = landscape_common::utils::time::get_f64_timestamp();
    LandscapeApiResp::success(
        state
            .managed
            .behavior_module_record_store
            .upsert(&module, None, input.payload, now)
            .await?,
    )
}

#[utoipa::path(
    put,
    path = "/module-records/{module}/{id}",
    tag = "Behavior Module Records",
    params(
        ("module" = String, Path, description = "behavior module id"),
        ("id" = String, Path, description = "record id")
    ),
    request_body = BehaviorModuleRecordInput,
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorModuleRecord>))
)]
async fn update_module_record(
    State(state): State<LandscapeApp>,
    Path((module, id)): Path<(String, String)>,
    JsonBody(input): JsonBody<BehaviorModuleRecordInput>,
) -> LandscapeApiResult<BehaviorModuleRecord> {
    validate(&module, &input.payload)?;
    let now = landscape_common::utils::time::get_f64_timestamp();
    LandscapeApiResp::success(
        state
            .managed
            .behavior_module_record_store
            .upsert(&module, Some(&id), input.payload, now)
            .await?,
    )
}

#[utoipa::path(
    delete,
    path = "/module-records/{module}/{id}",
    tag = "Behavior Module Records",
    params(
        ("module" = String, Path, description = "behavior module id"),
        ("id" = String, Path, description = "record id")
    ),
    responses((status = 200, description = "Success", body = CommonApiResp<bool>))
)]
async fn delete_module_record(
    State(state): State<LandscapeApp>,
    Path((module, id)): Path<(String, String)>,
) -> LandscapeApiResult<bool> {
    LandscapeApiResp::success(
        state.managed.behavior_module_record_store.delete(&module, &id).await?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_rejects_invalid_json_and_unknown_module() {
        assert!(validate("dpi", "{not json").is_err());
        assert!(validate("not_a_module", "{}").is_err());
        assert!(validate("dpi", "{}").is_ok());
    }
}
