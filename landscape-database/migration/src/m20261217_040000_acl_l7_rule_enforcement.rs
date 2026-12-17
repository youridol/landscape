use sea_orm_migration::prelude::*;

use crate::tables::acl_l7_rule::AclL7Rule;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if !manager.has_column("acl_l7_rule", "enforcement_point").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(AclL7Rule::Table)
                        .add_column(
                            ColumnDef::new(AclL7Rule::EnforcementPoint)
                                .string()
                                .not_null()
                                .default("post_classification"),
                        )
                        .to_owned(),
                )
                .await?;
        }
        if !manager.has_column("acl_l7_rule", "on_unclassified").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(AclL7Rule::Table)
                        .add_column(
                            ColumnDef::new(AclL7Rule::OnUnclassified)
                                .string()
                                .not_null()
                                .default("allow"),
                        )
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.has_column("acl_l7_rule", "on_unclassified").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(AclL7Rule::Table)
                        .drop_column(AclL7Rule::OnUnclassified)
                        .to_owned(),
                )
                .await?;
        }
        if manager.has_column("acl_l7_rule", "enforcement_point").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(AclL7Rule::Table)
                        .drop_column(AclL7Rule::EnforcementPoint)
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
    async fn acl_l7_rule_enforcement_columns_migration_is_repeatable() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let manager = SchemaManager::new(&db);
        BaseMigration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        Migration.up(&manager).await.unwrap();
        assert!(manager.has_column("acl_l7_rule", "enforcement_point").await.unwrap());
        assert!(manager.has_column("acl_l7_rule", "on_unclassified").await.unwrap());
        Migration.down(&manager).await.unwrap();
        Migration.down(&manager).await.unwrap();
        assert!(!manager.has_column("acl_l7_rule", "enforcement_point").await.unwrap());
        Migration.up(&manager).await.unwrap();
    }
}
