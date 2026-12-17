use sea_orm_migration::prelude::*;

use crate::tables::learned_feature::LearnedFeature;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(LearnedFeature::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(LearnedFeature::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(LearnedFeature::Fingerprint).string().not_null())
                    .col(ColumnDef::new(LearnedFeature::ProtocolId).string().not_null())
                    .col(
                        ColumnDef::new(LearnedFeature::Status)
                            .string()
                            .not_null()
                            .default("provisional"),
                    )
                    .col(
                        ColumnDef::new(LearnedFeature::ObservationCount)
                            .unsigned()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(LearnedFeature::Confidence).double().not_null().default(0))
                    .col(ColumnDef::new(LearnedFeature::CreatedAt).double().not_null().default(0))
                    .col(ColumnDef::new(LearnedFeature::UpdatedAt).double().not_null().default(0))
                    .col(ColumnDef::new(LearnedFeature::DeprecatedAt).double())
                    .col(ColumnDef::new(LearnedFeature::Kind).string().not_null().default("app"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_learned_feature_fingerprint")
                    .table(LearnedFeature::Table)
                    .col(LearnedFeature::Fingerprint)
                    .unique()
                    .if_not_exists()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(LearnedFeature::Table).if_exists().to_owned()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::{ConnectionTrait, Database, Statement};

    #[tokio::test]
    async fn learned_feature_migration_up_down_is_repeatable() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        assert!(manager.has_table("learned_feature").await.unwrap());
        assert!(manager.has_column("learned_feature", "status").await.unwrap());
        Migration.down(&manager).await.unwrap();
        Migration.down(&manager).await.unwrap();
        assert!(!manager.has_table("learned_feature").await.unwrap());
        Migration.up(&manager).await.unwrap();
    }

    #[tokio::test]
    async fn learned_feature_fingerprint_unique_index_is_created() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();
        let row = db
            .query_one(Statement::from_string(
                sea_orm_migration::sea_orm::DbBackend::Sqlite,
                "SELECT sql FROM sqlite_master WHERE type='index' AND name='idx_learned_feature_fingerprint'",
            ))
            .await
            .unwrap()
            .unwrap();
        let sql: String = row.try_get_by_index(0).unwrap();
        assert!(sql.to_lowercase().contains("unique"));
    }
}
