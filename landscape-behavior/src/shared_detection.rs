use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharedKind {
    NatMultiUser,
    PrivateRouter,
    Byod,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedObservation {
    pub ip: String,
    pub ipid_values: Vec<u16>,
    pub user_agents: Vec<String>,
    pub tls_fingerprints: Vec<String>,
    pub distinct_device_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFinding {
    pub ip: String,
    pub kind: SharedKind,
    pub confidence: String,
}

/// IPID 同端口推测：短时间内 IPID 出现多个不同窗口或跳动即有多用户迹象。
pub fn ipid_suggests_multiple_users(values: &[u16]) -> bool {
    if values.len() < 3 {
        return false;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    // 同一 host 的 IPID 应当连续；离散跳变说明多个主机复用同一 IP。
    sorted.len() >= 3 && sorted.windows(2).any(|w| w[1].saturating_sub(w[0]) > 1)
}

/// 7 层特征：User-Agent 或 TLS 指纹多样。
pub fn l7_suggests_multiple_users(user_agents: &[String], tls_fingerprints: &[String]) -> bool {
    let ua: std::collections::BTreeSet<&String> = user_agents.iter().collect();
    let tls: std::collections::BTreeSet<&String> = tls_fingerprints.iter().collect();
    ua.len() >= 2 || tls.len() >= 2
}

/// IPID 与 7 层特征交叉验证后才判 NAT 后多用户（单信号不判）。
pub fn detect_shared(observation: &SharedObservation) -> Option<SharedFinding> {
    let ipid = ipid_suggests_multiple_users(&observation.ipid_values);
    let l7 = l7_suggests_multiple_users(&observation.user_agents, &observation.tls_fingerprints);
    if ipid && l7 {
        return Some(SharedFinding {
            ip: observation.ip.clone(),
            kind: SharedKind::NatMultiUser,
            confidence: "cross_validated".into(),
        });
    }
    if observation.distinct_device_count > 1 && l7 {
        let kind = if observation.distinct_device_count >= 3 {
            SharedKind::PrivateRouter
        } else {
            SharedKind::Byod
        };
        return Some(SharedFinding {
            ip: observation.ip.clone(),
            kind,
            confidence: "l7".into(),
        });
    }
    None
}

/// 检测与阻断分离：检测只置 shared_flag（终端视图），不在转发路径做判定 / 阻断。
pub fn apply_shared_flag(existing: bool, finding: Option<&SharedFinding>) -> bool {
    if finding.is_some() { true } else { existing }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nat_multi_user_requires_ipid_and_l7_cross_validation() {
        let obs = SharedObservation {
            ip: "192.168.1.20".into(),
            ipid_values: vec![1, 5, 9, 20],
            user_agents: vec!["UA-a".into(), "UA-b".into()],
            tls_fingerprints: vec![],
            distinct_device_count: 0,
        };
        let finding = detect_shared(&obs).unwrap();
        assert_eq!(finding.kind, SharedKind::NatMultiUser);
        assert_eq!(finding.confidence, "cross_validated");
        // 单项不判
        assert!(
            detect_shared(&SharedObservation {
                user_agents: vec![],
                ipid_values: obs.ipid_values.clone(),
                ..obs.clone()
            })
            .is_none()
        );
        assert!(detect_shared(&SharedObservation { ipid_values: vec![1, 2, 3], ..obs }).is_none());
    }

    #[test]
    fn private_router_and_byod_are_covered() {
        let mut obs = SharedObservation {
            ip: "192.168.1.30".into(),
            ipid_values: vec![],
            user_agents: vec!["a".into(), "b".into()],
            tls_fingerprints: vec![],
            distinct_device_count: 2,
        };
        assert_eq!(detect_shared(&obs).unwrap().kind, SharedKind::Byod);
        obs.distinct_device_count = 3;
        assert_eq!(detect_shared(&obs).unwrap().kind, SharedKind::PrivateRouter);
    }

    #[test]
    fn detection_is_flag_only_and_not_blocking() {
        let finding = SharedFinding {
            ip: "x".into(),
            kind: SharedKind::NatMultiUser,
            confidence: "c".into(),
        };
        assert!(apply_shared_flag(false, Some(&finding)));
        assert!(!apply_shared_flag(false, None));
        assert!(apply_shared_flag(true, None));
    }
}
