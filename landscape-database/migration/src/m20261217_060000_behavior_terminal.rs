use sea_orm_migration::prelude::*;

use crate::tables::behavior_terminal::BehaviorTerminal;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(BehaviorTerminal::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(BehaviorTerminal::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(BehaviorTerminal::Mac).string().not_null())
                    .col(ColumnDef::new(BehaviorTerminal::Ip).string().not_null().default(""))
                    .col(ColumnDef::new(BehaviorTerminal::Name).string())
                    .col(ColumnDef::new(BehaviorTerminal::Brand).string().not_null().default(""))
                    .col(ColumnDef::new(BehaviorTerminal::Model).string().not_null().default(""))
                    .col(
                        ColumnDef::new(BehaviorTerminal::DeviceType)
                            .string()
                            .not_null()
                            .default("unknown"),
                    )
                    .col(
                        ColumnDef::new(BehaviorTerminal::Online)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(BehaviorTerminal::FirstSeenMs)
                            .double()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(BehaviorTerminal::LastSeenMs).double().not_null().default(0),
                    )
                    .col(
                        ColumnDef::new(BehaviorTerminal::SharedFlag)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_behavior_terminal_mac")
                    .table(BehaviorTerminal::Table)
                    .col(BehaviorTerminal::Mac)
                    .unique()
                    .if_not_exists()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BehaviorTerminal::Table).if_exists().to_owned())
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::Database;

    #[tokio::test]
    async fn behavior_terminal_migration_up_down_is_repeatable() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        assert!(manager.has_table("behavior_terminal").await.unwrap());
        Migration.down(&manager).await.unwrap();
        Migration.down(&manager).await.unwrap();
        assert!(!manager.has_table("behavior_terminal").await.unwrap());
        Migration.up(&manager).await.unwrap();
    }
}
