//! eBPF `behavior_hit_counter` → `AuditEvent(rule_hit)` 的周期 drain。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use landscape_common::behavior::{AuditEvent, AuditEventKind, EnforcementPoint};

use crate::LandscapeApp;

const DRAIN_INTERVAL_SECS: u64 = 30;

fn seen() -> &'static Mutex<HashMap<u32, u64>> {
    static SEEN: OnceLock<Mutex<HashMap<u32, u64>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 把一个 rule 的计数增量变成一条 `rule_hit` 审计明细。
pub fn build_rule_hit_event(rule_id: u32, delta: u64, now_ms: f64) -> AuditEvent {
    AuditEvent {
        event_type: AuditEventKind::RuleHit,
        terminal_id: String::new(),
        app: None,
        action: Some("block".into()),
        url: None,
        domain: None,
        file_type: None,
        keyword: None,
        timestamp_ms: now_ms,
        uplink_bytes: delta,
        downlink_bytes: 0,
        policy: Some("acl_l7".into()),
        rule_id: Some(rule_id.to_string()),
        flow_id: None,
        raw_extra: None,
        first_packet_egressed: false,
        enforcement_point: EnforcementPoint::default(),
    }
}

/// 读 per-CPU 命中计数，和上次相比取增量 → 写 `behavior_audit.sqlite`。
pub async fn drain_once(app: &LandscapeApp) -> Result<usize, String> {
    let counters = landscape_ebpf::maps::behavior_hit::read_behavior_hit_counters(
        &app.ebpf_paths.behavior_hit_counter,
    )?;
    let now_ms = landscape_common::utils::time::get_f64_timestamp();
    let mut events = Vec::new();
    {
        let mut guard = seen().lock().unwrap();
        for (rule_id, total) in counters {
            let prev = guard.get(&rule_id).copied().unwrap_or(0);
            if total > prev {
                events.push(build_rule_hit_event(rule_id, total - prev, now_ms));
                guard.insert(rule_id, total);
            }
        }
    }
    if events.is_empty() {
        return Ok(0);
    }
    let n = events.len();
    crate::behavior::audit_store::insert_batch(&events).await.map_err(|e| e.to_string())?;
    Ok(n)
}

/// 每 30s 读一次命中计数并落审计；首个 tick 立即执行。
pub async fn hit_drain_loop(app: LandscapeApp) {
    let mut tick = tokio::time::interval(Duration::from_secs(DRAIN_INTERVAL_SECS));
    loop {
        tick.tick().await;
        match drain_once(&app).await {
            Ok(n) if n > 0 => tracing::info!(n, "behavior hit drain wrote rule_hit events"),
            Ok(_) => {}
            Err(err) => tracing::warn!(error = %err, "behavior hit drain failed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_rule_hit_event_carries_rule_id_and_delta() {
        let ev = build_rule_hit_event(42, 7, 1000.0);
        assert_eq!(ev.event_type, AuditEventKind::RuleHit);
        assert_eq!(ev.rule_id.as_deref(), Some("42"));
        assert_eq!(ev.uplink_bytes, 7);
        assert_eq!(ev.action.as_deref(), Some("block"));
        assert_eq!(ev.policy.as_deref(), Some("acl_l7"));
        assert_eq!(ev.timestamp_ms, 1000.0);
    }
}
