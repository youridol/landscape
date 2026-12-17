use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveFormat {
    Jsonl,
    Parquet,
}

impl ArchiveFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jsonl => "jsonl",
            Self::Parquet => "parquet",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveTarget {
    LogPlatform,
    ObjectStorage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageStage {
    Sqlite,
    Archive,
}

/// 先轻量 SQLite，后归档；避免早期过度设计。
pub fn next_storage_stage(current: StorageStage) -> StorageStage {
    match current {
        StorageStage::Sqlite => StorageStage::Archive,
        StorageStage::Archive => StorageStage::Archive,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationPolicy {
    pub max_bytes: u64,
    pub max_age_ms: u64,
}

pub fn should_rotate(file_size: u64, file_age_ms: u64, policy: &RotationPolicy) -> bool {
    file_size >= policy.max_bytes || file_age_ms >= policy.max_age_ms
}

pub fn rotation_file_name(seq: u64, format: ArchiveFormat) -> String {
    format!("audit-{seq:06}.{}", format.extension())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionPolicy {
    pub retention_days: u32,
}

pub fn is_expired(file_created_ms: u64, now_ms: u64, policy: &RetentionPolicy) -> bool {
    let retention_ms = policy.retention_days as u64 * 24 * 3600 * 1000;
    now_ms.saturating_sub(file_created_ms) >= retention_ms
}

/// 双 OS 备份切换：primary / secondary 两个目标可 failover / failback。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualOsBackupSwitch {
    pub primary: String,
    pub secondary: String,
    pub active: String,
}

impl DualOsBackupSwitch {
    pub fn new(primary: &str, secondary: &str) -> Self {
        Self {
            primary: primary.into(),
            secondary: secondary.into(),
            active: primary.into(),
        }
    }

    pub fn failover(&mut self) -> &str {
        self.active = self.secondary.clone();
        &self.active
    }

    pub fn failback(&mut self) -> &str {
        self.active = self.primary.clone();
        &self.active
    }

    pub fn is_healthy_switch(&self) -> bool {
        self.active == self.primary || self.active == self.secondary
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonl_and_parquet_rotation_by_size_and_age() {
        let policy = RotationPolicy { max_bytes: 1000, max_age_ms: 3_600_000 };
        assert!(!should_rotate(999, 3_599_999, &policy));
        assert!(should_rotate(1000, 0, &policy));
        assert!(should_rotate(0, 3_600_000, &policy));
        assert_eq!(rotation_file_name(7, ArchiveFormat::Jsonl), "audit-000007.jsonl");
        assert_eq!(rotation_file_name(7, ArchiveFormat::Parquet), "audit-000007.parquet");
    }

    #[test]
    fn archive_targets_and_retention_period() {
        assert_ne!(ArchiveTarget::LogPlatform, ArchiveTarget::ObjectStorage);
        let policy = RetentionPolicy { retention_days: 30 };
        assert!(!is_expired(0, 29 * 24 * 3600 * 1000, &policy));
        assert!(is_expired(0, 30 * 24 * 3600 * 1000, &policy));
    }

    #[test]
    fn dual_os_backup_switch_failover_failback() {
        let mut switch = DualOsBackupSwitch::new("linux", "windows");
        assert_eq!(switch.active, "linux");
        assert_eq!(switch.failover(), "windows");
        assert!(switch.is_healthy_switch());
        assert_eq!(switch.failback(), "linux");
    }

    #[test]
    fn sqlite_first_then_archive() {
        assert_eq!(next_storage_stage(StorageStage::Sqlite), StorageStage::Archive);
        assert_eq!(next_storage_stage(StorageStage::Archive), StorageStage::Archive);
    }
}
