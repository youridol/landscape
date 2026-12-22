use sea_orm_migration::prelude::*;

use crate::tables::behavior_terminal_event::BehaviorTerminalEvent;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(BehaviorTerminalEvent::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(BehaviorTerminalEvent::Id).string().not_null().primary_key(),
                    )
                    .col(ColumnDef::new(BehaviorTerminalEvent::Mac).string().not_null())
                    .col(ColumnDef::new(BehaviorTerminalEvent::Ip).string().not_null().default(""))
                    .col(ColumnDef::new(BehaviorTerminalEvent::Kind).string().not_null())
                    .col(ColumnDef::new(BehaviorTerminalEvent::TsMs).double().not_null().default(0))
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_behavior_terminal_event_mac_ts")
                    .table(BehaviorTerminalEvent::Table)
                    .col(BehaviorTerminalEvent::Mac)
                    .col(BehaviorTerminalEvent::TsMs)
                    .if_not_exists()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BehaviorTerminalEvent::Table).if_exists().to_owned())
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::Database;

    #[tokio::test]
    async fn behavior_terminal_event_migration_up_down_is_repeatable() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        assert!(manager.has_table("behavior_terminal_event").await.unwrap());
        Migration.down(&manager).await.unwrap();
        Migration.down(&manager).await.unwrap();
        assert!(!manager.has_table("behavior_terminal_event").await.unwrap());
        Migration.up(&manager).await.unwrap();
    }
}
