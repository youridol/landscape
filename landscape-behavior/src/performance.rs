use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerformanceReport {
    pub baseline_p99_us: Option<f64>,
    pub current_p99_us: Option<f64>,
    pub threshold_pct: Option<f64>,
    pub verdict: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PerformanceGateDecision {
    Pass,
    Stop(String),
    NeedsHumanThreshold,
}

/// P99 对比门禁：退化百分比超过人工设定的阈值即停止施工；未设阈值交人工。
pub fn evaluate_p99_gate(
    baseline_p99_us: Option<f64>,
    current_p99_us: Option<f64>,
    threshold_pct: Option<f64>,
) -> PerformanceGateDecision {
    let (Some(baseline), Some(current), Some(threshold)) =
        (baseline_p99_us, current_p99_us, threshold_pct)
    else {
        return PerformanceGateDecision::NeedsHumanThreshold;
    };
    if baseline <= 0.0 {
        return PerformanceGateDecision::NeedsHumanThreshold;
    }
    let delta_pct = (current - baseline) / baseline * 100.0;
    if delta_pct > threshold {
        PerformanceGateDecision::Stop(format!(
            "P99 退化 {delta_pct:.1}% 超过阈值 {threshold}% (baseline {baseline}us -> current {current}us)"
        ))
    } else {
        PerformanceGateDecision::Pass
    }
}

pub fn verdict_text(decision: &PerformanceGateDecision) -> &'static str {
    match decision {
        PerformanceGateDecision::Pass => "pass",
        PerformanceGateDecision::Stop(_) => "stop",
        PerformanceGateDecision::NeedsHumanThreshold => "needs_human_threshold",
    }
}

/// 旧 BPF 程序回滚：保存 previous program id，rollback 后验证 active == previous。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BpfProgramSlot {
    pub active: Option<String>,
    pub previous: Option<String>,
}

impl BpfProgramSlot {
    pub fn activate(&mut self, program_id: &str) {
        self.previous = self.active.replace(program_id.to_string());
    }

    pub fn rollback(&mut self) -> Result<String, String> {
        let Some(prev) = self.previous.clone() else {
            return Err("no previous BPF program to roll back to".into());
        };
        self.active = Some(prev.clone());
        Ok(prev.clone())
    }

    pub fn verify(&self, expected: &str) -> bool {
        self.active.as_deref() == Some(expected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p99_regression_above_human_threshold_stops_construction() {
        assert_eq!(
            evaluate_p99_gate(Some(100.0), Some(105.0), Some(10.0)),
            PerformanceGateDecision::Pass
        );
        assert!(matches!(
            evaluate_p99_gate(Some(100.0), Some(115.0), Some(10.0)),
            PerformanceGateDecision::Stop(_)
        ));
        assert_eq!(
            evaluate_p99_gate(Some(100.0), Some(115.0), None),
            PerformanceGateDecision::NeedsHumanThreshold
        );
        assert_eq!(
            evaluate_p99_gate(None, None, Some(10.0)),
            PerformanceGateDecision::NeedsHumanThreshold
        );
        assert_eq!(verdict_text(&evaluate_p99_gate(Some(100.0), Some(115.0), Some(10.0))), "stop");
    }

    #[test]
    fn abnormal_bpf_program_rolls_back_to_previous_and_verifies() {
        let mut slot = BpfProgramSlot::default();
        slot.activate("old-bpf-id");
        slot.activate("new-bpf-id");
        assert!(slot.verify("new-bpf-id"));
        let restored = slot.rollback().unwrap();
        assert_eq!(restored, "old-bpf-id");
        assert!(slot.verify("old-bpf-id"));
        assert!(!slot.verify("new-bpf-id"));
    }

    #[test]
    fn rollback_without_previous_fails_closed() {
        let mut slot = BpfProgramSlot::default();
        slot.activate("only");
        assert!(slot.rollback().is_err());
    }
}
