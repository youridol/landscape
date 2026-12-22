use axum::extract::{Path, Query, State};
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{LearnedFeature, LearnedFeaturePage, LearnedFeatureStats};
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::{JsonBody, LandscapeApiResp};
use crate::error::{LandscapeApiError, LandscapeApiResult};

pub fn get_learning_policy_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        .routes(routes!(list_learned_features, upsert_learned_feature))
        .routes(routes!(deprecate_learned_feature))
        .routes(routes!(learning_policy_stats))
}

#[derive(Debug, Default, serde::Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LearnedFeatureQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub status: Option<String>,
    pub keyword: Option<String>,
}

#[utoipa::path(
    get,
    path = "/learning-policy/features",
    tag = "Behavior Learning Policy",
    params(LearnedFeatureQuery),
    responses((status = 200, description = "Success", body = CommonApiResp<LearnedFeaturePage>))
)]
async fn list_learned_features(
    State(state): State<LandscapeApp>,
    Query(query): Query<LearnedFeatureQuery>,
) -> LandscapeApiResult<LearnedFeaturePage> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 200);
    let mut items = state.managed.learned_feature_store.list().await?;
    if let Some(status) = query.status.as_deref().filter(|s| !s.trim().is_empty()) {
        items.retain(|f| f.status.as_str() == status);
    }
    if let Some(keyword) = query.keyword.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        let needle = keyword.to_lowercase();
        items.retain(|f| {
            f.fingerprint.to_lowercase().contains(&needle)
                || f.protocol_id.to_lowercase().contains(&needle)
        });
    }
    items.sort_by(|a, b| b.updated_at.total_cmp(&a.updated_at));
    let total = items.len() as u64;
    let start = ((page - 1) as usize).saturating_mul(page_size as usize);
    let items: Vec<LearnedFeature> =
        items.into_iter().skip(start).take(page_size as usize).collect();
    LandscapeApiResp::success(LearnedFeaturePage { items, total, page, page_size })
}

#[utoipa::path(
    post,
    path = "/learning-policy/features",
    tag = "Behavior Learning Policy",
    request_body = LearnedFeature,
    responses((status = 200, description = "Success", body = CommonApiResp<LearnedFeature>))
)]
async fn upsert_learned_feature(
    State(state): State<LandscapeApp>,
    JsonBody(feature): JsonBody<LearnedFeature>,
) -> LandscapeApiResult<LearnedFeature> {
    if feature.fingerprint.trim().is_empty() {
        return Err(LandscapeApiError::ServiceConfig(
            landscape_common::database::ServiceConfigError::InvalidConfig {
                reason: "learned feature fingerprint must not be empty".into(),
            },
        ));
    }
    state.managed.learned_feature_store.upsert_by_fingerprint(feature.clone()).await?;
    LandscapeApiResp::success(feature)
}

#[utoipa::path(
    post,
    path = "/learning-policy/features/{fingerprint}/deprecate",
    tag = "Behavior Learning Policy",
    params(("fingerprint" = String, Path, description = "learned feature fingerprint")),
    responses((status = 200, description = "Success", body = CommonApiResp<LearnedFeature>))
)]
async fn deprecate_learned_feature(
    State(state): State<LandscapeApp>,
    Path(fingerprint): Path<String>,
) -> LandscapeApiResult<Option<LearnedFeature>> {
    let now = landscape_common::utils::time::get_f64_timestamp();
    LandscapeApiResp::success(
        state.managed.learned_feature_store.deprecate_by_fingerprint(&fingerprint, now).await?,
    )
}

#[utoipa::path(
    get,
    path = "/learning-policy/stats",
    tag = "Behavior Learning Policy",
    responses((status = 200, description = "Success", body = CommonApiResp<LearnedFeatureStats>))
)]
async fn learning_policy_stats(
    State(state): State<LandscapeApp>,
) -> LandscapeApiResult<LearnedFeatureStats> {
    let items = state.managed.learned_feature_store.list().await?;
    let mut stats = LearnedFeatureStats { total: items.len() as u64, ..Default::default() };
    for item in &items {
        match item.status.as_str() {
            "provisional" => stats.provisional += 1,
            "confirmed" => stats.confirmed += 1,
            "deprecated" => stats.deprecated += 1,
            _ => {}
        }
    }
    LandscapeApiResp::success(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use landscape_common::behavior::LearnedFeatureStatus;

    #[test]
    fn learned_feature_status_strings_match_filter() {
        assert_eq!(LearnedFeatureStatus::Provisional.as_str(), "provisional");
        assert_eq!(LearnedFeatureStatus::Confirmed.as_str(), "confirmed");
        assert_eq!(LearnedFeatureStatus::Deprecated.as_str(), "deprecated");
    }
}
