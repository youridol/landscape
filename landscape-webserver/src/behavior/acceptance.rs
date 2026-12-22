use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{BehaviorAcceptanceReport, run_acceptance_checks};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::LandscapeApiResp;
use crate::error::LandscapeApiResult;

pub fn get_acceptance_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new().routes(routes!(acceptance_selfcheck))
}

#[utoipa::path(
    get,
    path = "/acceptance/selfcheck",
    tag = "Behavior Acceptance",
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorAcceptanceReport>))
)]
async fn acceptance_selfcheck() -> LandscapeApiResult<BehaviorAcceptanceReport> {
    let checks = run_acceptance_checks();
    let total = checks.len() as u32;
    let passed = checks.iter().filter(|c| c.passed).count() as u32;
    LandscapeApiResp::success(BehaviorAcceptanceReport {
        total,
        passed,
        failed: total - passed,
        checks,
    })
}
