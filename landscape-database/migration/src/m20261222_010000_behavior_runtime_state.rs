use sea_orm_migration::prelude::*;

use crate::tables::behavior_runtime_state::BehaviorRuntimeState;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(BehaviorRuntimeState::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(BehaviorRuntimeState::Id).integer().not_null().primary_key(),
                    )
                    .col(
                        ColumnDef::new(BehaviorRuntimeState::Epoch)
                            .big_integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(BehaviorRuntimeState::UpdatedAt)
                            .double()
                            .not_null()
                            .default(0),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BehaviorRuntimeState::Table).if_exists().to_owned())
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::Database;

    #[tokio::test]
    async fn behavior_runtime_state_migration_up_down_is_repeatable() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        assert!(manager.has_table("behavior_runtime_state").await.unwrap());
        Migration.down(&manager).await.unwrap();
        Migration.down(&manager).await.unwrap();
        assert!(!manager.has_table("behavior_runtime_state").await.unwrap());
        Migration.up(&manager).await.unwrap();
    }
}
