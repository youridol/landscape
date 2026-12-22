//! `behavior_runtime_state` — 行为决策平面的运行态（单行：epoch / updated_at）。

use landscape_common::database::error::DbError;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement, TransactionTrait};

#[derive(Clone)]
pub struct BehaviorRuntimeStateRepository {
    db: DatabaseConnection,
}

impl BehaviorRuntimeStateRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub async fn get_epoch(&self) -> Result<u64, DbError> {
        let row = self
            .db
            .query_one(Statement::from_string(
                self.db.get_database_backend(),
                "SELECT epoch FROM behavior_runtime_state WHERE id = 1",
            ))
            .await
            .map_err(DbError::database)?;
        Ok(row.and_then(|row| row.try_get_by_index::<i64>(0).ok()).unwrap_or(0).max(0) as u64)
    }

    /// 单调递增 epoch：无行则插入 epoch=1，已有则 +1（同一事务内）。
    pub async fn bump_epoch(&self) -> Result<u64, DbError> {
        let txn = self.db.begin().await.map_err(DbError::database)?;
        txn.execute(Statement::from_string(
            self.db.get_database_backend(),
            "INSERT INTO behavior_runtime_state (id, epoch, updated_at) VALUES (1, 1, 0) \
             ON CONFLICT(id) DO UPDATE SET epoch = epoch + 1",
        ))
        .await
        .map_err(DbError::database)?;
        let row = txn
            .query_one(Statement::from_string(
                self.db.get_database_backend(),
                "SELECT epoch FROM behavior_runtime_state WHERE id = 1",
            ))
            .await
            .map_err(DbError::database)?;
        txn.commit().await.map_err(DbError::database)?;
        let epoch = row.and_then(|row| row.try_get_by_index::<i64>(0).ok()).unwrap_or(0);
        Ok(epoch.max(0) as u64)
    }
}

#[cfg(test)]
mod tests {
    use crate::provider::LandscapeDBServiceProvider;

    #[tokio::test]
    async fn runtime_state_epoch_is_persistent_and_monotonic() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.behavior_runtime_state_store();
        assert_eq!(repo.get_epoch().await.unwrap(), 0);
        assert_eq!(repo.bump_epoch().await.unwrap(), 1);
        assert_eq!(repo.bump_epoch().await.unwrap(), 2);
        assert_eq!(repo.get_epoch().await.unwrap(), 2);
    }
}
