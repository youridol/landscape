use axum::extract::Query;
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{
    AuditAggResponse, AuditAggRow, AuditEvent, AuditEventPage, AuditExportResponse,
    normalize_audit_query,
};
use landscape_common::database::ServiceConfigError;
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::{JsonBody, LandscapeApiResp};
use crate::behavior::audit_store;
use crate::error::{LandscapeApiError, LandscapeApiResult};

pub fn get_audit_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        .routes(routes!(get_audit_events, add_audit_event))
        .routes(routes!(get_audit_agg))
        .routes(routes!(get_audit_export))
}

#[derive(Debug, Default, serde::Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AuditQueryRequest {
    pub from: Option<u64>,
    pub to: Option<u64>,
    pub page: Option<u32>,
    pub limit: Option<u32>,
}

fn bad_query(reason: impl std::fmt::Debug) -> LandscapeApiError {
    LandscapeApiError::ServiceConfig(ServiceConfigError::InvalidConfig {
        reason: format!("audit query invalid: {reason:?}"),
    })
}

fn window(q: &AuditQueryRequest) -> Result<(u64, u64, u32, u32), LandscapeApiError> {
    let parsed = normalize_audit_query(&landscape_common::behavior::AuditQueryParams {
        from: q.from,
        to: q.to,
        page: q.page,
        limit: q.limit,
    })
    .map_err(bad_query)?;
    Ok((parsed.from, parsed.to, parsed.page, parsed.limit))
}

fn audit_store_error(err: sqlx::Error) -> LandscapeApiError {
    LandscapeApiError::ServiceConfig(ServiceConfigError::InvalidConfig {
        reason: format!("behavior audit store: {err}"),
    })
}

#[utoipa::path(
    get,
    path = "/audit/events",
    tag = "ACL L7 Rules",
    params(AuditQueryRequest),
    responses((status = 200, description = "Success", body = CommonApiResp<AuditEventPage>))
)]
async fn get_audit_events(
    Query(q): Query<AuditQueryRequest>,
) -> LandscapeApiResult<AuditEventPage> {
    let (from, to, page, limit) = window(&q)?;
    let (items, total) =
        audit_store::list_events(from, to, page, limit).await.map_err(audit_store_error)?;
    LandscapeApiResp::success(AuditEventPage { items, total, page, limit })
}

#[utoipa::path(
    post,
    path = "/audit/events",
    tag = "ACL L7 Rules",
    request_body = AuditEvent,
    responses((status = 200, description = "Success", body = CommonApiResp<AuditEvent>))
)]
async fn add_audit_event(JsonBody(event): JsonBody<AuditEvent>) -> LandscapeApiResult<AuditEvent> {
    audit_store::insert_batch(std::slice::from_ref(&event)).await.map_err(audit_store_error)?;
    LandscapeApiResp::success(event)
}

#[utoipa::path(
    get,
    path = "/audit/agg",
    tag = "ACL L7 Rules",
    params(AuditQueryRequest),
    responses((status = 200, description = "Success", body = CommonApiResp<AuditAggResponse>))
)]
async fn get_audit_agg(Query(q): Query<AuditQueryRequest>) -> LandscapeApiResult<AuditAggResponse> {
    let (from, to, _page, _limit) = window(&q)?;
    let items: Vec<AuditAggRow> =
        audit_store::list_agg(from, to).await.map_err(audit_store_error)?;
    let total = items.len() as u64;
    LandscapeApiResp::success(AuditAggResponse { items, total })
}

#[utoipa::path(
    get,
    path = "/audit/export",
    tag = "ACL L7 Rules",
    params(AuditQueryRequest),
    responses((status = 200, description = "Success", body = CommonApiResp<AuditExportResponse>))
)]
async fn get_audit_export(
    Query(q): Query<AuditQueryRequest>,
) -> LandscapeApiResult<AuditExportResponse> {
    let (from, to, _page, _limit) = window(&q)?;
    let (items, total) =
        audit_store::list_events(from, to, 1, 200).await.map_err(audit_store_error)?;
    LandscapeApiResp::success(AuditExportResponse { items, total })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_query_requires_from_to_and_caps_limit() {
        assert!(window(&AuditQueryRequest::default()).is_err());
        let q = AuditQueryRequest {
            from: Some(0),
            to: Some(10),
            page: Some(1),
            limit: Some(100),
        };
        assert_eq!(window(&q).unwrap(), (0, 10, 1, 100));
        let bad = AuditQueryRequest {
            from: Some(0),
            to: Some(10),
            page: Some(1),
            limit: Some(10000),
        };
        assert!(window(&bad).is_err());
    }
}
