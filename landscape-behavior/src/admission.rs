use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdmissionMethod {
    Portal,
    Dot1x,
    Sms,
    App,
    GuestQr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmissionRule {
    pub id: String,
    pub method: AdmissionMethod,
    pub enabled: bool,
    pub allow_macs: Vec<String>,
    pub block_macs: Vec<String>,
    pub third_party: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionDecision {
    Allow,
    Deny,
    RequiresAuth,
}

pub fn normalize_mac(mac: &str) -> String {
    mac.trim().to_ascii_lowercase().replace('-', ":")
}

/// 准入适配：先看黑白名单，其次按准入方式返回需认证 / 放行。
/// 只在独立适配层判断，不修改既有认证体系。
pub fn evaluate_admission(rule: &AdmissionRule, mac: &str) -> AdmissionDecision {
    if !rule.enabled {
        return AdmissionDecision::Allow;
    }
    let mac = normalize_mac(mac);
    if rule.block_macs.iter().any(|m| normalize_mac(m) == mac) {
        return AdmissionDecision::Deny;
    }
    if rule.allow_macs.iter().any(|m| normalize_mac(m) == mac) {
        return AdmissionDecision::Allow;
    }
    if rule.third_party.is_some() {
        return AdmissionDecision::RequiresAuth;
    }
    match rule.method {
        AdmissionMethod::Portal
        | AdmissionMethod::Dot1x
        | AdmissionMethod::Sms
        | AdmissionMethod::App
        | AdmissionMethod::GuestQr => AdmissionDecision::RequiresAuth,
    }
}

/// 人类 gate：B6.1 准入控制改动需人类明确批准（spec 必须交人工的停止条件）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanGateRecord {
    pub approved: bool,
    pub reason: String,
}

pub fn gate_allows_work(record: &HumanGateRecord) -> bool {
    record.approved
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(method: AdmissionMethod) -> AdmissionRule {
        AdmissionRule {
            id: "r1".into(),
            method,
            enabled: true,
            allow_macs: vec![],
            block_macs: vec![],
            third_party: None,
        }
    }

    #[test]
    fn all_admission_methods_require_auth_and_blacklist_denies() {
        for method in [
            AdmissionMethod::Portal,
            AdmissionMethod::Dot1x,
            AdmissionMethod::Sms,
            AdmissionMethod::App,
            AdmissionMethod::GuestQr,
        ] {
            let mut r = rule(method);
            assert_eq!(
                evaluate_admission(&r, "aa:bb:cc:dd:ee:ff"),
                AdmissionDecision::RequiresAuth
            );
            r.block_macs.push("AA-BB-CC-DD-EE-FF".into());
            assert_eq!(evaluate_admission(&r, "aa:bb:cc:dd:ee:ff"), AdmissionDecision::Deny);
            r.allow_macs.push("aa:bb:cc:dd:ee:ff".into());
            assert_eq!(evaluate_admission(&r, "aa:bb:cc:dd:ee:ff"), AdmissionDecision::Deny);
        }
    }

    #[test]
    fn whitelist_allows_and_third_party_requires_auth() {
        let mut r = rule(AdmissionMethod::Portal);
        r.allow_macs.push("aa:bb:cc:dd:ee:ff".into());
        assert_eq!(evaluate_admission(&r, "AA-BB-CC-DD-EE-FF"), AdmissionDecision::Allow);
        let mut third = rule(AdmissionMethod::App);
        third.third_party = Some("third-party-adapter-1".into());
        assert_eq!(
            evaluate_admission(&third, "11:22:33:44:55:66"),
            AdmissionDecision::RequiresAuth
        );
    }

    #[test]
    fn disabled_rule_is_allow_and_gate_record_controls_work() {
        let mut r = rule(AdmissionMethod::Portal);
        r.enabled = false;
        assert_eq!(evaluate_admission(&r, "x"), AdmissionDecision::Allow);
        assert!(gate_allows_work(&HumanGateRecord { approved: true, reason: "human gate".into() }));
        assert!(!gate_allows_work(&HumanGateRecord { approved: false, reason: "pending".into() }));
    }
}
