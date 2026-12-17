use std::collections::BTreeSet;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DnsThreat {
    C2,
    Dga,
    Compromised,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DnsSecurityAction {
    Allow,
    Audit,
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsSecurityVerdict {
    pub domain: String,
    pub category: Option<String>,
    pub threat: Option<DnsThreat>,
    pub action: DnsSecurityAction,
}

pub fn classify_dns_domain(domain: &str, categories: &[(String, String)]) -> Option<String> {
    let host = domain.trim_end_matches('.').to_ascii_lowercase();
    categories
        .iter()
        .find(|(suffix, _)| host == *suffix || host.ends_with(&format!(".{suffix}")))
        .map(|(_, category)| category.clone())
}

/// 简化的 DGA 判定：单个 label 很长且数字/连字符占比高，或整体长度 >= 30。
pub fn is_dga(domain: &str) -> bool {
    let host = domain.trim_end_matches('.').to_ascii_lowercase();
    let label = host.split('.').next().unwrap_or("");
    let digits = label.chars().filter(|c| c.is_ascii_digit()).count();
    let hyphens = label.chars().filter(|c| *c == '-').count();
    label.len() >= 24 && (digits + hyphens) >= 4 || host.len() >= 30
}

pub fn matches_domain_set(domain: &str, set: &BTreeSet<String>) -> bool {
    let host = domain.trim_end_matches('.').to_ascii_lowercase();
    set.iter().any(|entry| host == *entry || host.ends_with(&format!(".{entry}")))
}

#[derive(Debug, Clone, Default)]
pub struct DnsSecurityEngine {
    pub categories: Vec<(String, String)>,
    pub malicious_domains: BTreeSet<String>,
    pub compromised_sites: BTreeSet<String>,
    pub safe_search: bool,
    pub sinkhole_ip: Option<Ipv4Addr>,
}

impl DnsSecurityEngine {
    /// 旁路评估：只返回判定，不修改 DNS 核心。
    pub fn evaluate(&self, domain: &str) -> DnsSecurityVerdict {
        let category = classify_dns_domain(domain, &self.categories);
        let threat = if matches_domain_set(domain, &self.malicious_domains) {
            Some(DnsThreat::C2)
        } else if matches_domain_set(domain, &self.compromised_sites) {
            Some(DnsThreat::Compromised)
        } else if is_dga(domain) {
            Some(DnsThreat::Dga)
        } else {
            None
        };
        let action = if threat.is_some() {
            DnsSecurityAction::Block
        } else if self.safe_search && self.sinkhole_ip.is_some() {
            DnsSecurityAction::Audit
        } else {
            DnsSecurityAction::Allow
        };
        DnsSecurityVerdict {
            domain: domain.to_string(),
            category,
            threat,
            action,
        }
    }

    pub fn sinkhole_answer(&self, domain: &str) -> Option<Ipv4Addr> {
        if self.sinkhole_ip.is_some() && matches_domain_set(domain, &self.malicious_domains) {
            self.sinkhole_ip
        } else {
            None
        }
    }
}

/// DNS 事务辅助分类：把 DNS 答案作为额外证据（不阻断、只记）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsTransactionHint {
    pub domain: String,
    pub resolved_category: Option<String>,
    pub should_audit: bool,
}

pub fn classify_from_dns_transaction(
    domain: &str,
    categories: &[(String, String)],
) -> DnsTransactionHint {
    let category = classify_dns_domain(domain, categories);
    DnsTransactionHint {
        domain: domain.to_string(),
        should_audit: true,
        resolved_category: category,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dns_classification_and_malicious_domain_list() {
        let categories = vec![("gambling.example".to_string(), "gambling".to_string())];
        assert_eq!(
            classify_dns_domain("a.gambling.example", &categories),
            Some("gambling".to_string())
        );
        let set: BTreeSet<String> = ["bad.example".to_string()].into_iter().collect();
        assert!(matches_domain_set("x.bad.example", &set));
        assert!(!matches_domain_set("good.example", &set));
    }

    #[test]
    fn dga_detection_and_normal_domain() {
        assert!(is_dga("abcdef1234ghi567jkl890mno.example"));
        assert!(!is_dga("www.example.com"));
    }

    #[test]
    fn safe_search_and_sinkhole_are_bypass_signals() {
        let engine = DnsSecurityEngine {
            malicious_domains: ["c2.example".to_string()].into_iter().collect(),
            safe_search: true,
            sinkhole_ip: Some(Ipv4Addr::new(10, 0, 0, 1)),
            ..Default::default()
        };
        let verdict = engine.evaluate("c2.example");
        assert_eq!(verdict.threat, Some(DnsThreat::C2));
        assert_eq!(verdict.action, DnsSecurityAction::Block);
        assert_eq!(engine.sinkhole_answer("c2.example"), Some(Ipv4Addr::new(10, 0, 0, 1)));
        assert_eq!(engine.evaluate("good.example").action, DnsSecurityAction::Audit);
    }

    #[test]
    fn dns_transaction_hint_returns_category_and_audit_signal() {
        let hint = classify_from_dns_transaction(
            "x.gambling.example",
            &[("gambling.example".to_string(), "gambling".to_string())],
        );
        assert_eq!(hint.resolved_category, Some("gambling".to_string()));
        assert!(hint.should_audit);
    }
}
