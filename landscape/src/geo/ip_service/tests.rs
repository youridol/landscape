use std::{collections::HashMap, net::IpAddr};

use landscape_core::geo_cache::{GeoCacheDatabase, IpCacheRepository};
use landscape_protobuf::{IpSnapshotReader, IpSnapshotWriter};
use tempfile::tempdir;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use landscape_common::domain::flow::{ip_mark::IpConfig, mark::FlowMark, runtime::IpMarkInfo};

use super::snapshot_pipeline::stream_snapshot_cache_events;
use super::{finalize_runtime_rules, invert_ipv4_cidrs};

#[tokio::test]
async fn snapshot_events_stream_into_ip_cache() {
    let dir = tempdir().unwrap();
    let snapshot_path = dir.path().join("ip.snap");
    let mut writer = IpSnapshotWriter::create(&snapshot_path, Uuid::new_v4()).unwrap();
    writer.start_key("cn").unwrap();
    writer.write_cidr("10.1.2.3".parse().unwrap(), 8).unwrap();
    writer.write_cidr("2001:db8::1".parse().unwrap(), 32).unwrap();
    writer.end_key().unwrap();
    writer.start_key("EMPTY").unwrap();
    writer.end_key().unwrap();
    writer.finish().unwrap();

    let reader = IpSnapshotReader::open(&snapshot_path).unwrap();
    let changed: HashMap<String, String> = reader.index().content_hashes_hex();
    let repo = IpCacheRepository::new(GeoCacheDatabase::ip_mem().await);
    let (tx, rx) = mpsc::channel(4);
    let producer = tokio::task::spawn_blocking(move || {
        stream_snapshot_cache_events(reader, changed, tx, CancellationToken::new())
    });

    let outcomes = repo.replace_stream("geoip", rx).await.unwrap();
    producer.await.unwrap().unwrap();

    assert_eq!(outcomes.len(), 2);
    let entry = repo.load_entry("geoip", "CN").await.unwrap().unwrap();
    assert_eq!(entry.values.len(), 2);
    assert_eq!(entry.values[0].ip, "10.0.0.0".parse::<IpAddr>().unwrap());
    assert_eq!(entry.values[0].prefix, 8);
    assert_eq!(entry.values[1].prefix, 32);
    assert!(repo.load_entry("geoip", "EMPTY").await.unwrap().unwrap().values.is_empty());
}

#[test]
fn runtime_dedup_keeps_lowest_priority_number() {
    let cidr = IpConfig { ip: "10.0.0.0".parse().unwrap(), prefix: 8 };
    let rules = vec![
        IpMarkInfo {
            mark: FlowMark::default(),
            cidr: cidr.clone(),
            priority: 20,
            qos: 0,
        },
        IpMarkInfo {
            mark: FlowMark::default(),
            cidr: cidr.clone(),
            priority: 5,
            qos: 0,
        },
        IpMarkInfo {
            mark: FlowMark::default(),
            cidr: IpConfig { ip: "2001:db8::".parse().unwrap(), prefix: 32 },
            priority: 10,
            qos: 0,
        },
    ];

    let rules = finalize_runtime_rules(rules);
    assert_eq!(rules.len(), 2);
    let ipv4 = rules.iter().find(|rule| rule.cidr == cidr).unwrap();
    assert_eq!(ipv4.priority, 5);
}

fn covers(cidrs: &[IpConfig], ip: &str) -> bool {
    let needle = u32::from(ip.parse::<std::net::Ipv4Addr>().unwrap()) as u64;
    cidrs.iter().any(|cidr| {
        let IpAddr::V4(net) = cidr.ip else { return false };
        let start = u32::from(net) as u64;
        let size = 1u64 << (32 - cidr.prefix);
        needle >= start && needle < start + size
    })
}

#[test]
fn inverse_ipv4_cidrs_complements_the_set() {
    let input = vec![IpConfig { ip: "10.0.0.0".parse().unwrap(), prefix: 8 }];
    let out = invert_ipv4_cidrs(&input).expect("non-empty input");
    let total: u64 = out.iter().map(|cidr| 1u64 << (32 - cidr.prefix)).sum();
    assert_eq!(total, (1u64 << 32) - (1u64 << 24));
    assert!(covers(&out, "8.8.8.8"));
    assert!(covers(&out, "223.5.5.5"));
    assert!(!covers(&out, "10.0.0.1"));
    assert!(!covers(&out, "10.255.255.255"));
}

#[test]
fn inverse_ipv4_cidrs_of_empty_or_ipv6_only_is_none() {
    assert!(invert_ipv4_cidrs(&[]).is_none());
    let v6 = vec![IpConfig { ip: "2001:db8::".parse().unwrap(), prefix: 32 }];
    assert!(invert_ipv4_cidrs(&v6).is_none());
}

#[test]
fn ipv4_range_to_cidrs_is_minimal_and_correct() {
    let one = super::ipv4_range_to_cidrs(0, 0);
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].ip, "0.0.0.0".parse::<IpAddr>().unwrap());
    assert_eq!(one[0].prefix, 32);

    let whole = super::ipv4_range_to_cidrs(0, u32::MAX as u64);
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0].ip, "0.0.0.0".parse::<IpAddr>().unwrap());
    assert_eq!(whole[0].prefix, 0);
}
