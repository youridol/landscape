#ifndef __LD_PER_FLOW_DECISION_H__
#define __LD_PER_FLOW_DECISION_H__

// 既有 per-flow eBPF map 的扩展视图：per_flow_decision_entry。
// 只存 ID / 枚举 / 数字，不携带任何字符串；不内联 token bucket 状态。
// rate_limit_ref 指向 (rule_id, scope_key) 的 token bucket（独立 LRU hash map）。
struct per_flow_decision_entry {
    __u32 protocol_id;
    __u8 action;
    __u8 classification_status;
    __u8 enforcement_point;
    __u8 _padding0;
    __u32 rule_id;
    __u32 version;
    __u64 valid_until;
    __u32 rate_limit_ref;
    __u32 _padding1;
};

_Static_assert(sizeof(struct per_flow_decision_entry) == 32,
               "per_flow_decision_entry must be 32 bytes");

#define PER_FLOW_ACTION_ALLOW 0
#define PER_FLOW_ACTION_BLOCK 1
#define PER_FLOW_ACTION_MARK 2
#define PER_FLOW_ACTION_RATE_LIMIT 3
#define PER_FLOW_ACTION_REDIRECT 4

#define PER_FLOW_CLASSIFICATION_UNCLASSIFIED 0
#define PER_FLOW_CLASSIFICATION_CLASSIFIED 1

#define PER_FLOW_ENFORCEMENT_PRE_CLASSIFICATION 0
#define PER_FLOW_ENFORCEMENT_POST_CLASSIFICATION 1
#define PER_FLOW_ENFORCEMENT_PROXY 2

// eBPF 数据面读 decision：BLOCK 直接丢包（allow/mark/rate_limit/redirect 仅占位，见 E4.2）。
#ifdef BEHAVIOR_HIT_COUNTER
// 行为命中计数（per-CPU hash: rule_id -> hit 次数）。只在 LAN 入口两个 BPF 对象里定义，
// 由 userspace 的 audit drain 周期读取并转成 AuditEvent(rule_hit)。
struct {
    __uint(type, BPF_MAP_TYPE_PERCPU_HASH);
    __type(key, __u32);
    __type(value, __u64);
    __uint(max_entries, 4096);
} behavior_hit_counter SEC(".maps");

static __always_inline void behavior_hit_inc(const struct per_flow_decision_entry *d) {
    __u32 key = d->rule_id;
    __u64 *cnt = bpf_map_lookup_elem(&behavior_hit_counter, &key);
    if (cnt) {
        (*cnt) += 1;
    } else {
        __u64 one = 1;
        bpf_map_update_elem(&behavior_hit_counter, &key, &one, BPF_ANY);
    }
}
#endif

static __always_inline int per_flow_decision_blocks(const struct per_flow_decision_entry *d) {
#ifdef BEHAVIOR_HIT_COUNTER
    if (d->action == PER_FLOW_ACTION_BLOCK) behavior_hit_inc(d);
#endif
    return d->action == PER_FLOW_ACTION_BLOCK;
}

#endif /* __LD_PER_FLOW_DECISION_H__ */
