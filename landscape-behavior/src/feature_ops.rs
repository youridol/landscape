use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolPack {
    pub version: String,
    pub signatures: Vec<IotSignature>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IotSignature {
    pub protocol_id: String,
    pub name: String,
    pub protocol: IotProtocol,
    pub pattern: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IotProtocol {
    Camera,
    Modbus,
    S7,
    Profinet,
    Opc,
}

pub fn validate_pack(pack: &ProtocolPack) -> Result<(), String> {
    if pack.version.trim().is_empty() {
        return Err("protocol pack version is empty".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for sig in &pack.signatures {
        if sig.protocol_id.trim().is_empty() {
            return Err("signature protocol_id is empty".into());
        }
        if !seen.insert(sig.protocol_id.clone()) {
            return Err(format!("duplicate protocol_id {}", sig.protocol_id));
        }
    }
    Ok(())
}

/// Protocol Pack / 特征库热升级：staging -> 验证 -> 原子切换 active；失败保留旧版并回滚。
#[derive(Debug, Clone)]
pub struct ProtocolPackManager {
    active: ProtocolPack,
    previous: Option<ProtocolPack>,
}

impl ProtocolPackManager {
    pub fn new(active: ProtocolPack) -> Self {
        Self { active, previous: None }
    }

    pub fn active(&self) -> &ProtocolPack {
        &self.active
    }

    pub fn active_version(&self) -> &str {
        &self.active.version
    }

    /// 热升级不重启：验证通过则切换 active，旧版本留在 previous 供回滚。
    pub fn hot_upgrade(&mut self, next: ProtocolPack) -> Result<(), String> {
        validate_pack(&next)?;
        let old = std::mem::replace(&mut self.active, next);
        self.previous = Some(old);
        Ok(())
    }

    pub fn rollback(&mut self) -> bool {
        if let Some(old) = self.previous.take() {
            self.active = old;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecognitionMetrics {
    pub total: u64,
    pub recognized: u64,
}

impl RecognitionMetrics {
    pub fn rate(&self) -> f64 {
        if self.total == 0 { 0.0 } else { self.recognized as f64 / self.total as f64 }
    }
}

pub fn recognition_rate_decayed(
    previous: RecognitionMetrics,
    current: RecognitionMetrics,
    threshold: f64,
) -> bool {
    previous.rate() - current.rate() > threshold
}

pub fn builtin_iot_signatures() -> Vec<IotSignature> {
    vec![
        IotSignature {
            protocol_id: "iot.camera".into(),
            name: "摄像头".into(),
            protocol: IotProtocol::Camera,
            pattern: b"RTSP/1.0".to_vec(),
        },
        IotSignature {
            protocol_id: "iot.modbus".into(),
            name: "Modbus".into(),
            protocol: IotProtocol::Modbus,
            pattern: b"\x00\x01\x00\x00".to_vec(),
        },
        IotSignature {
            protocol_id: "iot.s7".into(),
            name: "S7".into(),
            protocol: IotProtocol::S7,
            pattern: b"S7comm".to_vec(),
        },
        IotSignature {
            protocol_id: "iot.profinet".into(),
            name: "Profinet".into(),
            protocol: IotProtocol::Profinet,
            pattern: b"PROFINET".to_vec(),
        },
        IotSignature {
            protocol_id: "iot.opc".into(),
            name: "OPC".into(),
            protocol: IotProtocol::Opc,
            pattern: b"opc.tcp".to_vec(),
        },
    ]
}

pub fn classify_iot<'a>(
    payload: &[u8],
    signatures: &'a [IotSignature],
) -> Option<&'a IotSignature> {
    signatures.iter().find(|sig| {
        !sig.pattern.is_empty()
            && payload.windows(sig.pattern.len()).any(|w| w == sig.pattern.as_slice())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(version: &str, id: &str) -> ProtocolPack {
        ProtocolPack {
            version: version.into(),
            signatures: vec![IotSignature {
                protocol_id: id.into(),
                name: "摄像头".into(),
                protocol: IotProtocol::Camera,
                pattern: b"RTSP".to_vec(),
            }],
        }
    }

    #[test]
    fn protocol_pack_hot_upgrade_switches_and_rolls_back_without_restart() {
        let mut mgr = ProtocolPackManager::new(pack("v1", "iot.camera"));
        assert_eq!(mgr.active_version(), "v1");
        mgr.hot_upgrade(pack("v2", "iot.camera")).unwrap();
        assert_eq!(mgr.active_version(), "v2");
        assert!(mgr.rollback());
        assert_eq!(mgr.active_version(), "v1");
        assert!(!mgr.rollback());
    }

    #[test]
    fn invalid_pack_is_rejected_and_old_version_kept() {
        let mut mgr = ProtocolPackManager::new(pack("v1", "iot.camera"));
        let bad = ProtocolPack {
            version: "v2".into(),
            signatures: vec![
                IotSignature {
                    protocol_id: "x".into(),
                    name: "a".into(),
                    protocol: IotProtocol::Camera,
                    pattern: vec![],
                },
                IotSignature {
                    protocol_id: "x".into(),
                    name: "b".into(),
                    protocol: IotProtocol::Camera,
                    pattern: vec![],
                },
            ],
        };
        assert!(mgr.hot_upgrade(bad).is_err());
        assert_eq!(mgr.active_version(), "v1");
    }

    #[test]
    fn recognition_rate_decay_is_measured() {
        let before = RecognitionMetrics { total: 100, recognized: 80 };
        let after = RecognitionMetrics { total: 100, recognized: 70 };
        assert!(recognition_rate_decayed(before, after, 0.05));
        assert!(!recognition_rate_decayed(before, after, 0.2));
        assert_eq!(before.rate(), 0.8);
    }

    #[test]
    fn iot_industrial_signature_classification_feeds_protocol_tree() {
        let sigs = builtin_iot_signatures();
        assert_eq!(classify_iot(b"xxRTSP/1.0yy", &sigs).unwrap().protocol_id, "iot.camera");
        assert_eq!(
            classify_iot(b"\x00\x01\x00\x00data", &sigs).unwrap().protocol,
            IotProtocol::Modbus
        );
        assert_eq!(classify_iot(b"S7comm", &sigs).unwrap().protocol, IotProtocol::S7);
        assert_eq!(classify_iot(b"PROFINET", &sigs).unwrap().protocol, IotProtocol::Profinet);
        assert_eq!(classify_iot(b"opc.tcp", &sigs).unwrap().protocol, IotProtocol::Opc);
        assert!(classify_iot(b"nothing", &sigs).is_none());
        assert!(sigs.iter().all(|s| s.protocol_id.starts_with("iot.")));
    }
}
