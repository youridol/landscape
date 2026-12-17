use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

/// 规则引用一个协议 / 协议分组时的引用状态（`protocol_ref_status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ProtocolRefStatus {
    Active,
    Deprecated,
    Unknown,
}

impl ProtocolRefStatus {
    pub fn matches(self) -> bool {
        self == ProtocolRefStatus::Active
    }
}

/// 规则引用一个 `MatchSet.object` 条目时的引用状态（`object_ref_status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ObjectRefStatus {
    Active,
    DeletedPlaceholder,
    SourceDeprecated,
}

impl ObjectRefStatus {
    pub fn matches(self) -> bool {
        self == ObjectRefStatus::Active
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProtocolRefStatusEntry {
    pub id: String,
    pub status: ProtocolRefStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ObjectRefStatusEntry {
    pub id: String,
    pub status: ObjectRefStatus,
}

/// geo 侧已有的匹配能力：`active_version` + site/ip 求值函数。
/// 生产实现由 geo 管理提供；这里只定义引用求值要调用的 seam。
pub trait GeoMatchSource {
    fn active_version(&self) -> &str;
    fn site_matches(&self, key: &str, domain: &str) -> Option<bool>;
    fn ip_matches(&self, key: &str, ip: IpAddr) -> Option<bool>;
}

/// 求值一条 `geosite:` / `geoip:` 引用；返回 `None` 表示源里没有这个 key（引用失效）。
pub fn evaluate_geo_ref(
    source: &dyn GeoMatchSource,
    ref_id: &str,
    domain: Option<&str>,
    ip: Option<IpAddr>,
) -> Option<bool> {
    if let Some(key) = ref_id.strip_prefix("geosite:") {
        return source.site_matches(key, domain.unwrap_or(""));
    }
    if let Some(key) = ref_id.strip_prefix("geoip:") {
        return ip.and_then(|ip| source.ip_matches(key, ip));
    }
    None
}

pub fn geo_ref_status(source: &dyn GeoMatchSource, ref_id: &str) -> ObjectRefStatus {
    let exists = if let Some(key) = ref_id.strip_prefix("geosite:") {
        source.site_matches(key, "").is_some()
    } else if let Some(key) = ref_id.strip_prefix("geoip:") {
        source.ip_matches(key, "0.0.0.0".parse().unwrap()).is_some()
    } else {
        false
    };
    if exists { ObjectRefStatus::Active } else { ObjectRefStatus::SourceDeprecated }
}

/// 规则可引用的对象目录：地址对象 / IP-MAC 分组 / `protocol_cidr_extension`（SSTap）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReferenceCatalog {
    pub geo_active_version: String,
    pub geo_site_keys: BTreeSet<String>,
    pub geo_ip_keys: BTreeSet<String>,
    pub address_objects: BTreeMap<String, Vec<String>>,
    pub deleted_address_objects: BTreeSet<String>,
    pub ip_mac_groups: BTreeMap<String, Vec<String>>,
    pub protocol_cidr_extensions: BTreeMap<String, Vec<String>>,
    pub active_protocols: BTreeSet<String>,
    pub deprecated_protocols: BTreeSet<String>,
}

impl ReferenceCatalog {
    pub fn builtin() -> Self {
        let mut catalog = Self {
            geo_active_version: "geo-2026-12-17".into(),
            geo_site_keys: BTreeSet::from(["category-ads-all".to_string(), "cn".to_string()]),
            geo_ip_keys: BTreeSet::from(["cn".to_string(), "private".to_string()]),
            address_objects: BTreeMap::new(),
            deleted_address_objects: BTreeSet::new(),
            ip_mac_groups: BTreeMap::new(),
            protocol_cidr_extensions: BTreeMap::new(),
            active_protocols: BTreeSet::new(),
            deprecated_protocols: BTreeSet::new(),
        };
        catalog.address_objects.insert("address:office".into(), vec!["10.0.0.0/8".into()]);
        catalog.address_objects.insert("address:guest".into(), vec!["192.168.50.0/24".into()]);
        catalog.deleted_address_objects.insert("address:retired".into());
        catalog.ip_mac_groups.insert("ipmac:printers".into(), vec!["aa:bb:cc:dd:ee:ff".into()]);
        catalog.protocol_cidr_extensions.insert(
            "sstap:telegram".into(),
            vec!["203.0.113.0/24".into(), "198.51.100.0/24".into()],
        );
        catalog
            .protocol_cidr_extensions
            .insert("sstap:whatsapp".into(), vec!["192.0.2.0/24".into(), "198.18.0.0/24".into()]);
        catalog.active_protocols = [
            "g.video",
            "g.social",
            "g.game",
            "g.office",
            "p.video.short",
            "p.video.long",
            "p.social.chat",
            "p.game.online",
            "p.office.docs",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        catalog.deprecated_protocols.insert("p.learned.old".into());
        catalog
    }

    pub fn object_ref_status(&self, id: &str) -> ObjectRefStatus {
        if let Some(key) = id.strip_prefix("geosite:") {
            return if self.geo_site_keys.contains(key) {
                ObjectRefStatus::Active
            } else {
                ObjectRefStatus::SourceDeprecated
            };
        }
        if let Some(key) = id.strip_prefix("geoip:") {
            return if self.geo_ip_keys.contains(key) {
                ObjectRefStatus::Active
            } else {
                ObjectRefStatus::SourceDeprecated
            };
        }
        if self.deleted_address_objects.contains(id) {
            return ObjectRefStatus::DeletedPlaceholder;
        }
        if self.address_objects.contains_key(id) || self.ip_mac_groups.contains_key(id) {
            return ObjectRefStatus::Active;
        }
        ObjectRefStatus::SourceDeprecated
    }

    pub fn protocol_ref_status(&self, id: &str) -> ProtocolRefStatus {
        if self.deprecated_protocols.contains(id) {
            ProtocolRefStatus::Deprecated
        } else if self.active_protocols.contains(id)
            || self.protocol_cidr_extensions.contains_key(id)
        {
            ProtocolRefStatus::Active
        } else {
            ProtocolRefStatus::Unknown
        }
    }

    /// 地址对象成员：CIDR 字符串匹配。
    pub fn address_object_matches(&self, id: &str, ip: IpAddr) -> bool {
        self.address_objects
            .get(id)
            .map(|cidrs| cidrs.iter().any(|cidr| cidr_contains(cidr, ip)))
            .unwrap_or(false)
    }

    pub fn ip_mac_group_contains(&self, id: &str, mac: &str) -> bool {
        self.ip_mac_groups
            .get(id)
            .map(|members| members.iter().any(|member| member.eq_ignore_ascii_case(mac)))
            .unwrap_or(false)
    }

    /// `protocol_cidr_extension`：该协议 ID 的 CIDR 集合作为匹配集合。
    pub fn protocol_cidr_matches(&self, protocol_id: &str, ip: IpAddr) -> bool {
        self.protocol_cidr_extensions
            .get(protocol_id)
            .map(|cidrs| cidrs.iter().any(|cidr| cidr_contains(cidr, ip)))
            .unwrap_or(false)
    }

    pub fn protocol_cidrs(&self, protocol_id: &str) -> Option<&Vec<String>> {
        self.protocol_cidr_extensions.get(protocol_id)
    }
}

fn cidr_contains(cidr: &str, ip: IpAddr) -> bool {
    let Some((network, prefix)) = cidr.split_once('/') else {
        return false;
    };
    let Ok(prefix) = prefix.parse::<u32>() else {
        return false;
    };
    match (network.parse::<IpAddr>(), ip) {
        (Ok(IpAddr::V4(network)), IpAddr::V4(ip)) => {
            let prefix = prefix.min(32);
            let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
            (u32::from(network) & mask) == (u32::from(ip) & mask)
        }
        (Ok(IpAddr::V6(network)), IpAddr::V6(ip)) => {
            let prefix = prefix.min(128);
            let mask = if prefix == 0 { 0 } else { u128::MAX << (128 - prefix) };
            (u128::from(network) & mask) == (u128::from(ip) & mask)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeGeo;

    impl GeoMatchSource for FakeGeo {
        fn active_version(&self) -> &str {
            "geo-2026-12-17"
        }

        fn site_matches(&self, key: &str, domain: &str) -> Option<bool> {
            if key == "category-ads-all" { Some(domain.ends_with("ads.example.com")) } else { None }
        }

        fn ip_matches(&self, key: &str, ip: IpAddr) -> Option<bool> {
            if key == "cn" {
                let target: IpAddr = "203.0.113.7".parse().unwrap();
                Some(ip == target)
            } else {
                None
            }
        }
    }

    #[test]
    fn geo_ref_uses_geo_active_version_and_match_function() {
        let geo = FakeGeo;
        assert_eq!(geo.active_version(), "geo-2026-12-17");
        assert_eq!(
            evaluate_geo_ref(&geo, "geosite:category-ads-all", Some("x.ads.example.com"), None),
            Some(true)
        );
        assert_eq!(
            evaluate_geo_ref(&geo, "geoip:cn", None, Some("203.0.113.7".parse().unwrap())),
            Some(true)
        );
    }

    #[test]
    fn missing_geo_ref_is_source_deprecated_and_never_matches() {
        let geo = FakeGeo;
        assert_eq!(evaluate_geo_ref(&geo, "geosite:missing", Some("example.com"), None), None);
        assert_eq!(geo_ref_status(&geo, "geosite:missing"), ObjectRefStatus::SourceDeprecated);
        assert_eq!(geo_ref_status(&geo, "geoip:cn"), ObjectRefStatus::Active);
    }

    #[test]
    fn protocol_cidr_extension_maps_sstap_rule_to_protocol_id() {
        let catalog = ReferenceCatalog::builtin();
        let cidrs = catalog.protocol_cidrs("sstap:telegram").unwrap();
        assert!(cidrs.contains(&"203.0.113.0/24".to_string()));
        assert!(catalog.protocol_cidr_matches("sstap:telegram", "203.0.113.9".parse().unwrap()));
        assert!(!catalog.protocol_cidr_matches("sstap:telegram", "8.8.8.8".parse().unwrap()));
        assert_eq!(catalog.protocol_ref_status("sstap:telegram"), ProtocolRefStatus::Active);
    }

    #[test]
    fn deleted_address_object_is_deleted_placeholder_and_never_matches() {
        let catalog = ReferenceCatalog::builtin();
        assert_eq!(
            catalog.object_ref_status("address:retired"),
            ObjectRefStatus::DeletedPlaceholder
        );
        assert!(!catalog.address_object_matches("address:retired", "10.0.0.1".parse().unwrap()));
        assert_eq!(catalog.object_ref_status("address:office"), ObjectRefStatus::Active);
        assert!(catalog.address_object_matches("address:office", "10.0.0.1".parse().unwrap()));
        assert!(catalog.ip_mac_group_contains("ipmac:printers", "AA:BB:CC:DD:EE:FF"));
    }

    #[test]
    fn unknown_and_deprecated_protocol_refs_are_reported_and_never_match() {
        let catalog = ReferenceCatalog::builtin();
        assert_eq!(catalog.protocol_ref_status("p.does.not.exist"), ProtocolRefStatus::Unknown);
        assert_eq!(catalog.protocol_ref_status("p.learned.old"), ProtocolRefStatus::Deprecated);
        assert_eq!(catalog.protocol_ref_status("p.video.short"), ProtocolRefStatus::Active);
    }
}
