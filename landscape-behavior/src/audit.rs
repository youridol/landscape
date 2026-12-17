use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::decision_compile::EnforcementPoint;

pub const ALLOW_WINDOW_MS: u64 = 5 * 60 * 1000;
pub const HOUR_MS: u64 = 60 * 60 * 1000;
pub const AUDIT_BATCH_SIZE: usize = 200;
pub const AUDIT_BATCH_MIN: usize = 100;
pub const AUDIT_BATCH_MAX: usize = 500;
pub const AUDIT_DB_FILENAME: &str = "behavior_audit.sqlite";
pub const AUDIT_DB_JOURNAL_MODE: &str = "wal";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AuditEventKind {
    RuleHit,
    FlowRecord,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuditEvent {
    pub event_type: AuditEventKind,
    pub terminal_id: String,
    pub app: Option<String>,
    pub action: Option<String>,
    pub url: Option<String>,
    pub domain: Option<String>,
    pub file_type: Option<String>,
    pub keyword: Option<String>,
    pub timestamp_ms: f64,
    pub uplink_bytes: u64,
    pub downlink_bytes: u64,
    pub policy: Option<String>,
    pub rule_id: Option<String>,
    pub flow_id: Option<u64>,
    pub raw_extra: Option<String>,
    pub first_packet_egressed: bool,
    pub enforcement_point: EnforcementPoint,
}

/// 只对命中显式行为规则的 flow 产生 `rule_hit`；未命中默认放行的 flow 不产生。
pub fn should_emit_rule_hit(explicit_rule_hit: bool) -> bool {
    explicit_rule_hit
}

/// 小时聚合表：`(rule_id, bucket_hour)` 维度的 `hit_count` / `bytes`。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HourlyAggregate {
    pub rule_id: u64,
    pub bucket_hour: u64,
    pub hit_count: u64,
    pub bytes: u64,
}

/// allow 审计：首次命中 + 5min 窗口聚合。同一 `(flow_id, rule_id, 5min 窗口)`
/// 只有第一次写明细，后续只更新小时聚合表 `hit_count` / `bytes`，不再写明细。
#[derive(Debug, Clone, Default)]
pub struct AllowWindowAggregator {
    first_hits: BTreeSet<(u64, u64, u64)>,
    hourly: BTreeMap<(u64, u64), HourlyAggregate>,
}

impl AllowWindowAggregator {
    pub fn new() -> Self {
        Self::default()
    }

    /// 返回是否要写一条 `rule_hit` 明细（首次命中 true，同窗口后续 false）。
    pub fn record_allow(&mut self, flow_id: u64, rule_id: u64, ts_ms: u64, bytes: u64) -> bool {
        let window = ts_ms / ALLOW_WINDOW_MS;
        let bucket_hour = ts_ms / HOUR_MS;
        let row = self.hourly.entry((rule_id, bucket_hour)).or_insert(HourlyAggregate {
            rule_id,
            bucket_hour,
            hit_count: 0,
            bytes: 0,
        });
        row.hit_count += 1;
        row.bytes = row.bytes.saturating_add(bytes);

        self.first_hits.insert((flow_id, rule_id, window))
    }

    pub fn hourly(&self, rule_id: u64, bucket_hour: u64) -> Option<&HourlyAggregate> {
        self.hourly.get(&(rule_id, bucket_hour))
    }

    pub fn hourly_rows(&self) -> impl Iterator<Item = &HourlyAggregate> {
        self.hourly.values()
    }
}

/// 批量写入：100–500 条/批，不逐条事务。
pub fn audit_batches<T>(events: &[T]) -> Vec<&[T]> {
    if events.is_empty() {
        return Vec::new();
    }
    events.chunks(AUDIT_BATCH_SIZE).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: AuditEventKind) -> AuditEvent {
        AuditEvent {
            event_type: kind,
            terminal_id: "aa:bb:cc:dd:ee:ff".into(),
            app: Some("video".into()),
            action: Some("block".into()),
            url: Some("https://example.com".into()),
            domain: Some("example.com".into()),
            file_type: None,
            keyword: None,
            timestamp_ms: 1.0,
            uplink_bytes: 10,
            downlink_bytes: 20,
            policy: Some("acl_l7".into()),
            rule_id: Some("1".into()),
            flow_id: Some(3),
            raw_extra: Some("{}".into()),
            first_packet_egressed: true,
            enforcement_point: EnforcementPoint::PostClassification,
        }
    }

    #[test]
    fn audit_event_has_structured_fields_and_distinguishes_rule_hit_flow_record() {
        let hit = event(AuditEventKind::RuleHit);
        assert_eq!(hit.terminal_id, "aa:bb:cc:dd:ee:ff");
        assert_eq!(hit.action.as_deref(), Some("block"));
        assert_eq!(hit.url.as_deref(), Some("https://example.com"));
        assert_eq!(hit.flow_id, Some(3));
        assert_eq!(hit.raw_extra.as_deref(), Some("{}"));
        assert_ne!(AuditEventKind::RuleHit, AuditEventKind::FlowRecord);
        assert!(should_emit_rule_hit(true));
        assert!(!should_emit_rule_hit(false));
    }

    #[test]
    fn allow_first_hit_writes_detail_then_same_window_only_updates_hourly_aggregate() {
        let mut agg = AllowWindowAggregator::new();
        assert!(agg.record_allow(3, 7, 0, 100));
        assert!(!agg.record_allow(3, 7, 100, 50));
        assert!(!agg.record_allow(3, 7, 299_999, 25));
        let row = agg.hourly(7, 0).unwrap();
        assert_eq!(row.hit_count, 3);
        assert_eq!(row.bytes, 175);
        assert!(agg.record_allow(3, 7, 300_000, 1));
    }

    #[test]
    fn hourly_aggregate_is_keyed_by_rule_id_and_bucket_hour() {
        let mut agg = AllowWindowAggregator::new();
        agg.record_allow(1, 7, 3_600_000, 10);
        agg.record_allow(1, 7, 7_199_999, 10);
        agg.record_allow(2, 8, 3_600_000, 5);
        assert_eq!(agg.hourly(7, 1).unwrap().hit_count, 2);
        assert_eq!(agg.hourly(7, 1).unwrap().bytes, 20);
        assert_eq!(agg.hourly(8, 1).unwrap().hit_count, 1);
        assert_eq!(agg.hourly_rows().count(), 2);
    }

    #[test]
    fn audit_writes_are_batched_not_per_row() {
        let events: Vec<u32> = (0..450).collect();
        let batches = audit_batches(&events);
        assert_eq!(batches.iter().map(|b| b.len()).collect::<Vec<_>>(), vec![200, 200, 50]);
        assert!(AUDIT_BATCH_SIZE >= AUDIT_BATCH_MIN && AUDIT_BATCH_SIZE <= AUDIT_BATCH_MAX);
        assert_eq!(AUDIT_DB_FILENAME, "behavior_audit.sqlite");
        assert_eq!(AUDIT_DB_JOURNAL_MODE, "wal");
    }
}
