use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::decision::{
    CLASSIFICATION_UNCLASSIFIED, PER_FLOW_ACTION_ALLOW, PER_FLOW_ACTION_BLOCK,
    PER_FLOW_ACTION_MARK, PER_FLOW_ACTION_RATE_LIMIT, PER_FLOW_ACTION_REDIRECT,
    PerFlowDecisionEntry,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum EnforcementPoint {
    PreClassification,
    #[default]
    PostClassification,
    Proxy,
}

impl EnforcementPoint {
    pub fn code(self) -> u8 {
        match self {
            Self::PreClassification => crate::decision::ENFORCEMENT_PRE_CLASSIFICATION,
            Self::PostClassification => crate::decision::ENFORCEMENT_POST_CLASSIFICATION,
            Self::Proxy => crate::decision::ENFORCEMENT_PROXY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum OnUnclassified {
    #[default]
    Allow,
    Block,
    AuditOnly,
}

impl OnUnclassified {
    pub fn action(self) -> Option<u8> {
        match self {
            Self::Allow => Some(PER_FLOW_ACTION_ALLOW),
            Self::Block => Some(PER_FLOW_ACTION_BLOCK),
            Self::AuditOnly => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassificationStatus {
    Classified,
    Unclassified,
}

/// ADR-004：行为规则使用独立优先级空间（`behavior_plane`），DNS 决策先行。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PolicyPlane {
    DnsPlane,
    #[default]
    BehaviorPlane,
}

/// 协议稳定 ID 的数值形式（写入 per-flow decision entry 的 `protocol_id`）。
/// djb2：与旧 `decision.rs` 的 hash 保持同值，compiler 与 matcher 只此一处。
pub fn stable_protocol_id(protocol: &str) -> u32 {
    let mut h: u32 = 5381;
    for b in protocol.bytes() {
        h = h.wrapping_mul(33).wrapping_add(b as u32);
    }
    h
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRule {
    pub rule_id: u32,
    pub prio: u32,
    pub enable: bool,
    pub action: u8,
    pub protocol_id: u32,
    pub on_unclassified: OnUnclassified,
    pub enforcement_point: EnforcementPoint,
    pub version: u32,
    pub valid_until: u64,
    pub rate_limit_ref: u32,
}

/// 行为规则按 `prio` 升序编译为决策表（按优先级首个命中）。
pub fn compile_decision_table(rules: &[DecisionRule]) -> Vec<PerFlowDecisionEntry> {
    let mut enabled: Vec<&DecisionRule> = rules.iter().filter(|rule| rule.enable).collect();
    enabled.sort_by_key(|rule| (rule.prio, rule.rule_id));
    enabled
        .into_iter()
        .map(|rule| PerFlowDecisionEntry {
            protocol_id: rule.protocol_id,
            action: rule.action,
            classification_status: CLASSIFICATION_UNCLASSIFIED,
            enforcement_point: rule.enforcement_point.code(),
            rule_id: rule.rule_id,
            version: rule.version,
            valid_until: rule.valid_until,
            rate_limit_ref: rule.rate_limit_ref,
            _padding0: 0,
            _padding1: 0,
        })
        .collect()
}

/// `unclassified` 时按 `on_unclassified` 三态求值；默认 `allow`（fail-open）。
pub fn evaluate_action(
    action: u8,
    on_unclassified: OnUnclassified,
    status: ClassificationStatus,
) -> Option<u8> {
    match status {
        ClassificationStatus::Classified => Some(action),
        ClassificationStatus::Unclassified => on_unclassified.action(),
    }
}

pub fn is_valid_action(action: u8) -> bool {
    matches!(
        action,
        PER_FLOW_ACTION_ALLOW
            | PER_FLOW_ACTION_BLOCK
            | PER_FLOW_ACTION_MARK
            | PER_FLOW_ACTION_RATE_LIMIT
            | PER_FLOW_ACTION_REDIRECT
    )
}

/// 版本按 flow 惰性刷新：新 flow 用当前 active_version；已有 flow 到下一决策点才刷新。
#[derive(Debug, Clone, Default)]
pub struct LazyVersionTable {
    active_version: u32,
    flows: BTreeMap<u64, u32>,
}

impl LazyVersionTable {
    pub fn new(active_version: u32) -> Self {
        Self { active_version, flows: BTreeMap::new() }
    }

    pub fn active_version(&self) -> u32 {
        self.active_version
    }

    pub fn set_active_version(&mut self, version: u32) {
        self.active_version = version;
    }

    pub fn new_flow(&mut self, flow_id: u64) -> u32 {
        self.flows.insert(flow_id, self.active_version);
        self.active_version
    }

    /// 已有 flow 的下一次决策点才检查版本并刷新。
    pub fn decision_point(&mut self, flow_id: u64) -> u32 {
        let entry = self.flows.entry(flow_id).or_insert(self.active_version);
        *entry = self.active_version;
        *entry
    }

    pub fn version_of(&self, flow_id: u64) -> Option<u32> {
        self.flows.get(&flow_id).copied()
    }

    /// 规则删除或 block 收紧时，只刷新受影响的 flow（主动失效扫描）。
    pub fn invalidate(&mut self, flow_ids: &[u64]) -> usize {
        let mut count = 0;
        for flow_id in flow_ids {
            if self.flows.remove(flow_id).is_some() {
                count += 1;
            }
        }
        count
    }
}

/// 规则删除或 block 收紧时返回受影响的 rule id（主动失效扫描面）。
pub fn tightened_rule_ids(old: &[(u32, u8)], new: &[(u32, u8)]) -> Vec<u32> {
    let old_map: BTreeMap<u32, u8> = old.iter().copied().collect();
    let new_map: BTreeMap<u32, u8> = new.iter().copied().collect();
    let mut affected = Vec::new();
    for rule_id in old_map.keys() {
        match new_map.get(rule_id) {
            None => affected.push(*rule_id),
            Some(new_action)
                if *new_action == PER_FLOW_ACTION_BLOCK
                    && old_map[rule_id] != PER_FLOW_ACTION_BLOCK =>
            {
                affected.push(*rule_id)
            }
            _ => {}
        }
    }
    affected.sort_unstable();
    affected.dedup();
    affected
}

/// L7 block 默认 `post_classification`：首包已放行 → 审计标 `first_packet_egressed: true`。
pub fn first_packet_egressed(action: u8, enforcement_point: EnforcementPoint) -> bool {
    action == PER_FLOW_ACTION_BLOCK && enforcement_point == EnforcementPoint::PostClassification
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(rule_id: u32, prio: u32, action: u8) -> DecisionRule {
        DecisionRule {
            rule_id,
            prio,
            enable: true,
            action,
            protocol_id: 7,
            on_unclassified: OnUnclassified::Allow,
            enforcement_point: EnforcementPoint::PostClassification,
            version: 1,
            valid_until: 0,
            rate_limit_ref: 0,
        }
    }

    #[test]
    fn compile_decision_table_sorts_by_prio_first_match() {
        let mut rules =
            vec![rule(2, 20, PER_FLOW_ACTION_BLOCK), rule(1, 10, PER_FLOW_ACTION_ALLOW)];
        rules.push(DecisionRule { enable: false, ..rule(3, 1, PER_FLOW_ACTION_BLOCK) });
        let table = compile_decision_table(&rules);
        assert_eq!(table.len(), 2);
        assert_eq!(table[0].rule_id, 1);
        assert_eq!(table[1].rule_id, 2);
        assert_eq!(table[0].action, PER_FLOW_ACTION_ALLOW);
        assert_eq!(table[0].classification_status, CLASSIFICATION_UNCLASSIFIED);
    }

    #[test]
    fn unclassified_defaults_fail_open_and_three_state_works() {
        assert_eq!(OnUnclassified::default(), OnUnclassified::Allow);
        assert_eq!(
            evaluate_action(
                PER_FLOW_ACTION_BLOCK,
                OnUnclassified::default(),
                ClassificationStatus::Unclassified
            ),
            Some(PER_FLOW_ACTION_ALLOW)
        );
        assert_eq!(
            evaluate_action(
                PER_FLOW_ACTION_BLOCK,
                OnUnclassified::Block,
                ClassificationStatus::Unclassified
            ),
            Some(PER_FLOW_ACTION_BLOCK)
        );
        assert_eq!(
            evaluate_action(
                PER_FLOW_ACTION_BLOCK,
                OnUnclassified::AuditOnly,
                ClassificationStatus::Unclassified
            ),
            None
        );
        assert_eq!(
            evaluate_action(
                PER_FLOW_ACTION_BLOCK,
                OnUnclassified::Allow,
                ClassificationStatus::Classified
            ),
            Some(PER_FLOW_ACTION_BLOCK)
        );
    }

    #[test]
    fn enforcement_point_defaults_to_post_classification_for_l7_block() {
        assert_eq!(EnforcementPoint::default(), EnforcementPoint::PostClassification);
        assert!(first_packet_egressed(PER_FLOW_ACTION_BLOCK, EnforcementPoint::default()));
        assert!(!first_packet_egressed(PER_FLOW_ACTION_ALLOW, EnforcementPoint::default()));
        assert!(!first_packet_egressed(PER_FLOW_ACTION_BLOCK, EnforcementPoint::PreClassification));
    }

    #[test]
    fn version_is_lazy_per_flow_and_tightened_rules_are_invalidated() {
        let mut table = LazyVersionTable::new(1);
        assert_eq!(table.new_flow(10), 1);
        table.set_active_version(2);
        assert_eq!(table.version_of(10), Some(1));
        assert_eq!(table.decision_point(10), 2);
        assert_eq!(table.new_flow(20), 2);

        assert_eq!(
            tightened_rule_ids(
                &[
                    (1, PER_FLOW_ACTION_ALLOW),
                    (2, PER_FLOW_ACTION_BLOCK),
                    (3, PER_FLOW_ACTION_ALLOW)
                ],
                &[(2, PER_FLOW_ACTION_BLOCK), (3, PER_FLOW_ACTION_BLOCK)],
            ),
            vec![1, 3]
        );
        assert_eq!(table.invalidate(&[10]), 1);
        assert_eq!(table.version_of(10), None);
    }

    #[test]
    fn all_five_actions_are_valid_codes() {
        assert!(is_valid_action(PER_FLOW_ACTION_ALLOW));
        assert!(is_valid_action(PER_FLOW_ACTION_BLOCK));
        assert!(is_valid_action(PER_FLOW_ACTION_MARK));
        assert!(is_valid_action(PER_FLOW_ACTION_RATE_LIMIT));
        assert!(is_valid_action(PER_FLOW_ACTION_REDIRECT));
        assert!(!is_valid_action(99));
    }

    #[test]
    fn stable_protocol_id_is_deterministic_djb2() {
        assert_eq!(stable_protocol_id("a"), 177670);
        assert_eq!(stable_protocol_id("a"), stable_protocol_id("a"));
        assert_ne!(stable_protocol_id("a"), stable_protocol_id("b"));
    }

    #[test]
    fn policy_plane_defaults_to_behavior_plane_apart_from_dns() {
        assert_eq!(PolicyPlane::default(), PolicyPlane::BehaviorPlane);
        assert_ne!(PolicyPlane::BehaviorPlane, PolicyPlane::DnsPlane);
    }
}
