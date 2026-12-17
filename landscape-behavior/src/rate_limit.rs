use serde::{Deserialize, Serialize};

use crate::decision::RateLimitRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RateLimitScope {
    #[default]
    PerRule,
    PerTerminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitScopeError {
    UnsupportedPerFlow,
    Unknown,
}

pub fn parse_rate_limit_scope(value: &str) -> Result<RateLimitScope, RateLimitScopeError> {
    match value {
        "per_rule" => Ok(RateLimitScope::PerRule),
        "per_terminal" => Ok(RateLimitScope::PerTerminal),
        "per_flow" => Err(RateLimitScopeError::UnsupportedPerFlow),
        _ => Err(RateLimitScopeError::Unknown),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRateLimit {
    pub effective_scope: RateLimitScope,
    pub reference: RateLimitRef,
    pub warning: Option<String>,
}

/// 限速 key：`per_rule`（默认，scope_key 固定 0）或 `per_terminal`（scope_key = terminal_id）。
/// `per_terminal` 的终端标识未就绪时降级 `per_rule` 并给出告警。
pub fn resolve_rate_limit_ref(
    rule_id: u32,
    scope: RateLimitScope,
    terminal_id: Option<u32>,
    terminal_ready: bool,
) -> ResolvedRateLimit {
    match scope {
        RateLimitScope::PerRule => ResolvedRateLimit {
            effective_scope: RateLimitScope::PerRule,
            reference: RateLimitRef { rule_id, scope_key: 0 },
            warning: None,
        },
        RateLimitScope::PerTerminal => match (terminal_ready, terminal_id) {
            (true, Some(terminal_id)) => ResolvedRateLimit {
                effective_scope: RateLimitScope::PerTerminal,
                reference: RateLimitRef { rule_id, scope_key: terminal_id },
                warning: None,
            },
            _ => ResolvedRateLimit {
                effective_scope: RateLimitScope::PerRule,
                reference: RateLimitRef { rule_id, scope_key: 0 },
                warning: Some(format!(
                    "per_terminal 终端标识未就绪，已降级 per_rule (rule_id={rule_id})"
                )),
            },
        },
    }
}

/// eBPF 侧 token bucket（单调时钟 delta_t refill）：用户态不维护 token 状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenBucket {
    pub tokens: u64,
    pub last_refill_ns: u64,
}

impl TokenBucket {
    pub fn new(initial_tokens: u64, last_refill_ns: u64) -> Self {
        Self { tokens: initial_tokens, last_refill_ns }
    }

    /// `delta_t = now_ns - last_refill_ns`（单调时钟）；归还 token = delta_t * rate / 1e9，封顶 burst。
    pub fn refill(&mut self, now_ns: u64, rate_per_sec: u64, burst: u64) -> u64 {
        let delta_ns = now_ns.saturating_sub(self.last_refill_ns);
        let added = ((delta_ns as u128) * (rate_per_sec as u128) / 1_000_000_000) as u64;
        self.tokens = self.tokens.saturating_add(added).min(burst);
        self.last_refill_ns = now_ns;
        added
    }

    pub fn try_consume(
        &mut self,
        now_ns: u64,
        rate_per_sec: u64,
        burst: u64,
        packet_bytes: u64,
    ) -> bool {
        self.refill(now_ns, rate_per_sec, burst);
        if self.tokens >= packet_bytes {
            self.tokens -= packet_bytes;
            true
        } else {
            false
        }
    }
}

/// 现有分流 / 流控接入的行为维度类型（应用 / URL）；不改既有 domain / IP 语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BehaviorDimension {
    App,
    Url,
}

pub fn behavior_dimension_matches(
    dimension: BehaviorDimension,
    expected: &str,
    actual: &str,
) -> bool {
    match dimension {
        BehaviorDimension::App | BehaviorDimension::Url => expected == actual,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_scope_defaults_to_per_rule_and_rejects_per_flow() {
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
    }

    #[test]
    fn per_terminal_uses_terminal_key_and_falls_back_to_per_rule_with_warning() {
        let ready = resolve_rate_limit_ref(7, RateLimitScope::PerTerminal, Some(33), true);
        assert_eq!(ready.effective_scope, RateLimitScope::PerTerminal);
        assert_eq!(ready.reference.scope_key, 33);
        assert!(ready.warning.is_none());

        let not_ready = resolve_rate_limit_ref(7, RateLimitScope::PerTerminal, None, false);
        assert_eq!(not_ready.effective_scope, RateLimitScope::PerRule);
        assert_eq!(not_ready.reference.scope_key, 0);
        assert!(not_ready.warning.as_ref().unwrap().contains("降级 per_rule"));
    }

    #[test]
    fn token_bucket_refills_with_monotonic_delta_t_and_burst_cap() {
        let mut bucket = TokenBucket::new(0, 0);
        assert!(bucket.try_consume(0, 100, 1000, 100) == false);
        bucket.refill(1_000_000_000, 100, 1000);
        assert_eq!(bucket.tokens, 100);
        assert!(bucket.try_consume(1_000_000_000, 100, 1000, 100));
        assert_eq!(bucket.tokens, 0);
        bucket.refill(2_000_000_000, 100, 1000);
        assert_eq!(bucket.tokens, 100);
        bucket.refill(3_000_000_000, 100, 1000);
        assert!(bucket.tokens <= 1000);
    }

    #[test]
    fn monotonic_clock_backwards_does_not_underflow() {
        let mut bucket = TokenBucket::new(50, 1_000);
        assert_eq!(bucket.refill(500, 100, 1000), 0);
        assert_eq!(bucket.last_refill_ns, 500);
    }

    #[test]
    fn behavior_dimensions_match_without_changing_domain_ip_semantics() {
        assert!(behavior_dimension_matches(BehaviorDimension::App, "video", "video"));
        assert!(!behavior_dimension_matches(BehaviorDimension::Url, "a.com", "b.com"));
    }
}
