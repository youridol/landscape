//! `rt4`/`rt6_lan_map`, `rt4`/`rt6_cache_map`, `rt4`/`rt6_slot_map`
//! C anchor: real program skels.

use zerocopy::{FromBytes, Immutable, IntoBytes};

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route4LanKey {
    pub prefixlen: u32,
    pub addr: u32,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route6LanKey {
    pub prefixlen: u32,
    pub addr: [u8; 16],
}

/// `has_mac` is `_Bool` on the C side; it only appears on the encode path,
/// so only `IntoBytes` is derived.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route4LanInfo {
    pub has_mac: bool,
    pub mac_addr: [u8; 6],
    pub route_type: u8,
    pub ifindex: u32,
    pub addr: u32,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route6LanInfo {
    pub has_mac: bool,
    pub mac_addr: [u8; 6],
    pub route_type: u8,
    pub ifindex: u32,
    pub addr: [u8; 16],
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route4CacheKey {
    pub local_addr: u32,
    pub remote_addr: u32,
    pub local_port: u16,
    pub remote_port: u16,
    pub protocol: u8,
    pub _pad: [u8; 3],
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route6CacheKey {
    pub local_addr: [u8; 16],
    pub remote_addr: [u8; 16],
    pub local_port: u16,
    pub remote_port: u16,
    pub protocol: u8,
    pub _pad: [u8; 3],
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct PerFlowDecisionEntry {
    pub protocol_id: u32,
    pub action: u8,
    pub classification_status: u8,
    pub enforcement_point: u8,
    pub _padding0: u8,
    pub rule_id: u32,
    pub version: u32,
    pub valid_until: u64,
    pub rate_limit_ref: u32,
    pub _padding1: u32,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route4CacheValue {
    pub mark_value: u32,
    pub has_mac: u8,
    pub is_docker: u8,
    pub xdp_redirect_able: u8,
    pub _pad: u8,
    pub ifindex: u32,
    pub link_chain_id: u16,
    pub _pad_tail: [u8; 2],
    pub decision: PerFlowDecisionEntry,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route6CacheValue {
    pub mark_value: u32,
    pub has_mac: u8,
    pub is_docker: u8,
    pub xdp_redirect_able: u8,
    pub _pad: u8,
    pub ifindex: u32,
    pub link_chain_id: u16,
    pub _pad_tail: [u8; 2],
    pub decision: PerFlowDecisionEntry,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route4SlotKey {
    pub flow_id: u32,
    pub slot: u32,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route6SlotKey {
    pub flow_id: u32,
    pub slot: u32,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route4TargetInfo {
    pub ifindex: u32,
    pub has_mac: u8,
    pub is_docker: u8,
    pub link_chain_id: u16,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, FromBytes, IntoBytes, Immutable, PartialEq, Eq)]
pub(crate) struct Route6TargetInfo {
    pub ifindex: u32,
    pub has_mac: u8,
    pub is_docker: u8,
    pub link_chain_id: u16,
}

#[cfg(test)]
mod tests {
    use std::mem::{offset_of, size_of};

    use super::*;
    use crate::skel::xdp_wan_route::types as share;

    #[test]
    fn route_layouts_match_skel() {
        assert_size!(Route4LanKey, share::route4_lan_key);
        assert_field!(Route4LanKey, share::route4_lan_key, prefixlen);
        assert_field!(Route4LanKey, share::route4_lan_key, addr);

        assert_size!(Route6LanKey, share::route6_lan_key);
        assert_field!(Route6LanKey, share::route6_lan_key, prefixlen);
        assert_field!(Route6LanKey, share::route6_lan_key, addr);

        assert_size!(Route4LanInfo, share::route4_lan_info);
        assert_field!(Route4LanInfo, share::route4_lan_info, has_mac);
        assert_field!(Route4LanInfo, share::route4_lan_info, mac_addr);
        assert_field!(Route4LanInfo, share::route4_lan_info, route_type);
        assert_field!(Route4LanInfo, share::route4_lan_info, ifindex);
        assert_field!(Route4LanInfo, share::route4_lan_info, addr);

        assert_size!(Route6LanInfo, share::route6_lan_info);
        assert_field!(Route6LanInfo, share::route6_lan_info, has_mac);
        assert_field!(Route6LanInfo, share::route6_lan_info, mac_addr);
        assert_field!(Route6LanInfo, share::route6_lan_info, route_type);
        assert_field!(Route6LanInfo, share::route6_lan_info, ifindex);
        assert_field!(Route6LanInfo, share::route6_lan_info, addr);

        assert_eq!(size_of::<Route4CacheKey>(), 16);
        assert_eq!(size_of::<Route6CacheKey>(), 40);
        assert_eq!(size_of::<PerFlowDecisionEntry>(), 32);
        assert_eq!(size_of::<Route4CacheValue>(), 48);
        assert_eq!(size_of::<Route6CacheValue>(), 48);
        assert_eq!(offset_of!(Route4CacheValue, link_chain_id), 12);
        assert_eq!(offset_of!(Route6CacheValue, link_chain_id), 12);
        assert_eq!(offset_of!(Route4CacheValue, decision), 16);
        assert_eq!(offset_of!(Route6CacheValue, decision), 16);
        assert_eq!(offset_of!(PerFlowDecisionEntry, protocol_id), 0);
        assert_eq!(offset_of!(PerFlowDecisionEntry, action), 4);
        assert_eq!(offset_of!(PerFlowDecisionEntry, rule_id), 8);
        assert_eq!(offset_of!(PerFlowDecisionEntry, version), 12);
        assert_eq!(offset_of!(PerFlowDecisionEntry, valid_until), 16);
        assert_eq!(offset_of!(PerFlowDecisionEntry, rate_limit_ref), 24);

        assert_size!(Route4SlotKey, share::route4_slot_key);
        assert_field!(Route4SlotKey, share::route4_slot_key, flow_id);
        assert_field!(Route4SlotKey, share::route4_slot_key, slot);

        assert_size!(Route6SlotKey, share::route6_slot_key);
        assert_field!(Route6SlotKey, share::route6_slot_key, flow_id);
        assert_field!(Route6SlotKey, share::route6_slot_key, slot);

        assert_size!(Route4TargetInfo, share::route4_target_info);
        assert_field!(Route4TargetInfo, share::route4_target_info, ifindex);
        assert_field!(Route4TargetInfo, share::route4_target_info, has_mac);
        assert_field!(Route4TargetInfo, share::route4_target_info, is_docker);
        assert_field!(Route4TargetInfo, share::route4_target_info, link_chain_id);

        assert_size!(Route6TargetInfo, share::route6_target_info);
        assert_field!(Route6TargetInfo, share::route6_target_info, ifindex);
        assert_field!(Route6TargetInfo, share::route6_target_info, has_mac);
        assert_field!(Route6TargetInfo, share::route6_target_info, is_docker);
        assert_field!(Route6TargetInfo, share::route6_target_info, link_chain_id);
    }
}
