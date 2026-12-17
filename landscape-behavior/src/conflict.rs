use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::policy::MatchSet;

/// 一条 `acl_l7` 规则参与冲突检测所需的最小视图。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictCandidate {
    pub id: String,
    pub enable: bool,
    pub prio: u32,
    pub match_set: MatchSet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AclL7Conflict {
    pub rule_ids: Vec<String>,
    pub reason: String,
}

/// 两个 MatchSet 是否存在交集；空 MatchSet 表示任意，与任何 MatchSet 都重叠。
pub fn matchset_overlaps(a: &MatchSet, b: &MatchSet) -> bool {
    if a.is_any() || b.is_any() {
        return true;
    }
    a.custom.iter().any(|entry| b.custom.contains(entry) || b.object.contains(entry))
        || a.object.iter().any(|entry| b.custom.contains(entry) || b.object.contains(entry))
}

/// 冲突规则：同为启用规则，`prio` 相同且 MatchSet 可能重叠 —— 优先级升序首个命中不再确定。
pub fn detect_acl_l7_conflicts(rules: &[ConflictCandidate]) -> Vec<AclL7Conflict> {
    let enabled: Vec<&ConflictCandidate> = rules.iter().filter(|rule| rule.enable).collect();
    let mut conflicts = Vec::new();
    for (i, left) in enabled.iter().enumerate() {
        for right in enabled.iter().skip(i + 1) {
            if left.prio == right.prio && matchset_overlaps(&left.match_set, &right.match_set) {
                let mut rule_ids = vec![left.id.clone(), right.id.clone()];
                rule_ids.sort();
                rule_ids.dedup();
                conflicts.push(AclL7Conflict { rule_ids, reason: "same_prio_overlap".into() });
            }
        }
    }
    conflicts.sort_by(|a, b| a.rule_ids.cmp(&b.rule_ids).then_with(|| a.reason.cmp(&b.reason)));
    conflicts
}

pub fn conflict_ids(conflicts: &[AclL7Conflict]) -> Vec<String> {
    conflicts
        .iter()
        .flat_map(|c| c.rule_ids.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, prio: u32, custom: &[&str]) -> ConflictCandidate {
        ConflictCandidate {
            id: id.to_string(),
            enable: true,
            prio,
            match_set: MatchSet {
                custom: custom.iter().map(|s| s.to_string()).collect(),
                object: vec![],
            },
        }
    }

    #[test]
    fn same_prio_overlapping_rules_conflict() {
        let rules =
            vec![candidate("a", 10, &["example.com"]), candidate("b", 10, &["example.com"])];
        let conflicts = detect_acl_l7_conflicts(&rules);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].rule_ids, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(conflicts[0].reason, "same_prio_overlap");
    }

    #[test]
    fn different_prio_or_disjoint_matchsets_do_not_conflict() {
        assert!(
            detect_acl_l7_conflicts(&[candidate("a", 10, &["x"]), candidate("b", 20, &["x"]),])
                .is_empty()
        );
        assert!(
            detect_acl_l7_conflicts(&[candidate("a", 10, &["x"]), candidate("b", 10, &["y"]),])
                .is_empty()
        );
        let mut disabled = candidate("b", 10, &["x"]);
        disabled.enable = false;
        assert!(detect_acl_l7_conflicts(&[candidate("a", 10, &["x"]), disabled]).is_empty());
    }

    #[test]
    fn empty_matchset_is_any_and_overlaps_anything() {
        let any = candidate("any", 5, &[]);
        let other = candidate("other", 5, &["x"]);
        assert!(matchset_overlaps(&any.match_set, &other.match_set));
        let conflicts = detect_acl_l7_conflicts(&[any, other]);
        assert_eq!(conflict_ids(&conflicts), vec!["any".to_string(), "other".to_string()]);
    }
}
