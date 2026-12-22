use axum::extract::{Path, Query, State};
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{
    BehaviorTerminal, BehaviorTerminalEventPage, BehaviorTerminalPage, BehaviorTerminalPatch,
    BehaviorTerminalStats, TerminalEvent,
};
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::{JsonBody, LandscapeApiResp};
use crate::error::{LandscapeApiError, LandscapeApiResult};

pub fn get_terminal_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        .routes(routes!(list_terminals))
        .routes(routes!(terminal_stats))
        .routes(routes!(list_terminal_events, add_terminal_event))
        .routes(routes!(patch_terminal))
        .routes(routes!(upsert_terminal))
}

#[derive(Debug, Default, serde::Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TerminalQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub keyword: Option<String>,
    pub online: Option<bool>,
}

#[derive(Debug, Default, serde::Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TerminalEventQuery {
    pub mac: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

fn page_params(page: Option<u32>, page_size: Option<u32>) -> (u32, u32) {
    (page.unwrap_or(1).max(1), page_size.unwrap_or(20).clamp(1, 200))
}

#[utoipa::path(
    get,
    path = "/terminal/list",
    tag = "Behavior Terminal",
    params(TerminalQuery),
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorTerminalPage>))
)]
async fn list_terminals(
    State(state): State<LandscapeApp>,
    Query(query): Query<TerminalQuery>,
) -> LandscapeApiResult<BehaviorTerminalPage> {
    let (page, page_size) = page_params(query.page, query.page_size);
    let (items, total) = state
        .managed
        .behavior_terminal_store
        .list(query.keyword.as_deref(), query.online, page, page_size)
        .await?;
    LandscapeApiResp::success(BehaviorTerminalPage { items, total, page, page_size })
}

#[utoipa::path(
    get,
    path = "/terminal/stats",
    tag = "Behavior Terminal",
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorTerminalStats>))
)]
async fn terminal_stats(
    State(state): State<LandscapeApp>,
) -> LandscapeApiResult<BehaviorTerminalStats> {
    LandscapeApiResp::success(state.managed.behavior_terminal_store.stats().await?)
}

#[utoipa::path(
    get,
    path = "/terminal/events",
    tag = "Behavior Terminal",
    params(TerminalEventQuery),
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorTerminalEventPage>))
)]
async fn list_terminal_events(
    State(state): State<LandscapeApp>,
    Query(query): Query<TerminalEventQuery>,
) -> LandscapeApiResult<BehaviorTerminalEventPage> {
    let (page, page_size) = page_params(query.page, query.page_size);
    let (items, total) = state
        .managed
        .behavior_terminal_store
        .list_events(query.mac.as_deref(), page, page_size)
        .await?;
    LandscapeApiResp::success(BehaviorTerminalEventPage { items, total, page, page_size })
}

#[utoipa::path(
    post,
    path = "/terminal/events",
    tag = "Behavior Terminal",
    request_body = TerminalEvent,
    responses((status = 200, description = "Success", body = CommonApiResp<TerminalEvent>))
)]
async fn add_terminal_event(
    State(state): State<LandscapeApp>,
    JsonBody(event): JsonBody<TerminalEvent>,
) -> LandscapeApiResult<TerminalEvent> {
    if event.mac.trim().is_empty() {
        return Err(LandscapeApiError::ServiceConfig(
            landscape_common::database::ServiceConfigError::InvalidConfig {
                reason: "terminal mac must not be empty".into(),
            },
        ));
    }
    state.managed.behavior_terminal_store.append_event(event.clone()).await?;
    LandscapeApiResp::success(event)
}

#[utoipa::path(
    patch,
    path = "/terminal/{mac}",
    tag = "Behavior Terminal",
    params(("mac" = String, Path, description = "terminal mac")),
    request_body = BehaviorTerminalPatch,
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorTerminal>))
)]
async fn patch_terminal(
    State(state): State<LandscapeApp>,
    Path(mac): Path<String>,
    JsonBody(patch): JsonBody<BehaviorTerminalPatch>,
) -> LandscapeApiResult<Option<BehaviorTerminal>> {
    LandscapeApiResp::success(state.managed.behavior_terminal_store.patch(&mac, patch).await?)
}

#[utoipa::path(
    post,
    path = "/terminal/upsert",
    tag = "Behavior Terminal",
    request_body = BehaviorTerminal,
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorTerminal>))
)]
async fn upsert_terminal(
    State(state): State<LandscapeApp>,
    JsonBody(terminal): JsonBody<BehaviorTerminal>,
) -> LandscapeApiResult<BehaviorTerminal> {
    if terminal.mac.trim().is_empty() {
        return Err(LandscapeApiError::ServiceConfig(
            landscape_common::database::ServiceConfigError::InvalidConfig {
                reason: "terminal mac must not be empty".into(),
            },
        ));
    }
    LandscapeApiResp::success(state.managed.behavior_terminal_store.upsert(terminal).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_params_defaults_and_clamps() {
        assert_eq!(page_params(None, None), (1, 20));
        assert_eq!(page_params(Some(0), Some(0)), (1, 1));
        assert_eq!(page_params(Some(2), Some(100000)), (2, 200));
    }
}
