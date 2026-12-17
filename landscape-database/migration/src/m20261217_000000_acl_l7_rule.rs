use sea_orm_migration::prelude::*;

use crate::tables::acl_l7_rule::AclL7Rule;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(AclL7Rule::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(AclL7Rule::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(AclL7Rule::Enable).boolean().not_null().default(true))
                    .col(ColumnDef::new(AclL7Rule::Name).string().not_null().default(""))
                    .col(ColumnDef::new(AclL7Rule::Prio).unsigned().not_null().default(0))
                    .col(ColumnDef::new(AclL7Rule::Action).string().not_null().default("allow"))
                    .col(
                        ColumnDef::new(AclL7Rule::MatchSet)
                            .json()
                            .not_null()
                            .default(serde_json::json!({"custom": [], "object": []})),
                    )
                    .col(ColumnDef::new(AclL7Rule::Source).string().not_null().default(""))
                    .col(ColumnDef::new(AclL7Rule::Destination).string().not_null().default(""))
                    .col(ColumnDef::new(AclL7Rule::Schedule).string().not_null().default(""))
                    .col(ColumnDef::new(AclL7Rule::Remark).string().not_null().default(""))
                    .col(ColumnDef::new(AclL7Rule::UpdateAt).double().not_null().default(0))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_acl_l7_rule_prio")
                    .table(AclL7Rule::Table)
                    .col(AclL7Rule::Prio)
                    .if_not_exists()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(AclL7Rule::Table).if_exists().to_owned()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::Database;

    #[tokio::test]
    async fn acl_l7_rule_migration_up_down_is_repeatable() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        assert!(manager.has_table("acl_l7_rule").await.unwrap());
        Migration.down(&manager).await.unwrap();
        Migration.down(&manager).await.unwrap();
        assert!(!manager.has_table("acl_l7_rule").await.unwrap());
        Migration.up(&manager).await.unwrap();
        assert!(manager.has_table("acl_l7_rule").await.unwrap());
    }
}
