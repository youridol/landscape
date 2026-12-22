//! 行为规则的 flow 匹配纯函数（用户态决定谁命中哪条 acl_l7 规则）。

use std::net::IpAddr;

use crate::decision_compile::stable_protocol_id;
use crate::policy::MatchSet;
use crate::schedule::{ScheduleWindow, schedule_matches};

/// 一条 flow 的用户态可观察字段（来自 route cache slot，只取匹配所需）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlowDescriptor {
    pub source_ip: String,
    pub destination_ip: String,
    pub protocol_id: Option<u32>,
    pub minute_of_week: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RuleMatchShape<'a> {
    pub protocols: &'a [String],
    pub match_set: &'a MatchSet,
    pub source: &'a str,
    pub destination: &'a str,
    pub schedule: &'a [ScheduleWindow],
    pub valid_until: Option<f64>,
}

fn ip_matches_pattern(ip: IpAddr, pattern: &str) -> bool {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return false;
    }
    if let Some((addr, prefix)) = pattern.split_once('/') {
        let Ok(prefix) = prefix.parse::<u32>() else { return false };
        match (ip, addr.parse::<IpAddr>()) {
            (IpAddr::V4(ip), Ok(IpAddr::V4(net))) => {
                let bits = u32::from(ip);
                let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
                (bits & mask) == (u32::from(net) & mask)
            }
            (IpAddr::V6(ip), Ok(IpAddr::V6(net))) => {
                let bits = u128::from(ip);
                let mask = if prefix == 0 { 0 } else { u128::MAX << (128 - prefix) };
                (bits & mask) == (u128::from(net) & mask)
            }
            _ => false,
        }
    } else {
        pattern.parse::<IpAddr>().map(|p| p == ip).unwrap_or(false)
    }
}

fn ip_in_text_list(ip: &str, text: &str) -> bool {
    let Ok(ip) = ip.parse::<IpAddr>() else { return false };
    text.split(['\n', ',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|p| ip_matches_pattern(ip, p))
}

/// 规则是否作用于这条 flow（所有维度 AND；空条件=任意）。
pub fn rule_matches_flow(rule: &RuleMatchShape<'_>, flow: &FlowDescriptor, now_ms: f64) -> bool {
    if let Some(valid_until) = rule.valid_until {
        if now_ms > valid_until {
            return false;
        }
    }
    if !rule.schedule.is_empty() {
        let Some(minute) = flow.minute_of_week else { return false };
        if !schedule_matches(rule.schedule, minute) {
            return false;
        }
    }
    if !rule.protocols.is_empty() {
        let Some(pid) = flow.protocol_id else { return false };
        if !rule.protocols.iter().any(|p| stable_protocol_id(p) == pid) {
            return false;
        }
    }
    if !rule.source.trim().is_empty() && !ip_in_text_list(&flow.source_ip, rule.source) {
        return false;
    }
    if !rule.destination.trim().is_empty()
        && !ip_in_text_list(&flow.destination_ip, rule.destination)
    {
        return false;
    }
    if !rule.match_set.is_any() {
        let hit =
            rule.match_set.matches(&flow.source_ip) || rule.match_set.matches(&flow.destination_ip);
        if !hit {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(src: &str, dst: &str) -> FlowDescriptor {
        FlowDescriptor {
            source_ip: src.into(),
            destination_ip: dst.into(),
            protocol_id: None,
            minute_of_week: Some(0),
        }
    }

    #[test]
    fn empty_rule_matches_any_flow() {
        let rule = RuleMatchShape {
            protocols: &[],
            match_set: &MatchSet::default(),
            source: "",
            destination: "",
            schedule: &[],
            valid_until: None,
        };
        assert!(rule_matches_flow(&rule, &flow("10.0.0.1", "8.8.8.8"), 0.0));
    }

    #[test]
    fn source_cidr_and_destination_are_and_conditions() {
        let ms = MatchSet::default();
        let rule = RuleMatchShape {
            protocols: &[],
            match_set: &ms,
            source: "10.0.0.0/8",
            destination: "8.8.8.8",
            schedule: &[],
            valid_until: None,
        };
        assert!(rule_matches_flow(&rule, &flow("10.1.2.3", "8.8.8.8"), 0.0));
        assert!(!rule_matches_flow(&rule, &flow("192.168.1.1", "8.8.8.8"), 0.0));
        assert!(!rule_matches_flow(&rule, &flow("10.1.2.3", "1.1.1.1"), 0.0));
    }

    #[test]
    fn valid_until_and_schedule_are_enforced() {
        let ms = MatchSet::default();
        let rule = RuleMatchShape {
            protocols: &[],
            match_set: &ms,
            source: "",
            destination: "",
            schedule: &[],
            valid_until: Some(100.0),
        };
        assert!(!rule_matches_flow(&rule, &flow("10.0.0.1", "8.8.8.8"), 101.0));
        let schedule = [ScheduleWindow {
            days: vec![crate::schedule::Weekday::Mon],
            start_minute: 0,
            end_minute: crate::schedule::MINUTES_PER_DAY as u16,
        }];
        let rule = RuleMatchShape { schedule: &schedule, ..rule };
        assert!(rule_matches_flow(&rule, &flow("10.0.0.1", "8.8.8.8"), 99.0));
    }

    #[test]
    fn protocol_ids_are_stable_and_compare_by_hash() {
        let protocols = vec!["p.video.short".to_string()];
        let ms = MatchSet::default();
        let mut f = flow("10.0.0.1", "8.8.8.8");
        f.protocol_id = Some(stable_protocol_id("p.video.short"));
        let rule = RuleMatchShape {
            protocols: &protocols,
            match_set: &ms,
            source: "",
            destination: "",
            schedule: &[],
            valid_until: None,
        };
        assert!(rule_matches_flow(&rule, &f, 0.0));
        f.protocol_id = Some(stable_protocol_id("p.other"));
        assert!(!rule_matches_flow(&rule, &f, 0.0));
    }
}
