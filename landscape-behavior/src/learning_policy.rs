use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::learning::{LearnedFeature, LearnedFeatureStatus};
use crate::protocol_tree::{ProtocolNode, ProtocolTree};

pub const PROVISIONAL_TTL_MS: f64 = 7.0 * 24.0 * 3600.0 * 1000.0;
pub const CONFIRMED_TTL_MS: f64 = 90.0 * 24.0 * 3600.0 * 1000.0;
pub const MIN_BATCH_SIZE: usize = 100;
pub const MAX_BATCH_SIZE: usize = 500;
pub const DEFAULT_BATCH_SIZE: usize = 200;
pub const LEARNED_PROTOCOL_GROUP_ID: &str = "g.learned";
pub const LEARNED_PROTOCOL_GROUP_NAME: &str = "自学习协议";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum FeatureClass {
    App,
    Domain,
    Protocol,
}

impl FeatureClass {
    pub fn hard_cap(self) -> usize {
        match self {
            FeatureClass::App => 512,
            FeatureClass::Domain => 2048,
            FeatureClass::Protocol => 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaCandidate {
    pub id: String,
    pub class: FeatureClass,
    pub confidence: f64,
    pub observation_count: u32,
    pub updated_at: f64,
}

/// 淘汰分数 `confidence × observation_count / age`；分数最低的先淘汰。
pub fn eviction_score(candidate: &QuotaCandidate, now_ms: f64) -> f64 {
    let age = (now_ms - candidate.updated_at).max(1.0);
    candidate.confidence * candidate.observation_count as f64 / age
}

/// 每类硬上限：满额按 `confidence × observation_count / age` 淘汰尾部，返回被淘汰的 id。
pub fn enforce_hard_cap(candidates: &mut Vec<QuotaCandidate>, now_ms: f64) -> Vec<String> {
    let mut evicted = Vec::new();
    for class in [FeatureClass::App, FeatureClass::Domain, FeatureClass::Protocol] {
        let mut members: Vec<usize> = candidates
            .iter()
            .enumerate()
            .filter(|(_, item)| item.class == class)
            .map(|(i, _)| i)
            .collect();
        let cap = class.hard_cap();
        if members.len() <= cap {
            continue;
        }
        members.sort_by(|&a, &b| {
            eviction_score(&candidates[a], now_ms)
                .partial_cmp(&eviction_score(&candidates[b], now_ms))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| candidates[a].id.cmp(&candidates[b].id))
        });
        let remove_count = members.len() - cap;
        let mut to_remove: Vec<usize> = members[..remove_count].to_vec();
        to_remove.sort_unstable_by(|a, b| b.cmp(a));
        for index in to_remove {
            evicted.push(candidates.remove(index).id);
        }
    }
    evicted
}

/// `provisional` 7 天、`confirmed` 90 天无更新清理；返回应清理的 fingerprint。
pub fn plan_ttl_cleanup(features: &[LearnedFeature], now_ms: f64) -> Vec<String> {
    features
        .iter()
        .filter(|feature| match feature.status {
            LearnedFeatureStatus::Provisional => now_ms - feature.updated_at >= PROVISIONAL_TTL_MS,
            LearnedFeatureStatus::Confirmed => now_ms - feature.updated_at >= CONFIRMED_TTL_MS,
            LearnedFeatureStatus::Deprecated => false,
        })
        .map(|feature| feature.fingerprint.clone())
        .collect()
}

pub fn batch_chunks<T>(items: &[T], batch_size: usize) -> Vec<&[T]> {
    if batch_size == 0 {
        return Vec::new();
    }
    items.chunks(batch_size).collect()
}

/// 批量写入 100–500 条/批；默认 200 条/批。
pub fn default_batch_chunks<T>(items: &[T]) -> Vec<&[T]> {
    batch_chunks(items, DEFAULT_BATCH_SIZE)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagingSet {
    pub version: String,
    pub fingerprints: BTreeSet<String>,
}

/// 特征库 active_version：staging 集合 → 验证 → 原子切换；失败保留旧版本并清理 staging。
#[derive(Debug, Clone)]
pub struct FeatureVersionBook {
    active_version: String,
    active: BTreeSet<String>,
    versions: BTreeMap<String, BTreeSet<String>>,
    staging: Option<StagingSet>,
}

impl FeatureVersionBook {
    pub fn new(active_version: &str, active: BTreeSet<String>) -> Self {
        let mut versions = BTreeMap::new();
        versions.insert(active_version.to_string(), active.clone());
        Self {
            active_version: active_version.to_string(),
            active,
            versions,
            staging: None,
        }
    }

    pub fn active_version(&self) -> &str {
        &self.active_version
    }

    pub fn active_fingerprints(&self) -> &BTreeSet<String> {
        &self.active
    }

    pub fn contains_active(&self, fingerprint: &str) -> bool {
        self.active.contains(fingerprint)
    }

    pub fn staging_version(&self) -> Option<&str> {
        self.staging.as_ref().map(|staging| staging.version.as_str())
    }

    pub fn begin_staging(&mut self, version: String, fingerprints: BTreeSet<String>) {
        self.staging = Some(StagingSet { version, fingerprints });
    }

    pub fn abort_staging(&mut self) {
        self.staging = None;
    }

    pub fn commit_staging(
        &mut self,
        validate: impl FnOnce(&BTreeSet<String>) -> Result<(), String>,
    ) -> Result<String, String> {
        let Some(staging) = self.staging.take() else {
            return Err("no staging set".into());
        };
        match validate(&staging.fingerprints) {
            Ok(()) => {
                self.active_version = staging.version.clone();
                self.active = staging.fingerprints.clone();
                self.versions.insert(staging.version.clone(), staging.fingerprints);
                Ok(self.active_version.clone())
            }
            Err(error) => Err(error),
        }
    }
}

/// 协议树新增「自学习协议」分组：学习到的 protocol_id → name 挂到该分组下。
pub fn add_learned_protocol_group(tree: &mut ProtocolTree, learned: &[(String, String)]) {
    tree.groups.retain(|group| group.id != LEARNED_PROTOCOL_GROUP_ID);
    tree.groups.push(ProtocolNode {
        id: LEARNED_PROTOCOL_GROUP_ID.to_string(),
        name: LEARNED_PROTOCOL_GROUP_NAME.to_string(),
        children: learned
            .iter()
            .map(|(id, name)| ProtocolNode {
                id: id.clone(),
                name: name.clone(),
                children: vec![],
            })
            .collect(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, class: FeatureClass, confidence: f64, count: u32) -> QuotaCandidate {
        QuotaCandidate {
            id: id.into(),
            class,
            confidence,
            observation_count: count,
            updated_at: 0.0,
        }
    }

    #[test]
    fn hard_caps_per_class_and_tail_eviction_by_score() {
        let mut app: Vec<QuotaCandidate> =
            (0..512).map(|i| candidate(&format!("a{i}"), FeatureClass::App, 1.0, 1)).collect();
        app.push(candidate("tail", FeatureClass::App, 0.01, 1));
        let evicted = enforce_hard_cap(&mut app, 1.0);
        assert_eq!(evicted, vec!["tail".to_string()]);
        assert_eq!(app.len(), 512);
        assert_eq!(FeatureClass::Domain.hard_cap(), 2048);
        assert_eq!(FeatureClass::Protocol.hard_cap(), 256);
    }

    #[test]
    fn ttl_cleans_provisional_7d_and_confirmed_90d() {
        let feature = |status, updated_at| LearnedFeature {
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
            !plan_ttl_cleanup(&[provisional.clone()], PROVISIONAL_TTL_MS - 1.0)
                .contains(&"fp".to_string())
        );
        assert_eq!(plan_ttl_cleanup(&[provisional], PROVISIONAL_TTL_MS), vec!["fp".to_string()]);
        let confirmed = feature(LearnedFeatureStatus::Confirmed, 0.0);
        assert!(
            !plan_ttl_cleanup(&[confirmed.clone()], CONFIRMED_TTL_MS - 1.0)
                .contains(&"fp".to_string())
        );
        assert_eq!(plan_ttl_cleanup(&[confirmed], CONFIRMED_TTL_MS), vec!["fp".to_string()]);
    }

    #[test]
    fn batch_chunks_are_100_to_500_and_default_200() {
        let items: Vec<u32> = (0..450).collect();
        let chunks = default_batch_chunks(&items);
        assert_eq!(chunks.iter().map(|c| c.len()).collect::<Vec<_>>(), vec![200, 200, 50]);
        assert!(chunks.iter().all(|c| c.len() <= MAX_BATCH_SIZE));
        assert!(DEFAULT_BATCH_SIZE >= MIN_BATCH_SIZE && DEFAULT_BATCH_SIZE <= MAX_BATCH_SIZE);
    }

    #[test]
    fn staging_switch_is_atomic_and_failure_keeps_old_version_and_clears_staging() {
        let old: BTreeSet<String> = ["old".to_string()].into_iter().collect();
        let mut book = FeatureVersionBook::new("v1", old.clone());
        book.begin_staging("v2".into(), ["new".to_string()].into_iter().collect());
        assert_eq!(book.commit_staging(|_| Err("bad staging".into())), Err("bad staging".into()));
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
    }

    #[test]
    fn learned_protocol_group_is_added_and_ids_still_resolve_after_version_switch() {
        let mut book =
            FeatureVersionBook::new("v1", ["p.learned.1".to_string()].into_iter().collect());
        book.begin_staging(
            "v2".into(),
            ["p.learned.1".to_string(), "p.learned.2".to_string()].into_iter().collect(),
        );
        book.commit_staging(|_| Ok(())).unwrap();

        let mut tree = ProtocolTree::builtin();
        add_learned_protocol_group(&mut tree, &[("p.learned.1".into(), "学习协议1".into())]);
        assert!(tree.groups.iter().any(|g| g.name == "自学习协议"));
        assert!(tree.contains("p.learned.1"));
        assert_eq!(tree.name_of("p.learned.1"), Some("学习协议1"));
    }

    #[test]
    fn deprecated_feature_is_soft_deleted_and_never_matches() {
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
        assert!(crate::learning::learned_protocol_matches(&feature));
        crate::learning::deprecate_learned_feature(&mut feature, 42.0);
        assert_eq!(feature.status, LearnedFeatureStatus::Deprecated);
        assert_eq!(feature.deprecated_at, Some(42.0));
        assert_eq!(feature.fingerprint, "fp-1");
        assert_eq!(feature.protocol_id, "p.learned.1");
        assert!(!crate::learning::learned_protocol_matches(&feature));
    }

    #[test]
    fn source_deprecated_uses_the_same_never_match_semantics() {
        assert!(!crate::reference::ObjectRefStatus::SourceDeprecated.matches());
        assert!(crate::reference::ObjectRefStatus::Active.matches());
        assert!(!crate::reference::ProtocolRefStatus::Deprecated.matches());
        assert!(crate::reference::ProtocolRefStatus::Active.matches());
    }
}
