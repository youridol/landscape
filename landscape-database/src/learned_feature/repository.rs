use super::entity::{Column, LearnedFeatureActiveModel, LearnedFeatureEntity};
use landscape_common::behavior::LearnedFeature;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter};

#[derive(Clone)]
pub struct LearnedFeatureRepository {
    db: DatabaseConnection,
}

impl LearnedFeatureRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub async fn list(
        &self,
    ) -> Result<Vec<LearnedFeature>, landscape_common::database::error::DbError> {
        Ok(LearnedFeatureEntity::find()
            .all(&self.db)
            .await
            .map_err(landscape_common::database::error::DbError::database)?
            .into_iter()
            .map(LearnedFeature::from)
            .collect())
    }

    pub async fn find_by_fingerprint(
        &self,
        fingerprint: &str,
    ) -> Result<Option<LearnedFeature>, landscape_common::database::error::DbError> {
        Ok(LearnedFeatureEntity::find()
            .filter(Column::Fingerprint.eq(fingerprint))
            .one(&self.db)
            .await
            .map_err(landscape_common::database::error::DbError::database)?
            .map(LearnedFeature::from))
    }

    pub async fn count(&self) -> Result<u64, landscape_common::database::error::DbError> {
        LearnedFeatureEntity::find()
            .count(&self.db)
            .await
            .map_err(landscape_common::database::error::DbError::database)
    }

    /// 软删除：不物理删行，保留 fingerprint / protocol_id / deprecated_at。
    pub async fn deprecate_by_fingerprint(
        &self,
        fingerprint: &str,
        now_ms: f64,
    ) -> Result<Option<LearnedFeature>, landscape_common::database::error::DbError> {
        let Some(mut feature) = self.find_by_fingerprint(fingerprint).await? else {
            return Ok(None);
        };
        feature.status = landscape_common::behavior::LearnedFeatureStatus::Deprecated;
        feature.deprecated_at = Some(now_ms);
        self.upsert_by_fingerprint(feature.clone()).await?;
        Ok(Some(feature))
    }

    /// `fingerprint` 为 UNIQUE 键；同一个指纹重复 UPSERT，数据库始终 1 行。
    pub async fn upsert_by_fingerprint(
        &self,
        feature: LearnedFeature,
    ) -> Result<(), landscape_common::database::error::DbError> {
        let active: LearnedFeatureActiveModel = feature.into();
        LearnedFeatureEntity::insert(active)
            .on_conflict(
                OnConflict::column(Column::Fingerprint)
                    .update_columns([
                        Column::ProtocolId,
                        Column::Status,
                        Column::ObservationCount,
                        Column::Confidence,
                        Column::UpdatedAt,
                        Column::DeprecatedAt,
                    ])
                    .to_owned(),
            )
            .exec(&self.db)
            .await
            .map_err(landscape_common::database::error::DbError::database)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::LandscapeDBServiceProvider;
    use landscape_common::behavior::{
        LearnedFeatureStatus, ObservationKey, learned_feature_fingerprint,
    };

    fn feature(key: &ObservationKey) -> LearnedFeature {
        LearnedFeature {
            fingerprint: learned_feature_fingerprint(key),
            protocol_id: "p.learned.1".into(),
            status: LearnedFeatureStatus::Provisional,
            observation_count: 1,
            confidence: 0.4,
            created_at: 1.0,
            updated_at: 1.0,
            deprecated_at: None,
        }
    }

    fn key(domain: &str) -> ObservationKey {
        ObservationKey {
            terminal_id: "aa:bb:cc:dd:ee:ff".into(),
            app_guess: "video".into(),
            domain: domain.into(),
            url_category: "video".into(),
        }
    }

    #[tokio::test]
    async fn same_fingerprint_many_observations_is_always_one_row() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.learned_feature_store();
        let mut f = feature(&key("example.com"));
        for i in 0..5u32 {
            f.observation_count = i + 1;
            repo.upsert_by_fingerprint(f.clone()).await.unwrap();
        }
        assert_eq!(repo.count().await.unwrap(), 1);
        assert_eq!(
            repo.find_by_fingerprint(&f.fingerprint).await.unwrap().unwrap().observation_count,
            5
        );
    }

    #[tokio::test]
    async fn different_fingerprints_are_two_rows() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.learned_feature_store();
        repo.upsert_by_fingerprint(feature(&key("a.com"))).await.unwrap();
        repo.upsert_by_fingerprint(feature(&key("b.com"))).await.unwrap();
        assert_eq!(repo.count().await.unwrap(), 2);
    }

    #[tokio::test]
    async fn deprecate_is_soft_delete_and_keeps_identity() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.learned_feature_store();
        let f = feature(&key("example.com"));
        repo.upsert_by_fingerprint(f.clone()).await.unwrap();
        let dep = repo.deprecate_by_fingerprint(&f.fingerprint, 999.0).await.unwrap().unwrap();

        assert_eq!(dep.status, LearnedFeatureStatus::Deprecated);
        assert_eq!(dep.deprecated_at, Some(999.0));
        assert_eq!(dep.fingerprint, f.fingerprint);
        assert_eq!(dep.protocol_id, f.protocol_id);
        assert_eq!(repo.count().await.unwrap(), 1);
        assert_eq!(
            repo.find_by_fingerprint(&f.fingerprint).await.unwrap().unwrap().status,
            LearnedFeatureStatus::Deprecated
        );
    }
}
