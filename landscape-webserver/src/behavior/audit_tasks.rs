//! 行为审计后台任务：留存清理（幂等、可中断）。

use std::time::Duration;

use super::audit_store;

/// 审计明细默认留存天数；可用 `LANDSCAPE_BEHAVIOR_AUDIT_RETENTION_DAYS` 覆盖。
pub const DEFAULT_AUDIT_RETENTION_DAYS: u64 = 30;

pub fn audit_retention_days() -> u64 {
    std::env::var("LANDSCAPE_BEHAVIOR_AUDIT_RETENTION_DAYS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(DEFAULT_AUDIT_RETENTION_DAYS)
}

pub fn retention_cutoff_ms(now_ms: f64) -> f64 {
    now_ms - (audit_retention_days() as f64) * 86_400_000.0
}

/// 跑一轮留存：删除早于保留期的明细与小时桶。返回删除行数。
pub async fn run_retention_once(now_ms: f64) -> Result<u64, sqlx::Error> {
    audit_store::run_retention(retention_cutoff_ms(now_ms)).await
}

/// 每天跑一次；启动立即跑一次。
pub async fn retention_loop() {
    loop {
        match run_retention_once(landscape_common::utils::time::get_f64_timestamp()).await {
            Ok(removed) => {
                if removed > 0 {
                    tracing::info!(removed, "behavior audit retention cleaned");
                }
            }
            Err(err) => tracing::warn!(error = %err, "behavior audit retention failed"),
        }
        tokio::time::sleep(Duration::from_secs(24 * 3600)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_cutoff_is_now_minus_days() {
        let now = 10.0 * 86_400_000.0 + 5.0;
        assert_eq!(retention_cutoff_ms(now), now - (audit_retention_days() as f64) * 86_400_000.0);
        assert!(retention_cutoff_ms(now) < now);
    }
}
