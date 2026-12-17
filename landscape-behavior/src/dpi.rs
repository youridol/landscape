use serde::{Deserialize, Serialize};

use crate::audit::{AuditEvent, AuditEventKind};
use crate::decision::{CLASSIFICATION_CLASSIFIED, PerFlowDecisionEntry};
use crate::decision_compile::EnforcementPoint;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DpiMethod {
    Signature,
    Association,
    Behavior,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpiSignature {
    pub protocol_id: u32,
    pub app_name: String,
    pub pattern: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DpiClassification {
    pub protocol_id: u32,
    pub app_name: String,
    pub method: DpiMethod,
    pub confidence: f32,
}

#[derive(Debug, Clone, Default)]
pub struct DpiObservation {
    pub payload: Vec<u8>,
    pub domain: Option<String>,
    pub packet_sizes: Vec<usize>,
    pub protocol_hint: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BehaviorProfile {
    pub protocol_id: u32,
    pub app_name: String,
    pub min_packet_size: usize,
    pub max_packet_size: usize,
    pub min_packets: usize,
}

#[derive(Debug, Clone, Default)]
pub struct DpiEngine {
    pub signatures: Vec<DpiSignature>,
    pub associations: Vec<(String, u32, String)>,
    pub behavior_profiles: Vec<BehaviorProfile>,
}

impl DpiEngine {
    /// L4–L7 用户态异步分类：只看 payload/domain/包长特征，不接收端口，不依赖端口。
    pub fn classify(&self, observation: &DpiObservation) -> Option<DpiClassification> {
        if let Some(sig) = self.signatures.iter().find(|sig| {
            !sig.pattern.is_empty()
                && observation
                    .payload
                    .windows(sig.pattern.len())
                    .any(|w| w == sig.pattern.as_slice())
        }) {
            return Some(DpiClassification {
                protocol_id: sig.protocol_id,
                app_name: sig.app_name.clone(),
                method: DpiMethod::Signature,
                confidence: 0.99,
            });
        }

        if let Some(domain) = observation.domain.as_deref()
            && let Some((_, protocol_id, app_name)) =
                self.associations.iter().find(|(suffix, _, _)| domain.ends_with(suffix.as_str()))
        {
            return Some(DpiClassification {
                protocol_id: *protocol_id,
                app_name: app_name.clone(),
                method: DpiMethod::Association,
                confidence: 0.8,
            });
        }

        for profile in &self.behavior_profiles {
            if observation.packet_sizes.len() >= profile.min_packets
                && observation.packet_sizes.iter().all(|size| {
                    *size >= profile.min_packet_size && *size <= profile.max_packet_size
                })
            {
                return Some(DpiClassification {
                    protocol_id: profile.protocol_id,
                    app_name: profile.app_name.clone(),
                    method: DpiMethod::Behavior,
                    confidence: 0.6,
                });
            }
        }
        None
    }
}

/// 命中后更新 flow 决策（protocol_id + classification_status）并记审计事件。
pub fn apply_dpi_hit(
    decision: &mut PerFlowDecisionEntry,
    result: &DpiClassification,
    terminal_id: &str,
    ts_ms: f64,
) -> AuditEvent {
    decision.protocol_id = result.protocol_id;
    decision.classification_status = CLASSIFICATION_CLASSIFIED;
    AuditEvent {
        event_type: AuditEventKind::RuleHit,
        terminal_id: terminal_id.to_string(),
        app: Some(result.app_name.clone()),
        action: None,
        url: None,
        domain: None,
        file_type: None,
        keyword: None,
        timestamp_ms: ts_ms,
        uplink_bytes: 0,
        downlink_bytes: 0,
        policy: None,
        rule_id: None,
        flow_id: None,
        raw_extra: None,
        first_packet_egressed: false,
        enforcement_point: EnforcementPoint::PostClassification,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario_engine() -> DpiEngine {
        DpiEngine {
            signatures: vec![DpiSignature {
                protocol_id: 11,
                app_name: "sni-app".into(),
                pattern: b"HELLO_APP".to_vec(),
            }],
            associations: vec![("video.example".into(), 12, "video-app".into())],
            behavior_profiles: vec![BehaviorProfile {
                protocol_id: 13,
                app_name: "small-packets".into(),
                min_packet_size: 40,
                max_packet_size: 40,
                min_packets: 3,
            }],
        }
    }

    #[test]
    fn classify_signature_association_behavior_without_port() {
        let engine = scenario_engine();
        let by_sig = engine
            .classify(&DpiObservation {
                payload: b"xxHELLO_APPyy".to_vec(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(by_sig.method, DpiMethod::Signature);
        assert_eq!(by_sig.protocol_id, 11);

        let by_assoc = engine
            .classify(&DpiObservation {
                domain: Some("cdn.video.example".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(by_assoc.method, DpiMethod::Association);
        assert_eq!(by_assoc.protocol_id, 12);

        let by_behavior = engine
            .classify(&DpiObservation {
                packet_sizes: vec![40, 40, 40],
                ..Default::default()
            })
            .unwrap();
        assert_eq!(by_behavior.method, DpiMethod::Behavior);
        assert_eq!(by_behavior.protocol_id, 13);
    }

    #[test]
    fn dpi_hit_updates_flow_decision_and_records_audit() {
        let engine = scenario_engine();
        let result = engine
            .classify(&DpiObservation {
                payload: b"HELLO_APP".to_vec(),
                ..Default::default()
            })
            .unwrap();
        let mut decision = PerFlowDecisionEntry::default();
        let audit = apply_dpi_hit(&mut decision, &result, "aa:bb:cc:dd:ee:ff", 42.0);
        assert_eq!(decision.protocol_id, 11);
        assert_eq!(decision.classification_status, CLASSIFICATION_CLASSIFIED);
        assert_eq!(audit.event_type, AuditEventKind::RuleHit);
        assert_eq!(audit.app.as_deref(), Some("sni-app"));
        assert_eq!(audit.terminal_id, "aa:bb:cc:dd:ee:ff");
    }

    #[test]
    fn classifier_returns_none_when_no_rule_matches() {
        assert!(
            scenario_engine()
                .classify(&DpiObservation { payload: b"nomatch".to_vec(), ..Default::default() })
                .is_none()
        );
    }
}
