//! `behavior_hit_counter` —— per-CPU hash（rule_id -> hit 次数）的 userspace 读取。

use std::collections::HashMap;
use std::path::Path;

use libbpf_rs::{MapCore, MapFlags, MapHandle};

use crate::bpf_error::LdEbpfResult;

use super::{MapCreateSpec, ensure_pinned_map};

const BEHAVIOR_HIT_COUNTER_SPEC: MapCreateSpec = MapCreateSpec {
    map_type: libbpf_rs::MapType::PercpuHash,
    name: "behavior_hit_counter",
    key_size: 4,
    value_size: 8,
    max_entries: 4096,
    map_flags: 0,
    inner: None,
};

/// Create-or-reuse the pinned `behavior_hit_counter` map before any program loads.
pub fn init_behavior_hit_counter(path: &Path) -> LdEbpfResult<MapHandle> {
    ensure_pinned_map(&BEHAVIOR_HIT_COUNTER_SPEC, path)
}

/// 读取 `behavior_hit_counter` 并按 rule_id 汇总所有 CPU 的计数。
pub fn read_behavior_hit_counters(path: &Path) -> Result<HashMap<u32, u64>, String> {
    let map = MapHandle::from_pinned_path(path)
        .map_err(|e| format!("open behavior_hit_counter {}: {e}", path.display()))?;
    let mut out = HashMap::new();
    for key in map.keys() {
        if key.len() < 4 {
            continue;
        }
        let rule_id = u32::from_ne_bytes(key[..4].try_into().unwrap());
        let Ok(Some(per_cpu)) = map.lookup_percpu(&key, MapFlags::ANY) else {
            continue;
        };
        let sum: u64 = per_cpu
            .iter()
            .map(|slot| {
                if slot.len() >= 8 { u64::from_ne_bytes(slot[..8].try_into().unwrap()) } else { 0 }
            })
            .sum();
        if sum > 0 {
            out.insert(rule_id, sum);
        }
    }
    Ok(out)
}
