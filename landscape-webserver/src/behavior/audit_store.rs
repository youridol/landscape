//! `behavior_audit.sqlite` — 独立 WAL 审计库（明细 + 小时聚合）。

use std::path::PathBuf;

use landscape_common::behavior::{AuditAggRow, AuditEvent, AuditEventKind};
use sqlx::Row;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

static POOL: tokio::sync::OnceCell<SqlitePool> = tokio::sync::OnceCell::const_new();

pub fn audit_db_path() -> PathBuf {
    if let Ok(path) = std::env::var("LANDSCAPE_BEHAVIOR_AUDIT_DB") {
        return PathBuf::from(path);
    }
    landscape_common::cli::web::LAND_HOME_PATH.join(landscape_common::behavior::AUDIT_DB_FILENAME)
}

pub async fn pool() -> Result<&'static SqlitePool, sqlx::Error> {
    POOL.get_or_try_init(|| async {
        let options = SqliteConnectOptions::new()
            .filename(audit_db_path())
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new().max_connections(4).connect_with(options).await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS behavior_audit_event (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts_ms REAL NOT NULL,
                event_type TEXT NOT NULL,
                terminal_id TEXT NOT NULL,
                app TEXT, action TEXT, url TEXT, domain TEXT, file_type TEXT, keyword TEXT,
                uplink_bytes INTEGER NOT NULL DEFAULT 0,
                downlink_bytes INTEGER NOT NULL DEFAULT 0,
                policy TEXT, rule_id TEXT, flow_id INTEGER, raw_extra TEXT,
                first_packet_egressed INTEGER NOT NULL DEFAULT 0,
                enforcement_point TEXT NOT NULL
            )",
        )
        .execute(&pool)
        .await?;
        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_behavior_audit_event_ts
             ON behavior_audit_event(ts_ms)",
        )
        .execute(&pool)
        .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS behavior_audit_agg_hour (
                rule_id INTEGER NOT NULL,
                bucket_hour INTEGER NOT NULL,
                hit_count INTEGER NOT NULL DEFAULT 0,
                bytes INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (rule_id, bucket_hour)
            )",
        )
        .execute(&pool)
        .await?;
        Ok(pool)
    })
    .await
}

fn kind_str(kind: AuditEventKind) -> &'static str {
    match kind {
        AuditEventKind::RuleHit => "rule_hit",
        AuditEventKind::FlowRecord => "flow_record",
    }
}

fn kind_from_str(s: &str) -> AuditEventKind {
    if s == "flow_record" { AuditEventKind::FlowRecord } else { AuditEventKind::RuleHit }
}

fn ep_from_str(s: &str) -> landscape_common::behavior::EnforcementPoint {
    serde_json::from_str(&format!("\"{s}\"")).unwrap_or_default()
}

async fn insert_event_conn(
    conn: &mut sqlx::SqliteConnection,
    event: &AuditEvent,
) -> Result<(), sqlx::Error> {
    let ep = serde_json::to_string(&event.enforcement_point)
        .unwrap_or_else(|_| "\"post_classification\"".into());
    let ep = ep.trim_matches('"').to_string();
    sqlx::query(
        "INSERT INTO behavior_audit_event
         (ts_ms, event_type, terminal_id, app, action, url, domain, file_type, keyword,
          uplink_bytes, downlink_bytes, policy, rule_id, flow_id, raw_extra,
          first_packet_egressed, enforcement_point)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)",
    )
    .bind(event.timestamp_ms)
    .bind(kind_str(event.event_type))
    .bind(&event.terminal_id)
    .bind(&event.app)
    .bind(&event.action)
    .bind(&event.url)
    .bind(&event.domain)
    .bind(&event.file_type)
    .bind(&event.keyword)
    .bind(event.uplink_bytes as i64)
    .bind(event.downlink_bytes as i64)
    .bind(&event.policy)
    .bind(&event.rule_id)
    .bind(event.flow_id.map(|v| v as i64))
    .bind(&event.raw_extra)
    .bind(event.first_packet_egressed as i64)
    .bind(ep)
    .execute(&mut *conn)
    .await?;
    if let Some(rule_id) = event.rule_id.as_deref().and_then(|s| s.parse::<i64>().ok()) {
        let bucket = (event.timestamp_ms as i64) / 3_600_000;
        let bytes = (event.uplink_bytes + event.downlink_bytes) as i64;
        sqlx::query(
            "INSERT INTO behavior_audit_agg_hour (rule_id, bucket_hour, hit_count, bytes)
             VALUES (?1, ?2, 1, ?3)
             ON CONFLICT(rule_id, bucket_hour) DO UPDATE SET
               hit_count = hit_count + 1, bytes = bytes + excluded.bytes",
        )
        .bind(rule_id)
        .bind(bucket)
        .bind(bytes)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

fn row_to_event(row: &sqlx::sqlite::SqliteRow) -> AuditEvent {
    AuditEvent {
        event_type: kind_from_str(row.get::<String, _>("event_type").as_str()),
        terminal_id: row.get("terminal_id"),
        app: row.get("app"),
        action: row.get("action"),
        url: row.get("url"),
        domain: row.get("domain"),
        file_type: row.get("file_type"),
        keyword: row.get("keyword"),
        timestamp_ms: row.get("ts_ms"),
        uplink_bytes: row.get::<i64, _>("uplink_bytes") as u64,
        downlink_bytes: row.get::<i64, _>("downlink_bytes") as u64,
        policy: row.get("policy"),
        rule_id: row.get("rule_id"),
        flow_id: row.get::<Option<i64>, _>("flow_id").map(|v| v as u64),
        raw_extra: row.get("raw_extra"),
        first_packet_egressed: row.get::<i64, _>("first_packet_egressed") != 0,
        enforcement_point: ep_from_str(row.get::<String, _>("enforcement_point").as_str()),
    }
}

pub async fn list_events(
    from: u64,
    to: u64,
    page: u32,
    limit: u32,
) -> Result<(Vec<AuditEvent>, u64), sqlx::Error> {
    let pool = pool().await?;
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM behavior_audit_event WHERE ts_ms >= ?1 AND ts_ms <= ?2",
    )
    .bind(from as f64)
    .bind(to as f64)
    .fetch_one(pool)
    .await?;
    let offset = (page.saturating_sub(1) as i64) * (limit as i64);
    let rows = sqlx::query("SELECT * FROM behavior_audit_event WHERE ts_ms >= ?1 AND ts_ms <= ?2 ORDER BY ts_ms DESC LIMIT ?3 OFFSET ?4")
        .bind(from as f64).bind(to as f64).bind(limit as i64).bind(offset).fetch_all(pool).await?;
    Ok((rows.iter().map(row_to_event).collect(), total as u64))
}

pub async fn list_agg(from: u64, to: u64) -> Result<Vec<AuditAggRow>, sqlx::Error> {
    let pool = pool().await?;
    let from_bucket = (from / 3_600_000) as i64;
    let to_bucket = (to / 3_600_000) as i64;
    let rows = sqlx::query("SELECT rule_id, bucket_hour, hit_count, bytes FROM behavior_audit_agg_hour WHERE bucket_hour >= ?1 AND bucket_hour <= ?2 ORDER BY bucket_hour")
        .bind(from_bucket).bind(to_bucket).fetch_all(pool).await?;
    Ok(rows
        .iter()
        .map(|r| AuditAggRow {
            rule_id: r.get::<i64, _>("rule_id") as u64,
            bucket_hour: r.get::<i64, _>("bucket_hour") as u64,
            hit_count: r.get::<i64, _>("hit_count") as u64,
            bytes: r.get::<i64, _>("bytes") as u64,
        })
        .collect())
}

pub async fn insert_batch(events: &[AuditEvent]) -> Result<usize, sqlx::Error> {
    if events.is_empty() {
        return Ok(0);
    }
    let pool = pool().await?;
    let mut tx = pool.begin().await?;
    for event in events {
        insert_event_conn(&mut tx, event).await?;
    }
    tx.commit().await?;
    Ok(events.len())
}

/// agg ↔ 明细对账：rule_id 非空的明细条数必须等于同一窗口内小时聚合 hit_count 之和。
#[cfg(test)]
pub async fn agg_and_details_agree(from: u64, to: u64) -> Result<bool, sqlx::Error> {
    let pool = pool().await?;
    let details: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM behavior_audit_event
         WHERE rule_id IS NOT NULL AND ts_ms >= ?1 AND ts_ms <= ?2",
    )
    .bind(from as f64)
    .bind(to as f64)
    .fetch_one(pool)
    .await?;
    let from_bucket = (from / 3_600_000) as i64;
    let to_bucket = (to / 3_600_000) as i64;
    let agg: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(hit_count), 0) FROM behavior_audit_agg_hour
         WHERE bucket_hour >= ?1 AND bucket_hour <= ?2",
    )
    .bind(from_bucket)
    .bind(to_bucket)
    .fetch_one(pool)
    .await?;
    Ok(details == agg)
}

/// 留存清理：按时间删明细并按小时桶删聚合。返回删掉的行数（幂等）。
pub async fn run_retention(before_ts_ms: f64) -> Result<u64, sqlx::Error> {
    let pool = pool().await?;
    let events = sqlx::query("DELETE FROM behavior_audit_event WHERE ts_ms < ?1")
        .bind(before_ts_ms)
        .execute(pool)
        .await?
        .rows_affected();
    let before_bucket = (before_ts_ms as i64) / 3_600_000;
    let agg = sqlx::query("DELETE FROM behavior_audit_agg_hour WHERE bucket_hour < ?1")
        .bind(before_bucket)
        .execute(pool)
        .await?
        .rows_affected();
    Ok(events + agg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use landscape_common::behavior::AuditEventKind;
    use landscape_common::behavior::EnforcementPoint;

    #[tokio::test]
    async fn audit_store_roundtrip_writes_and_reads() {
        let path = std::env::temp_dir()
            .join(format!("behavior_audit_test_{}.sqlite", uuid::Uuid::new_v4()));
        unsafe {
            std::env::set_var("LANDSCAPE_BEHAVIOR_AUDIT_DB", &path);
        }
        let event = AuditEvent {
            event_type: AuditEventKind::RuleHit,
            terminal_id: "aa:bb:cc:dd:ee:ff".into(),
            app: Some("video".into()),
            action: Some("block".into()),
            url: None,
            domain: Some("example.com".into()),
            file_type: None,
            keyword: None,
            timestamp_ms: 1.0,
            uplink_bytes: 10,
            downlink_bytes: 20,
            policy: Some("acl_l7".into()),
            rule_id: Some("7".into()),
            flow_id: Some(3),
            raw_extra: None,
            first_packet_egressed: true,
            enforcement_point: EnforcementPoint::PostClassification,
        };
        insert_batch(std::slice::from_ref(&event)).await.unwrap();
        let (items, total) = list_events(0, u64::MAX, 1, 20).await.unwrap();
        assert_eq!(total, 1);
        assert_eq!(items[0].terminal_id, "aa:bb:cc:dd:ee:ff");
        assert_eq!(items[0].rule_id.as_deref(), Some("7"));
        let agg = list_agg(0, u64::MAX).await.unwrap();
        assert_eq!(agg.len(), 1);
        assert_eq!(agg[0].hit_count, 1);
        assert_eq!(agg[0].bytes, 30);
        assert!(agg_and_details_agree(0, u64::MAX).await.unwrap());
        let removed = run_retention(3_600_001.0).await.unwrap();
        assert!(removed >= 2);
        let (_, total_after) = list_events(0, u64::MAX, 1, 20).await.unwrap();
        assert_eq!(total_after, 0);
    }
}
