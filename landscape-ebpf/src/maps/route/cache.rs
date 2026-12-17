use std::os::fd::{AsFd, AsRawFd};
use std::path::Path;

use libbpf_rs::{MapCore, MapFlags, MapHandle, MapType, libbpf_sys};
use zerocopy::IntoBytes;

use crate::maps::LandscapeMapPath;
use crate::maps::route::types::{
    Route4CacheKey, Route4CacheValue, Route6CacheKey, Route6CacheValue,
};

/// WAN verdict cache lives at outer slot 0, LAN at slot 1
/// (`rt4/6_cache_map` is an ARRAY_OF_MAPS indexed by cache type).
pub(crate) const WAN_CACHE: u32 = 0;
pub(crate) const LAN_CACHE: u32 = 1;

const DNS_MATCH_MAX_ENTRIES: u32 = 65536;

pub(crate) fn create_inner_map_generic_with_outer<T, K, V>(
    outer_map: &T,
    name: String,
    cache_type: u32,
) where
    T: MapCore,
{
    #[allow(clippy::needless_update)]
    let opts = libbpf_sys::bpf_map_create_opts {
        sz: size_of::<libbpf_sys::bpf_map_create_opts>() as libbpf_sys::size_t,
        ..Default::default()
    };

    let key_size = size_of::<K>() as u32;
    let value_size = size_of::<V>() as u32;

    let map = match MapHandle::create(
        MapType::LruHash,
        Some(name.clone()),
        key_size,
        value_size,
        DNS_MATCH_MAX_ENTRIES,
        &opts,
    ) {
        Ok(map) => map,
        Err(e) => {
            tracing::error!("create inner LRU map {name} failed, skip cache refresh: {e:?}");
            return;
        }
    };

    let map_fd = map.as_fd().as_raw_fd();

    let key_value = cache_type.as_bytes();
    let value_value = map_fd.as_bytes();

    if let Err(e) = outer_map.update(key_value, value_value, MapFlags::ANY) {
        let last_os_error = std::io::Error::last_os_error();
        tracing::error!("Update outer map failed. Last OS error: {:?}", last_os_error);
        tracing::error!("Libbpf error: {e:?}");
    }
}

/// Create one verdict-cache inner map and insert it into the pinned outer
/// `rt4/6_cache_map` at `path`.
pub(crate) fn create_inner_map_generic<P, K, V>(path: P, name: String, cache_type: u32)
where
    P: AsRef<Path>,
{
    tracing::debug!("rt_cache_map at: {:?}, for: {}", path.as_ref().display(), name);

    let outer_map = match libbpf_rs::MapHandle::from_pinned_path(&path) {
        Ok(map) => map,
        Err(e) => {
            tracing::error!(
                "open pinned outer cache map {} failed, skip cache refresh: {e:?}",
                path.as_ref().display()
            );
            return;
        }
    };
    create_inner_map_generic_with_outer::<_, K, V>(&outer_map, name, cache_type);
}

fn recreate_route_lan_cache_inner_map_impl<T, U>(rt4_cache_map: &T, rt6_cache_map: &U)
where
    T: MapCore,
    U: MapCore,
{
    create_inner_map_generic_with_outer::<_, Route4CacheKey, Route4CacheValue>(
        rt4_cache_map,
        "rt4_cache_lan".into(),
        LAN_CACHE,
    );
    create_inner_map_generic_with_outer::<_, Route6CacheKey, Route6CacheValue>(
        rt6_cache_map,
        "rt6_cache_lan".into(),
        LAN_CACHE,
    );
}

pub(crate) fn recreate_route_lan_cache_inner_map_with_outer_maps<T, U>(
    rt4_cache_map: &T,
    rt6_cache_map: &U,
) where
    T: MapCore,
    U: MapCore,
{
    recreate_route_lan_cache_inner_map_impl(rt4_cache_map, rt6_cache_map);
}

/// 修改了 静态 NAT 需要清理
pub fn recreate_route_wan_cache_inner_map(paths: &LandscapeMapPath) {
    create_inner_map_generic::<_, Route4CacheKey, Route4CacheValue>(
        &paths.rt4_cache_map,
        "rt4_cache_wan".into(),
        WAN_CACHE,
    );
    create_inner_map_generic::<_, Route6CacheKey, Route6CacheValue>(
        &paths.rt6_cache_map,
        "rt6_cache_wan".into(),
        WAN_CACHE,
    );
}

/// 在修改了 DNS 规则， DST IP 规则。 Flow Match 规则后调用
/// 使缓存失效
pub fn recreate_route_lan_cache_inner_map(paths: &LandscapeMapPath) {
    let rt4_cache_map = match libbpf_rs::MapHandle::from_pinned_path(&paths.rt4_cache_map) {
        Ok(map) => map,
        Err(e) => {
            tracing::error!("open pinned rt4_cache_map failed, skip lan cache refresh: {e:?}");
            return;
        }
    };
    let rt6_cache_map = match libbpf_rs::MapHandle::from_pinned_path(&paths.rt6_cache_map) {
        Ok(map) => map,
        Err(e) => {
            tracing::error!("open pinned rt6_cache_map failed, skip lan cache refresh: {e:?}");
            return;
        }
    };

    recreate_route_lan_cache_inner_map_impl(&rt4_cache_map, &rt6_cache_map);
}

/// 把一条 `PerFlowDecisionEntry` 写进 pinned `rt4_cache_map` 的内层 cache 的 `decision` 字段。
/// 返回实际更新的条目数（没有 pin / 空 cache 时返回 0，不报错）。
pub fn apply_per_flow_decision_to_rt4_cache(
    paths: &LandscapeMapPath,
    decision: &landscape_common::behavior::PerFlowDecisionEntry,
) -> usize {
    use zerocopy::FromBytes;
    let d = crate::maps::route::types::PerFlowDecisionEntry {
        protocol_id: decision.protocol_id,
        action: decision.action,
        classification_status: decision.classification_status,
        enforcement_point: decision.enforcement_point,
        _padding0: decision._padding0,
        rule_id: decision.rule_id,
        version: decision.version,
        valid_until: decision.valid_until,
        rate_limit_ref: decision.rate_limit_ref,
        _padding1: decision._padding1,
    };
    let outer = match MapHandle::from_pinned_path(&paths.rt4_cache_map) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    let mut written = 0usize;
    for index in [WAN_CACHE, LAN_CACHE] {
        let Ok(Some(raw)) = outer.lookup(&index.to_ne_bytes(), MapFlags::ANY) else { continue };
        if raw.len() < 4 { continue; }
        let id = i32::from_ne_bytes(raw[..4].try_into().unwrap());
        let Ok(inner) = MapHandle::from_map_id(id as u32) else { continue };
        for key in inner.keys().collect::<Vec<_>>() {
            let Ok(Some(val)) = inner.lookup(&key, MapFlags::ANY) else { continue };
            let Ok(mut v) = crate::maps::route::types::Route4CacheValue::read_from_bytes(&val) else { continue };
            v.decision = d;
            if inner.update(&key, v.as_bytes(), MapFlags::ANY).is_ok() {
                written += 1;
            }
        }
    }
    written
}
