/// 既有 per-flow eBPF map 的扩展视图条目（见 `per_flow_decision_entry`）。
/// 只存 ID / 枚举 / 数字，不携带任何字符串；不内联 token bucket 状态。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PerFlowDecisionEntry {
    pub protocol_id: u32,
    pub action: u8,
    pub classification_status: u8,
    pub enforcement_point: u8,
    pub _padding0: u8,
    pub rule_id: u32,
    pub version: u32,
    pub valid_until: u64,
    pub rate_limit_ref: u32,
    pub _padding1: u32,
}

pub const PER_FLOW_DECISION_ENTRY_FIELDS: [&str; 8] = [
    "protocol_id",
    "action",
    "rule_id",
    "version",
    "valid_until",
    "rate_limit_ref",
    "classification_status",
    "enforcement_point",
];

pub const PER_FLOW_ACTION_ALLOW: u8 = 0;
pub const PER_FLOW_ACTION_BLOCK: u8 = 1;
pub const PER_FLOW_ACTION_MARK: u8 = 2;
pub const PER_FLOW_ACTION_RATE_LIMIT: u8 = 3;
pub const PER_FLOW_ACTION_REDIRECT: u8 = 4;

pub const CLASSIFICATION_UNCLASSIFIED: u8 = 0;
pub const CLASSIFICATION_CLASSIFIED: u8 = 1;

pub const ENFORCEMENT_PRE_CLASSIFICATION: u8 = 0;
pub const ENFORCEMENT_POST_CLASSIFICATION: u8 = 1;
pub const ENFORCEMENT_PROXY: u8 = 2;

/// `rate_limit_ref` 指向 `(rule_id, scope_key)` 的 token bucket（独立 LRU hash map），
/// 不内联 bucket 状态。scope：`per_rule`（rule_id）或 `per_terminal`（(rule_id, terminal_id)）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitRef {
    pub rule_id: u32,
    pub scope_key: u32,
}

#[cfg(test)]
mod tests {
    use std::mem::size_of;

    use super::*;

    #[test]
    fn per_flow_decision_entry_has_all_fields_without_strings() {
        assert_eq!(PER_FLOW_DECISION_ENTRY_FIELDS.len(), 8);
        assert_eq!(size_of::<PerFlowDecisionEntry>(), 32);
    }

    #[test]
    fn rate_limit_ref_points_to_rule_scope_bucket_not_inline_state() {
        let reference = RateLimitRef { rule_id: 7, scope_key: 3 };
        assert_eq!(reference.rule_id, 7);
        assert_eq!(size_of::<RateLimitRef>(), 8);
        assert_eq!(size_of::<PerFlowDecisionEntry>(), 32);
    }
}
