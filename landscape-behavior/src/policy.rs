use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MatchSet {
    #[serde(default)]
    pub custom: Vec<String>,
    #[serde(default)]
    pub object: Vec<String>,
}

impl MatchSet {
    pub fn is_any(&self) -> bool {
        self.custom.is_empty() && self.object.is_empty()
    }

    pub fn matches(&self, candidate: &str) -> bool {
        self.is_any()
            || self.custom.iter().any(|entry| entry == candidate)
            || self.object.iter().any(|entry| entry == candidate)
    }

    pub fn normalized(&self) -> Self {
        let mut custom = self.custom.clone();
        custom.sort();
        custom.dedup();
        let mut object = self.object.clone();
        object.sort();
        object.dedup();
        Self { custom, object }
    }
}

pub fn canonical_matchset(matchset: &MatchSet) -> String {
    serde_json::to_string(&matchset.normalized()).expect("matchset is serializable")
}

pub fn matchset_fingerprint(matchset: &MatchSet) -> String {
    blake3::hash(canonical_matchset(matchset).as_bytes()).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_matchset_matches_anything() {
        assert!(MatchSet::default().is_any());
        assert!(MatchSet::default().matches("anything"));
    }

    #[test]
    fn custom_and_object_are_a_union() {
        let matchset = MatchSet { custom: vec!["a".into()], object: vec!["b".into()] };
        assert!(matchset.matches("a"));
        assert!(matchset.matches("b"));
        assert!(!matchset.matches("c"));
    }

    #[test]
    fn canonical_matchset_is_order_independent() {
        let first = MatchSet {
            custom: vec!["b".into(), "a".into(), "a".into()],
            object: vec!["y".into(), "x".into()],
        };
        let second = MatchSet {
            custom: vec!["a".into(), "b".into()],
            object: vec!["x".into(), "y".into()],
        };
        assert_eq!(canonical_matchset(&first), canonical_matchset(&second));
        assert_eq!(matchset_fingerprint(&first), matchset_fingerprint(&second));
    }

    #[test]
    fn canonical_matchset_matches_the_shared_frontend_fixture() {
        let matchset = MatchSet {
            custom: vec!["b".into(), "a".into(), "a".into()],
            object: vec!["y".into(), "x".into()],
        };
        assert_eq!(canonical_matchset(&matchset), r#"{"custom":["a","b"],"object":["x","y"]}"#);
    }

    #[test]
    fn fingerprint_changes_when_representation_changes() {
        let first = MatchSet { custom: vec!["a".into()], object: vec![] };
        let second = MatchSet {
            custom: vec!["a".into(), "b".into()],
            object: vec![],
        };
        assert_ne!(matchset_fingerprint(&first), matchset_fingerprint(&second));
    }
}
