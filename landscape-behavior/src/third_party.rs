use serde::{Deserialize, Serialize};

use crate::audit::AuditEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Netflow,
    Avc,
    LogPlatform,
    Webhook,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSink {
    pub name: String,
    pub format: ExportFormat,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportRecord {
    pub sink: String,
    pub format: ExportFormat,
    pub payload: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetflowRecord {
    pub flow_id: Option<u64>,
    pub bytes: u64,
    pub timestamp_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvcRecord {
    pub app: String,
    pub action: String,
    pub flow_id: Option<u64>,
}

pub fn to_netflow(event: &AuditEvent) -> NetflowRecord {
    NetflowRecord {
        flow_id: event.flow_id,
        bytes: event.uplink_bytes + event.downlink_bytes,
        timestamp_ms: event.timestamp_ms,
    }
}

pub fn to_avc(event: &AuditEvent) -> AvcRecord {
    AvcRecord {
        app: event.app.clone().unwrap_or_default(),
        action: event.action.clone().unwrap_or_default(),
        flow_id: event.flow_id,
    }
}

/// 审计事件多出口：向所有 enabled sink 各产出一条导出记录。
pub fn export_event(event: &AuditEvent, sinks: &[ExportSink]) -> Vec<ExportRecord> {
    let json = serde_json::to_string(event).unwrap_or_default();
    sinks
        .iter()
        .filter(|sink| sink.enabled)
        .map(|sink| {
            let payload = match sink.format {
                ExportFormat::Netflow => {
                    let record = to_netflow(event);
                    serde_json::to_string(&record).unwrap_or_default()
                }
                ExportFormat::Avc => {
                    let record = to_avc(event);
                    serde_json::to_string(&record).unwrap_or_default()
                }
                ExportFormat::LogPlatform | ExportFormat::Webhook => json.clone(),
            };
            ExportRecord {
                sink: sink.name.clone(),
                format: sink.format,
                payload,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::AuditEventKind;
    use crate::decision_compile::EnforcementPoint;

    fn event() -> AuditEvent {
        AuditEvent {
            event_type: AuditEventKind::RuleHit,
            terminal_id: "mac".into(),
            app: Some("video".into()),
            action: Some("block".into()),
            url: None,
            domain: Some("example.com".into()),
            file_type: None,
            keyword: None,
            timestamp_ms: 5.0,
            uplink_bytes: 10,
            downlink_bytes: 20,
            policy: None,
            rule_id: Some("1".into()),
            flow_id: Some(3),
            raw_extra: None,
            first_packet_egressed: false,
            enforcement_point: EnforcementPoint::PostClassification,
        }
    }

    #[test]
    fn multiple_enabled_sinks_all_export_the_event() {
        let sinks = vec![
            ExportSink {
                name: "nf".into(),
                format: ExportFormat::Netflow,
                enabled: true,
            },
            ExportSink {
                name: "avc".into(),
                format: ExportFormat::Avc,
                enabled: true,
            },
            ExportSink {
                name: "off".into(),
                format: ExportFormat::Webhook,
                enabled: false,
            },
        ];
        let records = export_event(&event(), &sinks);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].format, ExportFormat::Netflow);
        assert!(records[0].payload.contains("\"bytes\":30"));
        assert_eq!(records[1].format, ExportFormat::Avc);
        assert!(records[1].payload.contains("video"));
    }

    #[test]
    fn netflow_avc_adapters_convert_fields() {
        let e = event();
        let nf = to_netflow(&e);
        assert_eq!(nf.bytes, 30);
        assert_eq!(nf.flow_id, Some(3));
        let avc = to_avc(&e);
        assert_eq!(avc.app, "video");
        assert_eq!(avc.action, "block");
    }
}
