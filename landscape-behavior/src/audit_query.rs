use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::audit::{AUDIT_BATCH_SIZE, HOUR_MS, HourlyAggregate};

pub const AUDIT_MAX_LIMIT: u32 = 200;
pub const AUDIT_DEFAULT_LIMIT: u32 = 50;
pub const RETENTION_MAX_BATCH: usize = AUDIT_BATCH_SIZE;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditQueryParams {
    pub from: Option<u64>,
    pub to: Option<u64>,
    pub page: Option<u32>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditQuery {
    pub from: u64,
    pub to: u64,
    pub page: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditQueryError {
    MissingFromTo,
    InvalidTimeWindow,
    LimitTooLarge,
    PageZero,
}

/// `/audit/events`、`/audit/agg`、`/audit/export` 的公共约束：
/// 强制 `from/to`，分页，`limit` 有硬上限（200），不允许全量拉取。
pub fn normalize_audit_query(params: &AuditQueryParams) -> Result<AuditQuery, AuditQueryError> {
    let Some(from) = params.from else {
        return Err(AuditQueryError::MissingFromTo);
    };
    let Some(to) = params.to else {
        return Err(AuditQueryError::MissingFromTo);
    };
    if from > to {
        return Err(AuditQueryError::InvalidTimeWindow);
    }
    let limit = params.limit.unwrap_or(AUDIT_DEFAULT_LIMIT);
    if limit == 0 || limit > AUDIT_MAX_LIMIT {
        return Err(AuditQueryError::LimitTooLarge);
    }
    let page = params.page.unwrap_or(1);
    if page == 0 {
        return Err(AuditQueryError::PageZero);
    }
    Ok(AuditQuery { from, to, page, limit })
}

pub fn page_offset(query: &AuditQuery) -> u64 {
    (query.page as u64 - 1).saturating_mul(query.limit as u64)
}

/// 明细抽检 → 重建小时聚合：与小时聚合表应一致。
pub fn aggregate_from_details(
    details: &[(u64, u64, u64)],
) -> BTreeMap<(u64, u64), HourlyAggregate> {
    let mut out: BTreeMap<(u64, u64), HourlyAggregate> = BTreeMap::new();
    for &(rule_id, ts_ms, bytes) in details {
        let bucket_hour = ts_ms / HOUR_MS;
        let row = out.entry((rule_id, bucket_hour)).or_insert(HourlyAggregate {
            rule_id,
            bucket_hour,
            hit_count: 0,
            bytes: 0,
        });
        row.hit_count += 1;
        row.bytes = row.bytes.saturating_add(bytes);
    }
    out
}

pub fn aggregate_matches_details(
    details: &[(u64, u64, u64)],
    agg: &BTreeMap<(u64, u64), HourlyAggregate>,
) -> bool {
    aggregate_from_details(details) == *agg
}

/// 留存 job：按 `bucket_hour` 幂等、可中断、可恢复、按批处理不产生长事务。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RetentionJob {
    pub last_bucket_hour: Option<u64>,
    pub deleted_rows: u64,
}

impl RetentionJob {
    pub fn new() -> Self {
        Self::default()
    }

    /// 处理一批 `(bucket_hour, ts_ms)`；只删 `bucket_hour <= cutoff` 的、且大于 checkpoint 的 bucket。
    pub fn step(&mut self, buckets: &[(u64, u64)], cutoff: u64) -> Vec<u64> {
        let mut hits: Vec<u64> = buckets
            .iter()
            .filter(|(bucket, _)| *bucket <= cutoff)
            .filter(|(bucket, _)| self.last_bucket_hour.is_none_or(|last| *bucket > last))
            .map(|(bucket, _)| *bucket)
            .collect();
        hits.sort_unstable();
        hits.dedup();
        for bucket in &hits {
            self.last_bucket_hour = Some(*bucket);
        }
        self.deleted_rows += hits.len() as u64;
        hits
    }

    pub fn resume_from(&mut self, checkpoint: Option<u64>) {
        self.last_bucket_hour = checkpoint;
    }

    pub fn chunks<'a>(&self, rows: &'a [u64]) -> Vec<&'a [u64]> {
        rows.chunks(RETENTION_MAX_BATCH).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(
        from: Option<u64>,
        to: Option<u64>,
        page: Option<u32>,
        limit: Option<u32>,
    ) -> AuditQueryParams {
        AuditQueryParams { from, to, page, limit }
    }

    #[test]
    fn audit_query_requires_from_to_and_enforces_limit_cap() {
        assert_eq!(
            normalize_audit_query(&q(None, Some(10), None, None)),
            Err(AuditQueryError::MissingFromTo)
        );
        assert_eq!(
            normalize_audit_query(&q(Some(10), None, None, None)),
            Err(AuditQueryError::MissingFromTo)
        );
        assert_eq!(
            normalize_audit_query(&q(Some(20), Some(10), None, None)),
            Err(AuditQueryError::InvalidTimeWindow)
        );
        assert_eq!(
            normalize_audit_query(&q(Some(0), Some(10), None, Some(10000))),
            Err(AuditQueryError::LimitTooLarge)
        );
        let ok = normalize_audit_query(&q(Some(0), Some(10), Some(2), Some(100))).unwrap();
        assert_eq!(ok.limit, 100);
        assert_eq!(page_offset(&ok), 100);
    }

    #[test]
    fn aggregate_and_detail_spot_check_agree() {
        let details = vec![(7, 3_600_000, 10), (7, 3_600_001, 20), (8, 3_600_000, 5)];
        let agg = aggregate_from_details(&details);
        assert!(aggregate_matches_details(&details, &agg));
        assert_eq!(agg.get(&(7, 1)).unwrap().hit_count, 2);
        assert_eq!(agg.get(&(7, 1)).unwrap().bytes, 30);
    }

    #[test]
    fn retention_job_is_idempotent_interruptible_resumable() {
        let mut job = RetentionJob::new();
        let buckets = vec![(1, 1), (2, 2), (30, 30), (31, 31)];
        let first = job.step(&buckets, 2);
        assert_eq!(first, vec![1, 2]);
        assert_eq!(job.step(&buckets, 2), Vec::<u64>::new());
        // 中断后从 checkpoint 恢复继续下一个桶
        let mut resumed = RetentionJob::new();
        resumed.resume_from(job.last_bucket_hour);
        assert_eq!(resumed.step(&buckets, 30), vec![30]);
        assert!(RETENTION_MAX_BATCH > 0);
        assert_eq!(job.chunks(&[1, 2, 3]).iter().map(|c| c.len()).collect::<Vec<_>>(), vec![3]);
    }
}
