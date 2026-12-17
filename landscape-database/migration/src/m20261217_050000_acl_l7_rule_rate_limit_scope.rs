use sea_orm_migration::prelude::*;

use crate::tables::acl_l7_rule::AclL7Rule;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if !manager.has_column("acl_l7_rule", "rate_limit_scope").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(AclL7Rule::Table)
                        .add_column(
                            ColumnDef::new(AclL7Rule::RateLimitScope)
                                .string()
                                .not_null()
                                .default("per_rule"),
                        )
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.has_column("acl_l7_rule", "rate_limit_scope").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(AclL7Rule::Table)
                        .drop_column(AclL7Rule::RateLimitScope)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::m20261217_000000_acl_l7_rule::Migration as BaseMigration;
    use sea_orm_migration::sea_orm::Database;

    #[tokio::test]
    async fn acl_l7_rule_rate_limit_scope_column_migration_is_repeatable() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let manager = SchemaManager::new(&db);
        BaseMigration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        assert!(manager.has_column("acl_l7_rule", "rate_limit_scope").await.unwrap());
        Migration.down(&manager).await.unwrap();
        Migration.down(&manager).await.unwrap();
        assert!(!manager.has_column("acl_l7_rule", "rate_limit_scope").await.unwrap());
        Migration.up(&manager).await.unwrap();
    }
}
