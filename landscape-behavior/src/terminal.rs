use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TerminalType {
    Pc,
    Phone,
    Router,
    Iot,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorTerminal {
    pub mac: String,
    pub ip: String,
    pub name: Option<String>,
    pub brand: String,
    pub model: String,
    pub device_type: TerminalType,
    pub online: bool,
    pub first_seen_ms: f64,
    pub last_seen_ms: f64,
    pub shared_flag: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TerminalEventKind {
    Online,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TerminalEvent {
    pub mac: String,
    pub ip: String,
    pub kind: TerminalEventKind,
    pub ts_ms: f64,
}

pub fn normalize_mac(mac: &str) -> String {
    mac.trim().to_ascii_lowercase().replace('-', ":")
}

/// eBPF 终端标识映射的同一套 MAC 归一化：key 是标准小写冒号 MAC。
pub fn terminal_key(mac: &str) -> String {
    normalize_mac(mac)
}

#[derive(Debug, Clone, Default)]
pub struct TerminalTable {
    terminals: BTreeMap<String, BehaviorTerminal>,
    events: Vec<TerminalEvent>,
}

impl TerminalTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert(&mut self, terminal: BehaviorTerminal) {
        let key = terminal_key(&terminal.mac);
        self.terminals.insert(key, terminal);
    }

    pub fn mark_online(&mut self, mac: &str, ip: &str, ts_ms: f64) {
        let key = terminal_key(mac);
        if let Some(terminal) = self.terminals.get_mut(&key) {
            terminal.ip = ip.to_string();
            terminal.online = true;
            terminal.last_seen_ms = ts_ms;
            if terminal.first_seen_ms == 0.0 {
                terminal.first_seen_ms = ts_ms;
            }
        }
        self.events.push(TerminalEvent {
            mac: key,
            ip: ip.to_string(),
            kind: TerminalEventKind::Online,
            ts_ms,
        });
    }

    pub fn mark_offline(&mut self, mac: &str, ts_ms: f64) {
        let key = terminal_key(mac);
        if let Some(terminal) = self.terminals.get_mut(&key) {
            terminal.online = false;
            terminal.last_seen_ms = ts_ms;
        }
        self.events.push(TerminalEvent {
            mac: key,
            ip: String::new(),
            kind: TerminalEventKind::Offline,
            ts_ms,
        });
    }

    pub fn get(&self, mac: &str) -> Option<&BehaviorTerminal> {
        self.terminals.get(&terminal_key(mac))
    }

    pub fn list(&self) -> Vec<&BehaviorTerminal> {
        self.terminals.values().collect()
    }

    pub fn events(&self, mac: &str) -> Vec<&TerminalEvent> {
        let key = terminal_key(mac);
        self.events.iter().filter(|event| event.mac == key).collect()
    }

    pub fn set_shared(&mut self, mac: &str, flag: bool) {
        if let Some(terminal) = self.terminals.get_mut(&terminal_key(mac)) {
            terminal.shared_flag = flag;
        }
    }

    /// 终端监控视图：终端信息 + 上下线记录 + 共享标记。
    pub fn monitor_view(&self, mac: &str) -> Option<(&BehaviorTerminal, Vec<&TerminalEvent>)> {
        let terminal = self.get(mac)?;
        Some((terminal, self.events(mac)))
    }
}

/// 统计仪表盘：只从小时聚合表 (HourlyAggregate) 读数，不读审计明细。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DashboardStats {
    pub traffic_bytes: u64,
    pub app_count: u32,
    pub domain_count: u32,
    pub saas_count: u32,
    pub node_log_count: u32,
}

pub fn dashboard_from_hourly_aggregates(
    rows: &[crate::audit::HourlyAggregate],
    apps: &[String],
    domains: &[String],
    saas: &[String],
    node_logs: &[String],
) -> DashboardStats {
    DashboardStats {
        traffic_bytes: rows.iter().map(|row| row.bytes).sum(),
        app_count: apps.len() as u32,
        domain_count: domains.len() as u32,
        saas_count: saas.len() as u32,
        node_log_count: node_logs.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terminal() -> BehaviorTerminal {
        BehaviorTerminal {
            mac: "AA-BB-CC-DD-EE-FF".into(),
            ip: "".into(),
            name: Some("PC".into()),
            brand: "Brand".into(),
            model: "X1".into(),
            device_type: TerminalType::Pc,
            online: false,
            first_seen_ms: 0.0,
            last_seen_ms: 0.0,
            shared_flag: false,
        }
    }

    #[test]
    fn terminal_table_maintains_mac_ip_type_and_online_record() {
        let mut table = TerminalTable::new();
        table.upsert(terminal());
        assert_eq!(table.get("aa:bb:cc:dd:ee:ff").unwrap().brand, "Brand");
        table.mark_online("aa:bb:cc:dd:ee:ff", "192.168.1.5", 10.0);
        let (terminal, events) = table.monitor_view("aa:bb:cc:dd:ee:ff").unwrap();
        assert!(terminal.online);
        assert_eq!(terminal.ip, "192.168.1.5");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, TerminalEventKind::Online);
        table.mark_offline("aa:bb:cc:dd:ee:ff", 20.0);
        assert!(!table.get("aa:bb:cc:dd:ee:ff").unwrap().online);
        assert_eq!(table.events("aa:bb:cc:dd:ee:ff").len(), 2);
    }

    #[test]
    fn shared_flag_view_and_normalized_key_match_ebpf_identity() {
        let mut table = TerminalTable::new();
        table.upsert(terminal());
        table.set_shared("aa:bb:cc:dd:ee:ff", true);
        assert!(table.get("AA-BB-CC-DD-EE-FF").unwrap().shared_flag);
        assert_eq!(terminal_key("AA-BB-CC-DD-EE-FF"), "aa:bb:cc:dd:ee:ff");
    }

    #[test]
    fn dashboard_stats_only_use_hourly_aggregates() {
        let rows = vec![crate::audit::HourlyAggregate {
            rule_id: 1,
            bucket_hour: 0,
            hit_count: 2,
            bytes: 100,
        }];
        let stats =
            dashboard_from_hourly_aggregates(&rows, &["video".into()], &["a.com".into()], &[], &[]);
        assert_eq!(stats.traffic_bytes, 100);
        assert_eq!(stats.app_count, 1);
        assert_eq!(stats.domain_count, 1);
    }
}
