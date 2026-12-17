use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolKind {
    Ftp,
    HttpPost,
    HttpSearch,
    HttpBrowse,
    Dns,
    Telnet,
    Snmp,
    MailSend,
    MailRecv,
}

pub const ALL_AUDITED_PROTOCOLS: [ProtocolKind; 9] = [
    ProtocolKind::Ftp,
    ProtocolKind::HttpPost,
    ProtocolKind::HttpSearch,
    ProtocolKind::HttpBrowse,
    ProtocolKind::Dns,
    ProtocolKind::Telnet,
    ProtocolKind::Snmp,
    ProtocolKind::MailSend,
    ProtocolKind::MailRecv,
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolAuditPolicy {
    pub audited: Vec<ProtocolKind>,
    pub blocked: Vec<ProtocolKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolControlAction {
    AllowAudit,
    BlockAudit,
    AllowOnly,
}

/// 协议级审计与控制联动：命中 blocked → BlockAudit；audited → AllowAudit；否则 AllowOnly。
pub fn evaluate_protocol(
    policy: &ProtocolAuditPolicy,
    kind: ProtocolKind,
) -> ProtocolControlAction {
    if policy.blocked.contains(&kind) {
        ProtocolControlAction::BlockAudit
    } else if policy.audited.contains(&kind) {
        ProtocolControlAction::AllowAudit
    } else {
        ProtocolControlAction::AllowOnly
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAddressFilter {
    pub allow_domains: Vec<String>,
    pub block_domains: Vec<String>,
}

pub fn mail_address_allowed(filter: &MailAddressFilter, address: &str) -> bool {
    let domain = address.rsplit('@').next().unwrap_or("").to_ascii_lowercase();
    if filter.block_domains.iter().any(|d| domain == d.to_ascii_lowercase()) {
        return false;
    }
    filter.allow_domains.is_empty()
        || filter.allow_domains.iter().any(|d| domain == d.to_ascii_lowercase())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtpRateLimit {
    pub max_per_minute: u32,
    pub count: u32,
}

impl SmtpRateLimit {
    pub fn allow_send(&mut self) -> bool {
        if self.count >= self.max_per_minute {
            return false;
        }
        self.count += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_ftp_http_search_dns_telnet_snmp_mail_protocols() {
        for kind in ALL_AUDITED_PROTOCOLS {
            let policy = ProtocolAuditPolicy { audited: vec![kind], blocked: vec![] };
            assert_eq!(evaluate_protocol(&policy, kind), ProtocolControlAction::AllowAudit);
        }
    }

    #[test]
    fn protocol_audit_control_linkage_blocks_and_audits() {
        let policy = ProtocolAuditPolicy {
            audited: vec![ProtocolKind::HttpPost, ProtocolKind::Dns],
            blocked: vec![ProtocolKind::HttpPost],
        };
        assert_eq!(
            evaluate_protocol(&policy, ProtocolKind::HttpPost),
            ProtocolControlAction::BlockAudit
        );
        assert_eq!(
            evaluate_protocol(&policy, ProtocolKind::Dns),
            ProtocolControlAction::AllowAudit
        );
        assert_eq!(
            evaluate_protocol(&policy, ProtocolKind::Snmp),
            ProtocolControlAction::AllowOnly
        );
    }

    #[test]
    fn mail_address_filter_and_smtp_rate_limit() {
        let filter = MailAddressFilter {
            allow_domains: vec![],
            block_domains: vec!["bad.com".into()],
        };
        assert!(!mail_address_allowed(&filter, "a@bad.com"));
        assert!(mail_address_allowed(&filter, "two@example.com"));
        let filter = MailAddressFilter {
            allow_domains: vec!["good.com".into()],
            block_domains: vec![],
        };
        assert!(mail_address_allowed(&filter, "b@good.com"));
        assert!(!mail_address_allowed(&filter, "c@other.com"));

        let mut rate = SmtpRateLimit { max_per_minute: 2, count: 0 };
        assert!(rate.allow_send());
        assert!(rate.allow_send());
        assert!(!rate.allow_send());
    }
}
