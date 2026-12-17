use std::sync::{Mutex, OnceLock};

use axum::extract::State;
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::database::store::ConfigStore;
use landscape_common::behavior::{
    AclL7Action, AclL7Rule, DecisionRule, DecisionTableResponse, PerFlowDecisionEntry,
    compile_decision_table,
};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::LandscapeApiResp;
use crate::error::LandscapeApiResult;

static DECISION_TABLE: OnceLock<Mutex<Vec<PerFlowDecisionEntry>>> = OnceLock::new();

fn table() -> &'static Mutex<Vec<PerFlowDecisionEntry>> {
    DECISION_TABLE.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn get_decision_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        .routes(routes!(get_decision_table))
        .routes(routes!(apply_decision_table))
}

fn action_code(action: AclL7Action) -> u8 {
    match action {
        AclL7Action::Allow => 0,
        AclL7Action::Block => 1,
        AclL7Action::Mark => 2,
        AclL7Action::RateLimit => 3,
        AclL7Action::Redirect => 4,
    }
}

fn protocol_id(protocols: &[String]) -> u32 {
    let first = protocols.first().map(String::as_str).unwrap_or("");
    let mut h: u32 = 5381;
    for b in first.bytes() {
        h = h.wrapping_mul(33).wrapping_add(b as u32);
    }
    h
}

fn compile_from_rules(rules: &[AclL7Rule]) -> Vec<PerFlowDecisionEntry> {
    let decision_rules: Vec<DecisionRule> = rules
        .iter()
        .map(|r| DecisionRule {
            rule_id: (r.id.as_u128() & 0xffff_ffff) as u32,
            prio: r.prio,
            enable: r.enable,
            action: action_code(r.action),
            protocol_id: protocol_id(&r.protocols),
            on_unclassified: r.on_unclassified,
            enforcement_point: r.enforcement_point,
            version: 0,
            valid_until: r.valid_until.unwrap_or(0.0) as u64,
            rate_limit_ref: 0,
        })
        .collect();
    compile_decision_table(&decision_rules)
}

#[utoipa::path(
    post,
    path = "/acl-l7/decisions/apply",
    tag = "ACL L7 Rules",
    responses((status = 200, description = "Success", body = CommonApiResp<DecisionTableResponse>))
)]
async fn apply_decision_table(
    State(state): State<LandscapeApp>,
) -> LandscapeApiResult<DecisionTableResponse> {
    let rules = state.managed.acl_l7_rule_store.list().await?;
    let entries = compile_from_rules(&rules);
    let count = entries.len() as u32;
    let written: u32 = entries
        .iter()
        .map(|e| {
            landscape_ebpf::maps::route::cache::apply_per_flow_decision_to_rt4_cache(
                &state.ebpf_paths,
                e,
            ) as u32
        })
        .sum();
    *table().lock().unwrap() = entries.clone();
    LandscapeApiResp::success(DecisionTableResponse { count, entries, written })
}

#[utoipa::path(
    get,
    path = "/acl-l7/decisions",
    tag = "ACL L7 Rules",
    responses((status = 200, description = "Success", body = CommonApiResp<DecisionTableResponse>))
)]
async fn get_decision_table() -> LandscapeApiResult<DecisionTableResponse> {
    let entries = table().lock().unwrap().clone();
    let count = entries.len() as u32;
    LandscapeApiResp::success(DecisionTableResponse { count, entries, written: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_code_maps_all_five_actions() {
        assert_eq!(action_code(AclL7Action::Allow), 0);
        assert_eq!(action_code(AclL7Action::Block), 1);
        assert_eq!(action_code(AclL7Action::Mark), 2);
        assert_eq!(action_code(AclL7Action::RateLimit), 3);
        assert_eq!(action_code(AclL7Action::Redirect), 4);
        assert_eq!(protocol_id(&["p.video.short".into()]), protocol_id(&["p.video.short".into()]));
    }
}
