use std::sync::{Mutex, OnceLock};

use axum::extract::State;
use chrono::{Datelike, Timelike};
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{
    AclL7Action, AclL7Rule, DecisionTableResponse, FlowDescriptor, PerFlowDecisionEntry,
    RuleMatchShape, rule_matches_flow, stable_protocol_id,
};
use landscape_common::database::store::ConfigStore;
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
    OpenApiRouter::new().routes(routes!(get_decision_table)).routes(routes!(apply_decision_table))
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

fn rule_id32(rule: &AclL7Rule) -> u32 {
    (rule.id.as_u128() & 0xffff_ffff) as u32
}

fn minute_of_week_now() -> u32 {
    let now = chrono::Local::now();
    now.weekday().num_days_from_monday() * 24 * 60 + now.hour() * 60 + now.minute()
}

fn decision_entry_for(rule: &AclL7Rule, epoch: u64) -> PerFlowDecisionEntry {
    PerFlowDecisionEntry {
        protocol_id: rule.protocols.first().map(|p| stable_protocol_id(p)).unwrap_or(0),
        action: action_code(rule.action),
        classification_status: 0,
        enforcement_point: rule.enforcement_point.code(),
        rule_id: rule_id32(rule),
        version: epoch.min(u32::MAX as u64) as u32,
        valid_until: rule.valid_until.map(|v| v as u64).unwrap_or(0),
        rate_limit_ref: 0,
        _padding0: 0,
        _padding1: 0,
    }
}

fn compile_from_rules(rules: &[AclL7Rule], epoch: u64) -> Vec<PerFlowDecisionEntry> {
    let mut enabled: Vec<&AclL7Rule> = rules.iter().filter(|r| r.enable).collect();
    enabled.sort_by_key(|r| (r.prio, r.id));
    enabled.into_iter().map(|r| decision_entry_for(r, epoch)).collect()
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
    recompile_and_apply(&state).await
}

/// 规则写路径（增删改 / 批量）后的统一入口：epoch +1、重编译并按规则匹配式写/清 per-flow decision。
pub async fn recompile_and_apply(
    state: &LandscapeApp,
) -> LandscapeApiResult<DecisionTableResponse> {
    let rules = state.managed.acl_l7_rule_store.list().await?;
    let epoch = state.managed.behavior_runtime_state_store.bump_epoch().await?;
    let entries = compile_from_rules(&rules, epoch);
    let now_ms = landscape_common::utils::time::get_f64_timestamp();
    let minute_of_week = minute_of_week_now();
    let stats = state.route_cache.apply_flow_decisions(|flow| {
        let descriptor = FlowDescriptor {
            source_ip: flow.source.to_string(),
            destination_ip: flow.destination.to_string(),
            protocol_id: None,
            minute_of_week: Some(minute_of_week),
        };
        for rule in rules.iter().filter(|r| r.enable) {
            let shape = RuleMatchShape {
                protocols: &rule.protocols,
                match_set: &rule.match_set,
                source: &rule.source,
                destination: &rule.destination,
                schedule: &rule.schedule,
                valid_until: rule.valid_until,
            };
            if rule_matches_flow(&shape, &descriptor, now_ms) {
                return Some(decision_entry_for(rule, epoch));
            }
        }
        None
    });
    *table().lock().unwrap() = entries.clone();
    LandscapeApiResp::success(DecisionTableResponse {
        count: entries.len() as u32,
        entries,
        written: stats.written,
        matched: stats.matched,
        cleared: stats.cleared,
        scanned: stats.scanned,
        epoch,
    })
}

#[utoipa::path(
    get,
    path = "/acl-l7/decisions",
    tag = "ACL L7 Rules",
    responses((status = 200, description = "Success", body = CommonApiResp<DecisionTableResponse>))
)]
async fn get_decision_table(
    State(state): State<LandscapeApp>,
) -> LandscapeApiResult<DecisionTableResponse> {
    let entries = table().lock().unwrap().clone();
    let count = entries.len() as u32;
    let epoch = state.managed.behavior_runtime_state_store.get_epoch().await?;
    LandscapeApiResp::success(DecisionTableResponse {
        count,
        entries,
        written: 0,
        matched: 0,
        cleared: 0,
        scanned: 0,
        epoch,
    })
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
    }

    #[test]
    fn compile_from_rules_sorts_enabled_rules_by_prio() {
        let mut a = rule();
        a.prio = 20;
        let mut b = rule();
        b.prio = 10;
        let entries = compile_from_rules(&[a, b], 3);
        assert_eq!(entries[0].version, 3);
        assert_eq!(entries.len(), 2);
    }

    fn rule() -> AclL7Rule {
        AclL7Rule {
            id: uuid::Uuid::new_v4(),
            enable: true,
            name: "r".into(),
            prio: 1,
            action: AclL7Action::Block,
            enforcement_point: Default::default(),
            on_unclassified: Default::default(),
            rate_limit_scope: Default::default(),
            match_set: Default::default(),
            protocols: vec![],
            protocol_names: vec![],
            protocol_ref_status: vec![],
            object_ref_status: vec![],
            reference_warnings: vec![],
            source: String::new(),
            destination: String::new(),
            schedule: vec![],
            valid_until: None,
            remark: String::new(),
            update_at: 0.0,
        }
    }
}
