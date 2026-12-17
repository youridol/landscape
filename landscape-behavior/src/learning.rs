use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const DEFAULT_AGGREGATE_WINDOW_MS: u64 = 30_000;
pub const DEFAULT_COOLDOWN_MS: u64 = 600_000;
pub const DEFAULT_SAMPLE_THRESHOLD: u32 = 3;
pub const DEFAULT_COOLDOWN_CAPACITY: usize = 4096;

/// 30s 内存聚合的键：`(terminal_id, app_guess, domain, url_category)`。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObservationKey {
    pub terminal_id: String,
    pub app_guess: String,
    pub domain: String,
    pub url_category: String,
}

impl ObservationKey {
    pub fn canonical(&self) -> String {
        format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}",
            self.terminal_id, self.app_guess, self.domain, self.url_category
        )
    }
}

pub fn learned_feature_fingerprint(key: &ObservationKey) -> String {
    blake3::hash(key.canonical().as_bytes()).to_hex().to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservationAggregate {
    pub key: ObservationKey,
    pub sample_count: u32,
    pub bytes: u64,
}

#[derive(Debug, Clone)]
struct Bucket {
    sample_count: u32,
    bytes: u64,
    last_seen_ms: u64,
}

/// 30s 内存聚合窗口：滑动 TTL 从 `last_seen_ms` 起算；只做内存操作，不逐条落库。
#[derive(Debug, Clone)]
pub struct ObservationWindow {
    window_ms: u64,
    buckets: HashMap<ObservationKey, Bucket>,
}

impl Default for ObservationWindow {
    fn default() -> Self {
        Self::new(DEFAULT_AGGREGATE_WINDOW_MS)
    }
}

impl ObservationWindow {
    pub fn new(window_ms: u64) -> Self {
        Self { window_ms, buckets: HashMap::new() }
    }

    /// 内存里累加；不访问数据库（旁路不阻塞转发）。
    pub fn observe(&mut self, key: ObservationKey, bytes: u64, now_ms: u64) {
        let bucket = self.buckets.entry(key).or_insert(Bucket {
            sample_count: 0,
            bytes: 0,
            last_seen_ms: now_ms,
        });
        bucket.sample_count += 1;
        bucket.bytes = bucket.bytes.saturating_add(bytes);
        bucket.last_seen_ms = now_ms;
    }

    /// 只吐出过期的聚合，一条聚合=一次批量写入的输入，不返回逐条观测。
    pub fn drain_ready(&mut self, now_ms: u64) -> Vec<ObservationAggregate> {
        let window_ms = self.window_ms;
        let ready: Vec<ObservationKey> = self
            .buckets
            .iter()
            .filter(|(_, bucket)| now_ms >= bucket.last_seen_ms.saturating_add(window_ms))
            .map(|(key, _)| key.clone())
            .collect();
        let mut out = Vec::new();
        for key in ready {
            if let Some(bucket) = self.buckets.remove(&key) {
                out.push(ObservationAggregate {
                    key,
                    sample_count: bucket.sample_count,
                    bytes: bucket.bytes,
                });
            }
        }
        out.sort_by_key(|a| a.key.canonical());
        out
    }

    pub fn len(&self) -> usize {
        self.buckets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }
}

/// Bloom/LRU 冷却窗口：同指纹默认 10 分钟内只接受一次观测。
#[derive(Debug, Clone)]
pub struct CooldownCache {
    cooldown_ms: u64,
    capacity: usize,
    seen: HashMap<String, u64>,
}

impl Default for CooldownCache {
    fn default() -> Self {
        Self::new(DEFAULT_COOLDOWN_MS, DEFAULT_COOLDOWN_CAPACITY)
    }
}

impl CooldownCache {
    pub fn new(cooldown_ms: u64, capacity: usize) -> Self {
        Self { cooldown_ms, capacity, seen: HashMap::new() }
    }

    pub fn should_refresh(&mut self, fingerprint: &str, now_ms: u64) -> bool {
        if let Some(last) = self.seen.get(fingerprint).copied() {
            if now_ms < last.saturating_add(self.cooldown_ms) {
                return false;
            }
            self.seen.insert(fingerprint.to_string(), now_ms);
            return true;
        }
        if self.seen.len() >= self.capacity
            && let Some(oldest) =
                self.seen.iter().min_by_key(|(_, ts)| **ts).map(|(k, _)| k.clone())
        {
            self.seen.remove(&oldest);
        }
        self.seen.insert(fingerprint.to_string(), now_ms);
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum LearnedFeatureStatus {
    Provisional,
    Confirmed,
    Deprecated,
}

impl LearnedFeatureStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Provisional => "provisional",
            Self::Confirmed => "confirmed",
            Self::Deprecated => "deprecated",
        }
    }

    pub fn from_db(text: &str) -> Option<Self> {
        match text {
            "provisional" => Some(Self::Provisional),
            "confirmed" => Some(Self::Confirmed),
            "deprecated" => Some(Self::Deprecated),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LearnedFeature {
    pub fingerprint: String,
    pub protocol_id: String,
    pub status: LearnedFeatureStatus,
    pub observation_count: u32,
    pub confidence: f64,
    pub created_at: f64,
    pub updated_at: f64,
    pub deprecated_at: Option<f64>,
}

/// 记一次观测：达到默认阈值 3–5 的 `provisional` 晋升 `confirmed`。
pub fn record_observation(feature: &mut LearnedFeature, now_ms: f64, threshold: u32) -> bool {
    feature.observation_count = feature.observation_count.saturating_add(1);
    feature.updated_at = now_ms;
    if feature.status == LearnedFeatureStatus::Provisional && feature.observation_count >= threshold
    {
        feature.status = LearnedFeatureStatus::Confirmed;
        return true;
    }
    false
}

/// `provisional` 不参与策略；只有 `confirmed` 可以参与。
pub fn policy_eligible(status: LearnedFeatureStatus) -> bool {
    status == LearnedFeatureStatus::Confirmed
}

/// 软删除：不物理删行，`status = deprecated`，保留 `fingerprint` / `protocol_id` / `deprecated_at`。
pub fn deprecate_learned_feature(feature: &mut LearnedFeature, now_ms: f64) {
    feature.status = LearnedFeatureStatus::Deprecated;
    feature.deprecated_at = Some(now_ms);
}

/// 淘汰的引用降级为永不命中（不报错、不删规则）。
pub fn learned_protocol_matches(feature: &LearnedFeature) -> bool {
    feature.status == LearnedFeatureStatus::Confirmed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(domain: &str) -> ObservationKey {
        ObservationKey {
            terminal_id: "aa:bb:cc:dd:ee:ff".into(),
            app_guess: "video".into(),
            domain: domain.into(),
            url_category: "video".into(),
        }
    }

    #[test]
    fn aggregate_window_holds_30s_and_emits_one_aggregate_not_100_rows() {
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
    }

    #[test]
    fn sliding_ttl_is_extended_by_new_observations() {
        let mut window = ObservationWindow::default();
        window.observe(key("example.com"), 1, 0);
        window.observe(key("example.com"), 1, 29_000);
        assert!(window.drain_ready(30_000).is_empty());
        assert_eq!(window.drain_ready(59_000).len(), 1);
    }

    #[test]
    fn blake3_fingerprint_is_stable_and_differs_by_key() {
        let a = learned_feature_fingerprint(&key("example.com"));
        let b = learned_feature_fingerprint(&key("example.com"));
        let c = learned_feature_fingerprint(&key("other.com"));
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
        assert_ne!(a, c);
    }

    #[test]
    fn cooldown_window_defaults_to_10_minutes() {
        let mut cooldown = CooldownCache::default();
        let fp = learned_feature_fingerprint(&key("example.com"));
        assert!(cooldown.should_refresh(&fp, 0));
        assert!(!cooldown.should_refresh(&fp, 1));
        assert!(!cooldown.should_refresh(&fp, 599_999));
        assert!(cooldown.should_refresh(&fp, 600_000));
    }

    #[test]
    fn provisional_reaches_threshold_and_is_not_policy_eligible_until_confirmed() {
        let mut feature = LearnedFeature {
            fingerprint: learned_feature_fingerprint(&key("example.com")),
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
    }

    #[test]
    fn lru_cooldown_evicts_oldest_at_capacity() {
        let mut cooldown = CooldownCache::new(600_000, 2);
        assert!(cooldown.should_refresh("a", 0));
        assert!(cooldown.should_refresh("b", 1));
        assert!(cooldown.should_refresh("c", 2));
        assert!(cooldown.should_refresh("a", 3));
    }
}
