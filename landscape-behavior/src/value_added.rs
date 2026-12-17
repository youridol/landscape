use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueAddedService {
    AppCache,
    AdPush,
    UserProfile,
}

pub const ALL_VALUE_ADDED_SERVICES: [ValueAddedService; 3] =
    [ValueAddedService::AppCache, ValueAddedService::AdPush, ValueAddedService::UserProfile];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StabilityState {
    Unstable,
    Stable,
}

/// 增值营销只能在「全链路稳定后」实施。
pub fn can_enable_value_added(state: StabilityState) -> bool {
    state == StabilityState::Stable
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueAddedConfig {
    pub app_cache: bool,
    pub ad_push: bool,
    pub user_profile: bool,
}

pub fn enabled_value_added_services(
    state: StabilityState,
    config: &ValueAddedConfig,
) -> Vec<ValueAddedService> {
    if !can_enable_value_added(state) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if config.app_cache {
        out.push(ValueAddedService::AppCache);
    }
    if config.ad_push {
        out.push(ValueAddedService::AdPush);
    }
    if config.user_profile {
        out.push(ValueAddedService::UserProfile);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub terminal_id: String,
    pub tags: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_added_services_are_gated_on_full_chain_stability() {
        let config = ValueAddedConfig { app_cache: true, ad_push: true, user_profile: true };
        assert!(enabled_value_added_services(StabilityState::Unstable, &config).is_empty());
        assert_eq!(enabled_value_added_services(StabilityState::Stable, &config).len(), 3);
        assert!(!can_enable_value_added(StabilityState::Unstable));
        assert!(can_enable_value_added(StabilityState::Stable));
    }

    #[test]
    fn covers_all_three_value_added_services_and_user_profile_tags() {
        assert_eq!(ALL_VALUE_ADDED_SERVICES.len(), 3);
        let profile = UserProfile {
            terminal_id: "mac".into(),
            tags: vec!["tag".into()],
        };
        assert_eq!(profile.tags.len(), 1);
    }
}
