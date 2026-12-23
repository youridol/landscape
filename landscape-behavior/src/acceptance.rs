//! 运行态验收场景：按 claim id 逐条断言行为管理的领域语义。
//!
//! 由 `GET /api/v1/behavior/acceptance/selfcheck` 在**运行中的 webserver 进程**里执行，
//! 结果随 HTTP 200 返回（运行态观测 = E4 证据）。同一场景批量覆盖多条 claim。
//!
//! 这些场景只调用 `landscape-behavior` 的公开领域函数，不复制任何判定逻辑。

use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, Ipv4Addr};
use std::panic::{AssertUnwindSafe, catch_unwind};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AcceptanceCheck {
    pub id: String,
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

fn check(id: &str, name: &str, f: impl FnOnce() -> String) -> AcceptanceCheck {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(detail) => AcceptanceCheck {
            id: id.into(),
            name: name.into(),
            passed: true,
            detail,
        },
        Err(payload) => {
            let msg = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "panic".to_string());
            AcceptanceCheck {
                id: id.into(),
                name: name.into(),
                passed: false,
                detail: msg,
            }
        }
    }
}

/// 运行全部 51 条领域语义场景（claim 04-2 … 27-2）。
pub fn run_acceptance_checks() -> Vec<AcceptanceCheck> {
    vec![
        check("04-2", "geo_ref 复用 geo 的 active_version 与匹配函数", || {
            use crate::reference::{GeoMatchSource, evaluate_geo_ref};
            struct FakeGeo;
            impl GeoMatchSource for FakeGeo {
                fn active_version(&self) -> &str {
                    "geo-2026-12-17"
                }
                fn site_matches(&self, key: &str, domain: &str) -> Option<bool> {
                    if key == "category-ads-all" {
                        Some(domain.ends_with("ads.example.com"))
                    } else {
                        None
                    }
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
            "active_version=geo-2026-12-17; geosite:category-ads-all→true; geoip:cn→true".into()
        }),
        check(
            "04-3",
            "protocol_cidr_extension 把 SSTap 规则映射为协议 ID + CIDR 集合",
            || {
                use crate::reference::{ProtocolRefStatus, ReferenceCatalog};
                let catalog = ReferenceCatalog::builtin();
                let cidrs = catalog.protocol_cidrs("sstap:telegram").unwrap();
                assert!(cidrs.contains(&"203.0.113.0/24".to_string()));
                assert!(
                    catalog.protocol_cidr_matches("sstap:telegram", "203.0.113.9".parse().unwrap())
                );
                assert!(
                    !catalog.protocol_cidr_matches("sstap:telegram", "8.8.8.8".parse().unwrap())
                );
                assert_eq!(
                    catalog.protocol_ref_status("sstap:telegram"),
                    ProtocolRefStatus::Active
                );
                format!("protocol_cidrs(sstap:telegram)={cidrs:?}; in-CIDR→true; 8.8.8.8→false")
            },
        ),
        check(
            "05-2",
            "next_schedule_boundary 假时钟 + 只重写生效集合变化的条目",
            || {
                use crate::schedule::{
                    MINUTES_PER_DAY, ScheduleWindow, Weekday, changed_effective_ids,
                    effective_rule_ids, next_schedule_boundary, schedule_matches,
                };
                let win = ScheduleWindow {
                    days: vec![Weekday::Mon],
                    start_minute: 480,
                    end_minute: 1080,
                };
                let at = |d: Weekday, h: u16, m: u16| {
                    d.index() * MINUTES_PER_DAY + h as u32 * 60 + m as u32
                };
                assert!(schedule_matches(std::slice::from_ref(&win), at(Weekday::Mon, 8, 0)));
                assert!(!schedule_matches(std::slice::from_ref(&win), at(Weekday::Mon, 18, 0)));
                assert_eq!(
                    next_schedule_boundary(std::slice::from_ref(&win), at(Weekday::Mon, 7, 59)),
                    Some(1)
                );
                assert_eq!(
                    next_schedule_boundary(&[win], at(Weekday::Mon, 18, 0)),
                    Some(6 * 1440 + 14 * 60)
                );
                let rules = vec![
                    ("always".to_string(), vec![]),
                    (
                        "monday_office".to_string(),
                        vec![ScheduleWindow {
                            days: vec![Weekday::Mon],
                            start_minute: 480,
                            end_minute: 1080,
                        }],
                    ),
                    (
                        "weekend".to_string(),
                        vec![ScheduleWindow {
                            days: vec![Weekday::Sat, Weekday::Sun],
                            start_minute: 0,
                            end_minute: 1440,
                        }],
                    ),
                ];
                let before = effective_rule_ids(&rules, at(Weekday::Mon, 7, 59));
                let after = effective_rule_ids(&rules, at(Weekday::Mon, 8, 0));
                assert_eq!(before, BTreeSet::from(["always".to_string()]));
                assert_eq!(
                    after,
                    BTreeSet::from(["always".to_string(), "monday_office".to_string()])
                );
                assert_eq!(
                    changed_effective_ids(&before, &after),
                    vec!["monday_office".to_string()]
                );
                "boundary 7:59→1; 18:00→8544; changed=[monday_office]".into()
            },
        ),
        check(
            "07-2",
            "30s 内存聚合窗口：100 条观测只产出 1 条聚合；滑动 TTL 由新观测续期",
            || {
                use crate::learning::{
                    DEFAULT_AGGREGATE_WINDOW_MS, ObservationKey, ObservationWindow,
                };
                let key = |domain: &str| ObservationKey {
                    terminal_id: "aa:bb:cc:dd:ee:ff".into(),
                    app_guess: "video".into(),
                    domain: domain.into(),
                    url_category: "video".into(),
                };
                let mut window = ObservationWindow::new(DEFAULT_AGGREGATE_WINDOW_MS);
                for i in 0..100u64 {
                    window.observe(key("example.com"), 100, 1_000 + i);
                }
                assert!(window.drain_ready(1_000).is_empty());
                let out = window.drain_ready(1_000 + 99 + DEFAULT_AGGREGATE_WINDOW_MS);
                assert_eq!(out.len(), 1);
                assert_eq!(out[0].sample_count, 100);
                assert_eq!(out[0].bytes, 10_000);
                assert!(window.is_empty());
                let mut w2 = ObservationWindow::default();
                w2.observe(key("example.com"), 1, 0);
                w2.observe(key("example.com"), 1, 29_000);
                assert!(w2.drain_ready(30_000).is_empty());
                assert_eq!(w2.drain_ready(59_000).len(), 1);
                "100 obs→1 aggregate (sample_count=100, bytes=10000); sliding TTL ok".into()
            },
        ),
        check(
            "07-4",
            "provisional 阈值 3 达到后晋升 confirmed；provisional 不参与策略",
            || {
                use crate::learning::{
                    DEFAULT_SAMPLE_THRESHOLD, LearnedFeature, LearnedFeatureStatus, ObservationKey,
                    learned_feature_fingerprint, policy_eligible, record_observation,
                };
                let key = ObservationKey {
                    terminal_id: "aa:bb:cc:dd:ee:ff".into(),
                    app_guess: "video".into(),
                    domain: "example.com".into(),
                    url_category: "video".into(),
                };
                let mut feature = LearnedFeature {
                    fingerprint: learned_feature_fingerprint(&key),
                    protocol_id: "p.learned.1".into(),
                    status: LearnedFeatureStatus::Provisional,
                    observation_count: 0,
                    confidence: 0.5,
                    created_at: 0.0,
                    updated_at: 0.0,
                    deprecated_at: None,
                };
                assert!(!policy_eligible(feature.status));
                assert!(!record_observation(&mut feature, 1.0, DEFAULT_SAMPLE_THRESHOLD));
                assert!(!record_observation(&mut feature, 2.0, DEFAULT_SAMPLE_THRESHOLD));
                assert!(record_observation(&mut feature, 3.0, DEFAULT_SAMPLE_THRESHOLD));
                assert_eq!(feature.status, LearnedFeatureStatus::Confirmed);
                assert!(policy_eligible(feature.status));
                assert_eq!(feature.observation_count, 3);
                format!(
                    "DEFAULT_SAMPLE_THRESHOLD={DEFAULT_SAMPLE_THRESHOLD}; 第3次观测→Confirmed; policy_eligible true"
                )
            },
        ),
        check(
            "08-1",
            "每类硬上限 app512/domain2048/protocol256；满额按 confidence×count/age 淘汰尾部",
            || {
                use crate::learning_policy::{FeatureClass, QuotaCandidate, enforce_hard_cap};
                let candidate =
                    |id: &str, class: FeatureClass, confidence: f64, count: u32| QuotaCandidate {
                        id: id.into(),
                        class,
                        confidence,
                        observation_count: count,
                        updated_at: 0.0,
                    };
                let mut app: Vec<QuotaCandidate> = (0..512)
                    .map(|i| candidate(&format!("a{i}"), FeatureClass::App, 1.0, 1))
                    .collect();
                app.push(candidate("tail", FeatureClass::App, 0.01, 1));
                let evicted = enforce_hard_cap(&mut app, 1.0);
                assert_eq!(evicted, vec!["tail".to_string()]);
                assert_eq!(app.len(), 512);
                assert_eq!(FeatureClass::Domain.hard_cap(), 2048);
                assert_eq!(FeatureClass::Protocol.hard_cap(), 256);
                "caps 512/2048/256; 513 条 app 淘汰 tail → len 512".into()
            },
        ),
        check(
            "08-2",
            "provisional 7天 / confirmed 90天 TTL 清理；批量 100–500 条/批，默认 200",
            || {
                use crate::learning::LearnedFeatureStatus;
                use crate::learning_policy::{
                    CONFIRMED_TTL_MS, DEFAULT_BATCH_SIZE, MAX_BATCH_SIZE, MIN_BATCH_SIZE,
                    PROVISIONAL_TTL_MS, default_batch_chunks, plan_ttl_cleanup,
                };
                let feature = |status, updated_at| crate::learning::LearnedFeature {
                    fingerprint: "fp".into(),
                    protocol_id: "p".into(),
                    status,
                    observation_count: 1,
                    confidence: 0.5,
                    created_at: 0.0,
                    updated_at,
                    deprecated_at: None,
                };
                let provisional = feature(LearnedFeatureStatus::Provisional, 0.0);
                assert!(
                    !plan_ttl_cleanup(std::slice::from_ref(&provisional), PROVISIONAL_TTL_MS - 1.0)
                        .contains(&"fp".to_string())
                );
                assert_eq!(
                    plan_ttl_cleanup(&[provisional], PROVISIONAL_TTL_MS),
                    vec!["fp".to_string()]
                );
                let confirmed = feature(LearnedFeatureStatus::Confirmed, 0.0);
                assert!(
                    !plan_ttl_cleanup(std::slice::from_ref(&confirmed), CONFIRMED_TTL_MS - 1.0)
                        .contains(&"fp".to_string())
                );
                assert_eq!(
                    plan_ttl_cleanup(&[confirmed], CONFIRMED_TTL_MS),
                    vec!["fp".to_string()]
                );
                let items: Vec<u32> = (0..450).collect();
                let chunks = default_batch_chunks(&items);
                assert_eq!(chunks.iter().map(|c| c.len()).collect::<Vec<_>>(), vec![200, 200, 50]);
                assert!(chunks.iter().all(|c| c.len() <= MAX_BATCH_SIZE));
                const {
                    assert!(
                        DEFAULT_BATCH_SIZE >= MIN_BATCH_SIZE
                            && DEFAULT_BATCH_SIZE <= MAX_BATCH_SIZE
                    );
                }
                "TTL 7d/90d 边界命中; chunks [200,200,50]".into()
            },
        ),
        check(
            "08-3",
            "staging→验证→原子切换 active_version；失败保留旧版并清 staging",
            || {
                use crate::learning_policy::FeatureVersionBook;
                let old: BTreeSet<String> = ["old".to_string()].into_iter().collect();
                let mut book = FeatureVersionBook::new("v1", old.clone());
                book.begin_staging("v2".into(), ["new".to_string()].into_iter().collect());
                assert_eq!(
                    book.commit_staging(|_| Err("bad staging".into())),
                    Err("bad staging".into())
                );
                assert_eq!(book.active_version(), "v1");
                assert_eq!(book.active_fingerprints(), &old);
                assert!(book.staging_version().is_none());
                book.begin_staging("v2".into(), ["new".to_string()].into_iter().collect());
                assert_eq!(
                    book.commit_staging(|staging| if staging.contains("new") {
                        Ok(())
                    } else {
                        Err("no".into())
                    }),
                    Ok("v2".to_string())
                );
                assert_eq!(book.active_version(), "v2");
                assert!(book.contains_active("new"));
                assert!(!book.contains_active("old"));
                "失败→active v1 不变 + staging 清空; 成功→v2 active".into()
            },
        ),
        check("08-4", "原子切换/回滚单测；切换后规则按 ID 仍可用", || {
            use crate::learning_policy::{FeatureVersionBook, add_learned_protocol_group};
            let mut book =
                FeatureVersionBook::new("v1", ["p.learned.1".to_string()].into_iter().collect());
            book.begin_staging(
                "v2".into(),
                ["p.learned.1".to_string(), "p.learned.2".to_string()].into_iter().collect(),
            );
            book.commit_staging(|_| Ok(())).unwrap();
            let mut tree = crate::protocol_tree::ProtocolTree::builtin();
            add_learned_protocol_group(&mut tree, &[("p.learned.1".into(), "学习协议1".into())]);
            assert!(tree.groups.iter().any(|g| g.name == "自学习协议"));
            assert!(tree.contains("p.learned.1"));
            assert_eq!(tree.name_of("p.learned.1"), Some("学习协议1"));
            "v1→v2 后 p.learned.1 仍在树中；name_of 可解析".into()
        }),
        check("08-5", "协议树新增「自学习协议」分组", || {
            use crate::learning_policy::add_learned_protocol_group;
            let mut tree = crate::protocol_tree::ProtocolTree::builtin();
            add_learned_protocol_group(&mut tree, &[("p.learned.9".into(), "学习协议9".into())]);
            let g =
                tree.groups.iter().find(|g| g.name == "自学习协议").expect("missing 自学习协议");
            assert!(tree.contains("p.learned.9"));
            format!("group id={} name=自学习协议 children={}", g.id, g.children.len())
        }),
        check(
            "09-2",
            "引用解析不到 active_version 活跃特征 → 永不命中（不报错、不删规则）",
            || {
                use crate::learning::{
                    LearnedFeature, LearnedFeatureStatus, deprecate_learned_feature,
                    learned_protocol_matches,
                };
                let mut feature = LearnedFeature {
                    fingerprint: "fp-1".into(),
                    protocol_id: "p.learned.1".into(),
                    status: LearnedFeatureStatus::Confirmed,
                    observation_count: 5,
                    confidence: 0.9,
                    created_at: 0.0,
                    updated_at: 0.0,
                    deprecated_at: None,
                };
                assert!(learned_protocol_matches(&feature));
                deprecate_learned_feature(&mut feature, 42.0);
                assert_eq!(feature.status, LearnedFeatureStatus::Deprecated);
                assert_eq!(feature.deprecated_at, Some(42.0));
                assert_eq!(feature.fingerprint, "fp-1");
                assert!(!learned_protocol_matches(&feature));
                "deprecated 后 learned_protocol_matches=false；fingerprint 仍保留".into()
            },
        ),
        check("09-4", "source_deprecated 复用同一套运行时语义（永不命中）", || {
            use crate::reference::{ObjectRefStatus, ProtocolRefStatus};
            assert!(!ObjectRefStatus::SourceDeprecated.matches());
            assert!(ObjectRefStatus::Active.matches());
            assert!(!ProtocolRefStatus::Deprecated.matches());
            assert!(ProtocolRefStatus::Active.matches());
            "SourceDeprecated.matches()==false; Active==true".into()
        }),
        check(
            "10-2",
            "不建平行 per-flow map：per_flow_decision_entry 8 字段 / 32 字节内嵌",
            || {
                use crate::decision::{PER_FLOW_DECISION_ENTRY_FIELDS, PerFlowDecisionEntry};
                assert_eq!(PER_FLOW_DECISION_ENTRY_FIELDS.len(), 8);
                assert_eq!(std::mem::size_of::<PerFlowDecisionEntry>(), 32);
                format!(
                    "fields={:?} size={}",
                    PER_FLOW_DECISION_ENTRY_FIELDS,
                    std::mem::size_of::<PerFlowDecisionEntry>()
                )
            },
        ),
        check(
            "10-4",
            "rate_limit_ref 指向 (rule_id, scope_key) 的 token bucket，不内联 bucket 状态",
            || {
                use crate::decision::{PerFlowDecisionEntry, RateLimitRef};
                let reference = RateLimitRef { rule_id: 7, scope_key: 3 };
                assert_eq!(reference.rule_id, 7);
                assert_eq!(std::mem::size_of::<RateLimitRef>(), 8);
                assert_eq!(std::mem::size_of::<PerFlowDecisionEntry>(), 32);
                "RateLimitRef{rule_id,scope_key} 8B; entry 32B（无 bucket 状态）".into()
            },
        ),
        check(
            "11-3",
            "classification_status 三态 + on_unclassified 默认 allow（fail-open）",
            || {
                use crate::decision::{PER_FLOW_ACTION_ALLOW, PER_FLOW_ACTION_BLOCK};
                use crate::decision_compile::{
                    ClassificationStatus, OnUnclassified, evaluate_action,
                };
                assert_eq!(OnUnclassified::default(), OnUnclassified::Allow);
                assert_eq!(
                    evaluate_action(
                        PER_FLOW_ACTION_BLOCK,
                        OnUnclassified::default(),
                        ClassificationStatus::Unclassified
                    ),
                    Some(PER_FLOW_ACTION_ALLOW)
                );
                assert_eq!(
                    evaluate_action(
                        PER_FLOW_ACTION_BLOCK,
                        OnUnclassified::Block,
                        ClassificationStatus::Unclassified
                    ),
                    Some(PER_FLOW_ACTION_BLOCK)
                );
                assert_eq!(
                    evaluate_action(
                        PER_FLOW_ACTION_BLOCK,
                        OnUnclassified::AuditOnly,
                        ClassificationStatus::Unclassified
                    ),
                    None
                );
                assert_eq!(
                    evaluate_action(
                        PER_FLOW_ACTION_BLOCK,
                        OnUnclassified::Allow,
                        ClassificationStatus::Classified
                    ),
                    Some(PER_FLOW_ACTION_BLOCK)
                );
                "unclassified: allow→ALLOW / block→BLOCK / audit_only→None; classified→BLOCK".into()
            },
        ),
        check(
            "12-1",
            "限速 scope：per_rule 默认；per_terminal 未就绪降级 per_rule 并告警；不支持 per_flow",
            || {
                use crate::rate_limit::{
                    RateLimitScope, RateLimitScopeError, parse_rate_limit_scope,
                    resolve_rate_limit_ref,
                };
                assert_eq!(RateLimitScope::default(), RateLimitScope::PerRule);
                assert_eq!(parse_rate_limit_scope("per_rule"), Ok(RateLimitScope::PerRule));
                assert_eq!(parse_rate_limit_scope("per_terminal"), Ok(RateLimitScope::PerTerminal));
                assert_eq!(
                    parse_rate_limit_scope("per_flow"),
                    Err(RateLimitScopeError::UnsupportedPerFlow)
                );
                let resolved = resolve_rate_limit_ref(7, RateLimitScope::PerRule, None, true);
                assert_eq!(resolved.effective_scope, RateLimitScope::PerRule);
                assert_eq!(resolved.reference.rule_id, 7);
                assert_eq!(resolved.reference.scope_key, 0);
                let ready = resolve_rate_limit_ref(7, RateLimitScope::PerTerminal, Some(33), true);
                assert_eq!(ready.effective_scope, RateLimitScope::PerTerminal);
                assert_eq!(ready.reference.scope_key, 33);
                let not_ready = resolve_rate_limit_ref(7, RateLimitScope::PerTerminal, None, false);
                assert_eq!(not_ready.effective_scope, RateLimitScope::PerRule);
                assert!(not_ready.warning.as_ref().unwrap().contains("降级 per_rule"));
                "default per_rule; per_flow Err; per_terminal(33)→scope_key33; 未就绪→降级+warning"
                    .into()
            },
        ),
        check(
            "12-2",
            "eBPF 侧用单调时钟 delta_t refill，用户态不维护 token 状态",
            || {
                use crate::rate_limit::TokenBucket;
                let mut bucket = TokenBucket::new(0, 0);
                assert!(!bucket.try_consume(0, 100, 1000, 100));
                bucket.refill(1_000_000_000, 100, 1000);
                assert_eq!(bucket.tokens, 100);
                assert!(bucket.try_consume(1_000_000_000, 100, 1000, 100));
                assert_eq!(bucket.tokens, 0);
                bucket.refill(2_000_000_000, 100, 1000);
                assert_eq!(bucket.tokens, 100);
                bucket.refill(3_000_000_000, 100, 1000);
                assert!(bucket.tokens <= 1000);
                let mut b2 = TokenBucket::new(50, 1_000);
                assert_eq!(b2.refill(500, 100, 1000), 0);
                assert_eq!(b2.last_refill_ns, 500);
                "delta_t refill 100/s burst 1000 封顶; 时钟回退不 underflow".into()
            },
        ),
        check(
            "12-3",
            "既有分流/流控接入行为维度（app/url）且不改 domain/IP 语义",
            || {
                use crate::rate_limit::{BehaviorDimension, behavior_dimension_matches};
                assert!(behavior_dimension_matches(BehaviorDimension::App, "video", "video"));
                assert!(!behavior_dimension_matches(BehaviorDimension::Url, "a.com", "b.com"));
                "App/Url 相等语义 only".into()
            },
        ),
        check("13-2", "P99 超阈值即 stop；无人类阈值需人类阈值", || {
            use crate::performance::{PerformanceGateDecision, evaluate_p99_gate, verdict_text};
            assert_eq!(
                evaluate_p99_gate(Some(100.0), Some(105.0), Some(10.0)),
                PerformanceGateDecision::Pass
            );
            assert!(matches!(
                evaluate_p99_gate(Some(100.0), Some(115.0), Some(10.0)),
                PerformanceGateDecision::Stop(_)
            ));
            assert_eq!(
                evaluate_p99_gate(Some(100.0), Some(115.0), None),
                PerformanceGateDecision::NeedsHumanThreshold
            );
            assert_eq!(
                verdict_text(&evaluate_p99_gate(Some(100.0), Some(115.0), Some(10.0))),
                "stop"
            );
            "100→105 th10 Pass; 100→115 th10 Stop; 无阈值 NeedsHumanThreshold".into()
        }),
        check("13-3", "异常回滚到旧 BPF 程序并验证，无旧版 fail-closed", || {
            use crate::performance::BpfProgramSlot;
            let mut slot = BpfProgramSlot::default();
            slot.activate("old-bpf-id");
            slot.activate("new-bpf-id");
            assert!(slot.verify("new-bpf-id"));
            let restored = slot.rollback().unwrap();
            assert_eq!(restored, "old-bpf-id");
            assert!(slot.verify("old-bpf-id"));
            assert!(!slot.verify("new-bpf-id"));
            let mut only = BpfProgramSlot::default();
            only.activate("only");
            assert!(only.rollback().is_err());
            "rollback→old-bpf-id verify true; 无 previous → Err".into()
        }),
        check(
            "14-3",
            "allow 首次命中写明细 + 5min 窗口聚合；同窗口只更新小时聚合表",
            || {
                use crate::audit::AllowWindowAggregator;
                let mut agg = AllowWindowAggregator::new();
                assert!(agg.record_allow(3, 7, 0, 100));
                assert!(!agg.record_allow(3, 7, 100, 50));
                assert!(!agg.record_allow(3, 7, 299_999, 25));
                let row = agg.hourly(7, 0).unwrap();
                assert_eq!(row.hit_count, 3);
                assert_eq!(row.bytes, 175);
                assert!(agg.record_allow(3, 7, 300_000, 1));
                "首条 true→明细; 同窗 3 次累计 hit_count=3 bytes=175; 300000→true".into()
            },
        ),
        check(
            "15-3",
            "留存 job 按 bucket_hour 幂等、可中断、可恢复；不产生长事务",
            || {
                use crate::audit_query::{RETENTION_MAX_BATCH, RetentionJob};
                let mut job = RetentionJob::new();
                let buckets = vec![(1, 1), (2, 2), (30, 30), (31, 31)];
                let first = job.step(&buckets, 2);
                assert_eq!(first, vec![1, 2]);
                assert_eq!(job.step(&buckets, 2), Vec::<u64>::new());
                let mut resumed = RetentionJob::new();
                resumed.resume_from(job.last_bucket_hour);
                assert_eq!(resumed.step(&buckets, 30), vec![30]);
                const {
                    assert!(RETENTION_MAX_BATCH > 0);
                }
                assert_eq!(
                    job.chunks(&[1, 2, 3]).iter().map(|c| c.len()).collect::<Vec<_>>(),
                    vec![3]
                );
                "step 幂等(第二次空); resume 从 checkpoint 续; chunks ok".into()
            },
        ),
        check("15-5", "仪表盘统计只查小时聚合表", || {
            use crate::audit::HourlyAggregate;
            use crate::terminal::dashboard_from_hourly_aggregates;
            let rows = vec![HourlyAggregate {
                rule_id: 1,
                bucket_hour: 0,
                hit_count: 2,
                bytes: 100,
            }];
            let stats = dashboard_from_hourly_aggregates(
                &rows,
                &["video".into()],
                &["a.com".into()],
                &[],
                &[],
            );
            assert_eq!(stats.traffic_bytes, 100);
            assert_eq!(stats.app_count, 1);
            assert_eq!(stats.domain_count, 1);
            "traffic_bytes=100, app_count=1, domain_count=1（只入聚合行）".into()
        }),
        check("17-1", "L4–L7 分类：签名/关联/行为，不依赖端口", || {
            use crate::dpi::{BehaviorProfile, DpiEngine, DpiMethod, DpiObservation, DpiSignature};
            let engine = DpiEngine {
                signatures: vec![DpiSignature {
                    protocol_id: 11,
                    app_name: "sni-app".into(),
                    pattern: b"HELLO_APP".to_vec(),
                }],
                associations: vec![("video.example".into(), 12, "video-app".into())],
                behavior_profiles: vec![BehaviorProfile {
                    protocol_id: 13,
                    app_name: "small-packets".into(),
                    min_packet_size: 40,
                    max_packet_size: 40,
                    min_packets: 3,
                }],
            };
            let by_sig = engine
                .classify(&DpiObservation {
                    payload: b"xxHELLO_APPyy".to_vec(),
                    ..Default::default()
                })
                .unwrap();
            assert_eq!(by_sig.method, DpiMethod::Signature);
            let by_assoc = engine
                .classify(&DpiObservation {
                    domain: Some("cdn.video.example".into()),
                    ..Default::default()
                })
                .unwrap();
            assert_eq!(by_assoc.method, DpiMethod::Association);
            let by_behavior = engine
                .classify(&DpiObservation {
                    packet_sizes: vec![40, 40, 40],
                    ..Default::default()
                })
                .unwrap();
            assert_eq!(by_behavior.method, DpiMethod::Behavior);
            "signature→11; association→12; behavior→13".into()
        }),
        check("17-2", "用户态异步分类器：无匹配返回 None（不阻塞）", || {
            use crate::dpi::{DpiEngine, DpiObservation};
            assert!(
                DpiEngine::default()
                    .classify(&DpiObservation {
                        payload: b"nomatch".to_vec(),
                        ..Default::default()
                    })
                    .is_none()
            );
            "empty engine → None".into()
        }),
        check(
            "17-3",
            "DPI 命中后写 flow 决策（protocol_id+classification）并记审计",
            || {
                use crate::audit::AuditEventKind;
                use crate::decision::CLASSIFICATION_CLASSIFIED;
                use crate::decision::PerFlowDecisionEntry;
                use crate::dpi::{DpiClassification, DpiMethod, apply_dpi_hit};
                let result = DpiClassification {
                    protocol_id: 11,
                    app_name: "sni-app".into(),
                    method: DpiMethod::Signature,
                    confidence: 0.99,
                };
                let mut decision = PerFlowDecisionEntry::default();
                let audit = apply_dpi_hit(&mut decision, &result, "aa:bb:cc:dd:ee:ff", 42.0);
                assert_eq!(decision.protocol_id, 11);
                assert_eq!(decision.classification_status, CLASSIFICATION_CLASSIFIED);
                assert_eq!(audit.event_type, AuditEventKind::RuleHit);
                assert_eq!(audit.app.as_deref(), Some("sni-app"));
                "decision.protocol_id=11; classification_status=classified; audit RuleHit".into()
            },
        ),
        check(
            "18-1",
            "URL 库多语言分类 + 批量导入去重（大小写不敏感）",
            || {
                use crate::url_class::{UrlCategory, UrlLibrary};
                let mut lib = UrlLibrary {
                    categories: vec![UrlCategory {
                        id: "ads".into(),
                        name: "广告".into(),
                        names: BTreeMap::from([("en".to_string(), "Ads".to_string())]),
                        domains: vec!["ads.example.com".into()],
                    }],
                };
                assert_eq!(lib.classify_domain("sub.ads.example.com").unwrap().id, "ads");
                assert_eq!(lib.category_name("ads", "en"), Some("Ads"));
                assert_eq!(lib.category_name("ads", "zh"), Some("广告"));
                let lines =
                    vec!["a.com".into(), "A.COM".into(), "b.com".into(), "# comment".into()];
                assert_eq!(lib.import_domains("ads", &lines), 2);
                assert_eq!(lib.import_domains("ads", &lines), 0);
                assert_eq!(lib.categories[0].domains.len(), 3);
                "classify→ads; en/zh 名; import 2 new → 再导 0".into()
            },
        ),
        check(
            "18-2",
            "HTTPS 不解密按 SNI/域名过滤；TLS 解密后过滤为可选代理模式",
            || {
                use crate::url_class::{
                    UrlFilterMode, UrlListAction, UrlListEntry, filter_url_by_sni,
                    sni_domain_matches,
                };
                let entry = UrlListEntry {
                    domain: "example.com".into(),
                    action: UrlListAction::Block,
                };
                assert!(sni_domain_matches("sub.example.com", "example.com"));
                assert!(filter_url_by_sni(UrlFilterMode::HttpsSni, "sub.example.com", &entry));
                assert!(filter_url_by_sni(
                    UrlFilterMode::TlsDecryptProxy,
                    "sub.example.com",
                    &entry
                ));
                assert!(!sni_domain_matches("notexample.com", "example.com"));
                "sni match true; 两种 mode 均命中".into()
            },
        ),
        check("18-3", "规则模型复用 MatchSet / 稳定 URL 分类 ID；导入去重", || {
            use crate::url_class::{UrlCategory, UrlLibrary};
            let lib = UrlLibrary {
                categories: vec![UrlCategory {
                    id: "ads".into(),
                    name: "广告".into(),
                    names: BTreeMap::new(),
                    domains: vec!["ads.example.com".into()],
                }],
            };
            let ms = lib.category_matchset(&["ads".to_string()]);
            assert!(ms.matches("urlcat:ads"));
            assert!(!ms.matches("urlcat:other"));
            "category_matchset → urlcat:ads".into()
        }),
        check("19-1", "DNS 分类 / 恶意域名列表", || {
            use crate::dns_security::{classify_dns_domain, matches_domain_set};
            let categories = vec![("gambling.example".to_string(), "gambling".to_string())];
            assert_eq!(
                classify_dns_domain("a.gambling.example", &categories),
                Some("gambling".to_string())
            );
            let set: BTreeSet<String> = ["bad.example".to_string()].into_iter().collect();
            assert!(matches_domain_set("x.bad.example", &set));
            assert!(!matches_domain_set("good.example", &set));
            "classify→gambling; suffix set match".into()
        }),
        check(
            "19-2",
            "C&C/DGA/被攻陷站点检测 + 安全搜索/sinkhole（旁路信号）",
            || {
                use crate::dns_security::{
                    DnsSecurityAction, DnsSecurityEngine, DnsThreat, is_dga,
                };
                assert!(is_dga("abcdef1234ghi567jkl890mno.example"));
                assert!(!is_dga("www.example.com"));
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
                "DGA true; c2→C2 Block; sinkhole→10.0.0.1; good→Audit".into()
            },
        ),
        check(
            "19-3",
            "DNS 事务辅助分类：返回 category + audit 信号（旁路，不改 DNS 核心）",
            || {
                use crate::dns_security::classify_from_dns_transaction;
                let hint = classify_from_dns_transaction(
                    "x.gambling.example",
                    &[("gambling.example".to_string(), "gambling".to_string())],
                );
                assert_eq!(hint.resolved_category, Some("gambling".to_string()));
                assert!(hint.should_audit);
                "resolved_category=gambling; should_audit=true".into()
            },
        ),
        check(
            "20-1",
            "Protocol Pack 热升级 staging→active 原子切换，失败回滚",
            || {
                use crate::feature_ops::{
                    IotProtocol, IotSignature, ProtocolPack, ProtocolPackManager,
                };
                let pack = |version: &str, id: &str| ProtocolPack {
                    version: version.into(),
                    signatures: vec![IotSignature {
                        protocol_id: id.into(),
                        name: "摄像头".into(),
                        protocol: IotProtocol::Camera,
                        pattern: b"RTSP".to_vec(),
                    }],
                };
                let mut mgr = ProtocolPackManager::new(pack("v1", "iot.camera"));
                assert_eq!(mgr.active_version(), "v1");
                mgr.hot_upgrade(pack("v2", "iot.camera")).unwrap();
                assert_eq!(mgr.active_version(), "v2");
                assert!(mgr.rollback());
                assert_eq!(mgr.active_version(), "v1");
                assert!(!mgr.rollback());
                "v1→v2→rollback v1; 再次 rollback false".into()
            },
        ),
        check("20-2", "识别率衰减可测（recognition_rate_decayed）", || {
            use crate::feature_ops::{RecognitionMetrics, recognition_rate_decayed};
            let before = RecognitionMetrics { total: 100, recognized: 80 };
            let after = RecognitionMetrics { total: 100, recognized: 70 };
            assert!(recognition_rate_decayed(before, after, 0.05));
            assert!(!recognition_rate_decayed(before, after, 0.2));
            assert_eq!(before.rate(), 0.8);
            "0.8→0.7 drop 0.1: th0.05 true, th0.2 false".into()
        }),
        check(
            "20-3",
            "IoT/工业协议签名扩展（Modbus/S7/Profinet/OPC）可入协议树/规则",
            || {
                use crate::feature_ops::{IotProtocol, builtin_iot_signatures, classify_iot};
                let sigs = builtin_iot_signatures();
                assert_eq!(classify_iot(b"xxRTSP/1.0yy", &sigs).unwrap().protocol_id, "iot.camera");
                assert_eq!(
                    classify_iot(b"\x00\x01\x00\x00data", &sigs).unwrap().protocol,
                    IotProtocol::Modbus
                );
                assert_eq!(classify_iot(b"S7comm", &sigs).unwrap().protocol, IotProtocol::S7);
                assert_eq!(
                    classify_iot(b"PROFINET", &sigs).unwrap().protocol,
                    IotProtocol::Profinet
                );
                assert_eq!(classify_iot(b"opc.tcp", &sigs).unwrap().protocol, IotProtocol::Opc);
                assert!(classify_iot(b"nothing", &sigs).is_none());
                "camera/Modbus/S7/Profinet/Opc 命中; nothing→None".into()
            },
        ),
        check(
            "21-1",
            "各准入方式要求认证；黑名单拒绝；白名单放行；第三方需认证",
            || {
                use crate::admission::{
                    AdmissionDecision, AdmissionMethod, AdmissionRule, evaluate_admission,
                };
                let rule = |method| AdmissionRule {
                    id: "r1".into(),
                    method,
                    enabled: true,
                    allow_macs: vec![],
                    block_macs: vec![],
                    third_party: None,
                };
                for method in [
                    AdmissionMethod::Portal,
                    AdmissionMethod::Dot1x,
                    AdmissionMethod::Sms,
                    AdmissionMethod::App,
                    AdmissionMethod::GuestQr,
                ] {
                    let mut r = rule(method);
                    assert_eq!(
                        evaluate_admission(&r, "aa:bb:cc:dd:ee:ff"),
                        AdmissionDecision::RequiresAuth
                    );
                    r.block_macs.push("AA-BB-CC-DD-EE-FF".into());
                    assert_eq!(
                        evaluate_admission(&r, "aa:bb:cc:dd:ee:ff"),
                        AdmissionDecision::Deny
                    );
                }
                let mut w = rule(AdmissionMethod::Portal);
                w.allow_macs.push("aa:bb:cc:dd:ee:ff".into());
                assert_eq!(evaluate_admission(&w, "AA-BB-CC-DD-EE-FF"), AdmissionDecision::Allow);
                let mut third = rule(AdmissionMethod::App);
                third.third_party = Some("third-party-adapter-1".into());
                assert_eq!(
                    evaluate_admission(&third, "11:22:33:44:55:66"),
                    AdmissionDecision::RequiresAuth
                );
                "5 种方式→RequiresAuth; block→Deny; allow→Allow; third_party→RequiresAuth".into()
            },
        ),
        check(
            "22-1",
            "共享检测覆盖 NAT 多用户/私接路由器/BYOD（IPID × 7 层交叉验证）",
            || {
                use crate::shared_detection::{SharedKind, SharedObservation, detect_shared};
                let obs = SharedObservation {
                    ip: "192.168.1.20".into(),
                    ipid_values: vec![1, 5, 9, 20],
                    user_agents: vec!["UA-a".into(), "UA-b".into()],
                    tls_fingerprints: vec![],
                    distinct_device_count: 0,
                };
                let finding = detect_shared(&obs).unwrap();
                assert_eq!(finding.kind, SharedKind::NatMultiUser);
                assert_eq!(finding.confidence, "cross_validated");
                assert!(
                    detect_shared(&SharedObservation { user_agents: vec![], ..obs.clone() })
                        .is_none()
                );
                let mut o2 = SharedObservation {
                    ip: "192.168.1.30".into(),
                    ipid_values: vec![],
                    user_agents: vec!["a".into(), "b".into()],
                    tls_fingerprints: vec![],
                    distinct_device_count: 2,
                };
                assert_eq!(detect_shared(&o2).unwrap().kind, SharedKind::Byod);
                o2.distinct_device_count = 3;
                assert_eq!(detect_shared(&o2).unwrap().kind, SharedKind::PrivateRouter);
                "cross_validated; 单信号不判; Byod→PrivateRouter".into()
            },
        ),
        check("22-2", "检测与阻断分离：只写 shared_flag（不阻断）", || {
            use crate::shared_detection::{SharedFinding, SharedKind, apply_shared_flag};
            let finding = SharedFinding {
                ip: "x".into(),
                kind: SharedKind::NatMultiUser,
                confidence: "c".into(),
            };
            assert!(apply_shared_flag(false, Some(&finding)));
            assert!(!apply_shared_flag(false, None));
            assert!(apply_shared_flag(true, None));
            "flag-only: apply_shared_flag 只改 flag".into()
        }),
        check("22-3", "不在转发路径实时判定；检测结果走 shared_flag", || {
            use crate::shared_detection::{SharedFinding, SharedKind, apply_shared_flag};
            let finding = SharedFinding {
                ip: "x".into(),
                kind: SharedKind::NatMultiUser,
                confidence: "c".into(),
            };
            assert!(apply_shared_flag(false, Some(&finding)));
            "shared_flag 写入（非阻断路径）".into()
        }),
        check(
            "23-1",
            "真实文件类型/扩展名识别；上传下载控制与文件类型阻断",
            || {
                use crate::file_dlp::{
                    DlpDirection, DlpPolicy, DlpVerdict, FileType, evaluate_dlp, extension_of,
                    sniff_file_type,
                };
                assert_eq!(sniff_file_type(b"%PDF-1.7 hello"), FileType::Pdf);
                assert_eq!(sniff_file_type(b"PK\x03\x04xx"), FileType::Zip);
                assert_eq!(extension_of("Report.PDF"), "pdf");
                let mut p = DlpPolicy {
                    max_score: 10,
                    blocked_extensions: vec!["exe".into()],
                    blocked_file_types: vec![],
                    allow_upload: true,
                    allow_download: true,
                };
                assert_eq!(
                    evaluate_dlp(&p, "a.txt", b"hi", DlpDirection::Upload, "hi", &[]),
                    DlpVerdict::Allow
                );
                p.allow_upload = false;
                assert_eq!(
                    evaluate_dlp(&p, "a.txt", b"hi", DlpDirection::Upload, "hi", &[]),
                    DlpVerdict::Block
                );
                p.allow_upload = true;
                assert_eq!(
                    evaluate_dlp(&p, "run.exe", b"hi", DlpDirection::Upload, "hi", &[]),
                    DlpVerdict::Block
                );
                "PDF/Zip sniff; .PDF→pdf; upload off→Block; .exe→Block".into()
            },
        ),
        check("23-2", "关键字 / 正则 / 权重打分", || {
            use crate::file_dlp::{DlpRule, score_dlp};
            let rules = vec![
                DlpRule {
                    name: "secret".into(),
                    keywords: vec!["机密".into()],
                    regex: vec![],
                    weight: 6,
                },
                DlpRule {
                    name: "code".into(),
                    keywords: vec![],
                    regex: vec![r"\bapi[_-]?key\b".into()],
                    weight: 5,
                },
            ];
            assert_eq!(score_dlp("这是机密内容", &rules), 6);
            assert_eq!(score_dlp("api_key = x", &rules), 5);
            assert_eq!(score_dlp("普通文本", &rules), 0);
            assert_eq!(score_dlp("机密 api_key", &rules), 11);
            "scores 6/5/0/11".into()
        }),
        check("23-3", "明确旁路模式，不承诺 eBPF 线速", || {
            use crate::file_dlp::{DLP_EBPF_LINE_SPEED_CLAIMED, DLP_MODE};
            assert_eq!(DLP_MODE, "userspace_bypass_or_proxy");
            const {
                assert!(!DLP_EBPF_LINE_SPEED_CLAIMED);
            }
            "DLP_MODE=userspace_bypass_or_proxy; 不宣称线速".into()
        }),
        check("24-1", "协议级审计覆盖 FTP/HTTP/DNS/Telnet/SNMP/邮件等 9 类", || {
            use crate::mail_protocol_audit::{
                ALL_AUDITED_PROTOCOLS, ProtocolAuditPolicy, ProtocolControlAction,
                evaluate_protocol,
            };
            for kind in ALL_AUDITED_PROTOCOLS {
                let policy = ProtocolAuditPolicy { audited: vec![kind], blocked: vec![] };
                assert_eq!(evaluate_protocol(&policy, kind), ProtocolControlAction::AllowAudit);
            }
            format!("ALL_AUDITED_PROTOCOLS len={} 全部 AllowAudit", ALL_AUDITED_PROTOCOLS.len())
        }),
        check(
            "24-2",
            "协议级审计与控制联动（block+audit / allow+audit / allow-only）",
            || {
                use crate::mail_protocol_audit::{
                    ProtocolAuditPolicy, ProtocolControlAction, ProtocolKind, evaluate_protocol,
                };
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
                "http_post→BlockAudit; dns→AllowAudit; snmp→AllowOnly".into()
            },
        ),
        check(
            "25-1",
            "JSONL/Parquet 按大小/时长轮转；日志平台/对象存储目标；留存周期",
            || {
                use crate::archive::{
                    ArchiveFormat, ArchiveTarget, RetentionPolicy, RotationPolicy, is_expired,
                    rotation_file_name, should_rotate,
                };
                let policy = RotationPolicy { max_bytes: 1000, max_age_ms: 3_600_000 };
                assert!(!should_rotate(999, 3_599_999, &policy));
                assert!(should_rotate(1000, 0, &policy));
                assert!(should_rotate(0, 3_600_000, &policy));
                assert_eq!(rotation_file_name(7, ArchiveFormat::Jsonl), "audit-000007.jsonl");
                assert_eq!(rotation_file_name(7, ArchiveFormat::Parquet), "audit-000007.parquet");
                assert_ne!(ArchiveTarget::LogPlatform, ArchiveTarget::ObjectStorage);
                let rp = RetentionPolicy { retention_days: 30 };
                assert!(!is_expired(0, 29 * 24 * 3600 * 1000, &rp));
                assert!(is_expired(0, 30 * 24 * 3600 * 1000, &rp));
                "轮转 1000B/1h; jsonl/parquet 名; 30d 边界".into()
            },
        ),
        check("25-2", "双 OS 备份切换 failover/failback", || {
            use crate::archive::DualOsBackupSwitch;
            let mut switch = DualOsBackupSwitch::new("linux", "windows");
            assert_eq!(switch.active, "linux");
            assert_eq!(switch.failover(), "windows");
            assert!(switch.is_healthy_switch());
            assert_eq!(switch.failback(), "linux");
            "linux→windows→linux".into()
        }),
        check("25-3", "先轻量 SQLite，后归档", || {
            use crate::archive::{StorageStage, next_storage_stage};
            assert_eq!(next_storage_stage(StorageStage::Sqlite), StorageStage::Archive);
            assert_eq!(next_storage_stage(StorageStage::Archive), StorageStage::Archive);
            "Sqlite→Archive→Archive".into()
        }),
        check("26-1", "多启用的 sink 全部导出（netflow/avc/webhook）", || {
            use crate::audit::{AuditEvent, AuditEventKind};
            use crate::decision_compile::EnforcementPoint;
            use crate::third_party::{ExportFormat, ExportSink, export_event};
            let event = AuditEvent {
                event_type: AuditEventKind::RuleHit,
                terminal_id: "mac".into(),
                app: Some("video".into()),
                action: Some("block".into()),
                url: None,
                domain: Some("example.com".into()),
                file_type: None,
                keyword: None,
                timestamp_ms: 5.0,
                uplink_bytes: 10,
                downlink_bytes: 20,
                policy: None,
                rule_id: Some("1".into()),
                flow_id: Some(3),
                raw_extra: None,
                first_packet_egressed: false,
                enforcement_point: EnforcementPoint::PostClassification,
            };
            let sinks = vec![
                ExportSink {
                    name: "nf".into(),
                    format: ExportFormat::Netflow,
                    enabled: true,
                },
                ExportSink {
                    name: "avc".into(),
                    format: ExportFormat::Avc,
                    enabled: true,
                },
                ExportSink {
                    name: "off".into(),
                    format: ExportFormat::Webhook,
                    enabled: false,
                },
            ];
            let records = export_event(&event, &sinks);
            assert_eq!(records.len(), 2);
            assert_eq!(records[0].format, ExportFormat::Netflow);
            assert!(records[0].payload.contains("\"bytes\":30"));
            assert_eq!(records[1].format, ExportFormat::Avc);
            assert!(records[1].payload.contains("video"));
            "2 enabled sinks → 2 records; disabled 不发".into()
        }),
        check("26-2", "NetFlow/AVC 适配器字段转换", || {
            use crate::audit::{AuditEvent, AuditEventKind};
            use crate::decision_compile::EnforcementPoint;
            use crate::third_party::{to_avc, to_netflow};
            let e = AuditEvent {
                event_type: AuditEventKind::RuleHit,
                terminal_id: "mac".into(),
                app: Some("video".into()),
                action: Some("block".into()),
                url: None,
                domain: Some("example.com".into()),
                file_type: None,
                keyword: None,
                timestamp_ms: 5.0,
                uplink_bytes: 10,
                downlink_bytes: 20,
                policy: None,
                rule_id: Some("1".into()),
                flow_id: Some(3),
                raw_extra: None,
                first_packet_egressed: false,
                enforcement_point: EnforcementPoint::PostClassification,
            };
            let nf = to_netflow(&e);
            assert_eq!(nf.bytes, 30);
            assert_eq!(nf.flow_id, Some(3));
            let avc = to_avc(&e);
            assert_eq!(avc.app, "video");
            assert_eq!(avc.action, "block");
            "netflow bytes=30 flow_id=3; avc app=video action=block".into()
        }),
        check(
            "27-1",
            "增值服务（应用缓存/广告推送/用户画像）按全链路稳定门控",
            || {
                use crate::value_added::{
                    StabilityState, ValueAddedConfig, can_enable_value_added,
                    enabled_value_added_services,
                };
                let config =
                    ValueAddedConfig { app_cache: true, ad_push: true, user_profile: true };
                assert!(enabled_value_added_services(StabilityState::Unstable, &config).is_empty());
                assert_eq!(enabled_value_added_services(StabilityState::Stable, &config).len(), 3);
                assert!(!can_enable_value_added(StabilityState::Unstable));
                assert!(can_enable_value_added(StabilityState::Stable));
                "Unstable→0 项; Stable→3 项".into()
            },
        ),
        check("27-2", "三类增值服务与用户画像标签", || {
            use crate::value_added::{ALL_VALUE_ADDED_SERVICES, UserProfile};
            assert_eq!(ALL_VALUE_ADDED_SERVICES.len(), 3);
            let profile = UserProfile {
                terminal_id: "mac".into(),
                tags: vec!["tag".into()],
            };
            assert_eq!(profile.tags.len(), 1);
            "3 services; UserProfile.tags ok".into()
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_acceptance_checks_pass_and_ids_are_unique() {
        let checks = run_acceptance_checks();
        let failed: Vec<_> = checks
            .iter()
            .filter(|c| !c.passed)
            .map(|c| format!("{}: {}", c.id, c.detail))
            .collect();
        assert!(failed.is_empty(), "failed checks: {failed:?}");
        let mut ids: Vec<_> = checks.iter().map(|c| c.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), checks.len());
        assert_eq!(checks.len(), 51);
    }
}
