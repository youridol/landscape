use landscape_common::behavior::AclL7Rule;
use sea_orm::prelude::Uuid;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, TransactionTrait};

use super::entity::{AclL7RuleActiveModel, AclL7RuleEntity, AclL7RuleModel, Column};
use crate::DBId;

#[derive(Clone)]
pub struct AclL7RuleRepository {
    db: DatabaseConnection,
}

impl AclL7RuleRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub async fn delete_many_atomic(
        &self,
        ids: &[Uuid],
    ) -> Result<u64, landscape_common::database::error::DbError> {
        if ids.is_empty() {
            return Ok(0);
        }
        let txn =
            self.db.begin().await.map_err(landscape_common::database::error::DbError::database)?;
        let result = AclL7RuleEntity::delete_many()
            .filter(Column::Id.is_in(ids.iter().copied()))
            .exec(&txn)
            .await
            .map_err(landscape_common::database::error::DbError::database)?;
        txn.commit().await.map_err(landscape_common::database::error::DbError::database)?;
        Ok(result.rows_affected)
    }
}

crate::impl_repository!(
    AclL7RuleRepository,
    AclL7RuleModel,
    AclL7RuleEntity,
    AclL7RuleActiveModel,
    AclL7Rule,
    DBId
);

crate::impl_trivial_validator!(AclL7RuleRepository, AclL7Rule);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::LandscapeDBServiceProvider;
    use landscape_common::behavior::{AclL7Action, MatchSet};
    use landscape_common::database::store::ConfigStore;

    fn rule(name: &str, prio: u32) -> AclL7Rule {
        AclL7Rule {
            id: Uuid::new_v4(),
            enable: true,
            name: name.to_string(),
            prio,
            action: AclL7Action::Block,
            enforcement_point: Default::default(),
            on_unclassified: Default::default(),
            rate_limit_scope: Default::default(),
            match_set: MatchSet { custom: vec!["example.com".into()], object: vec![] },
            protocols: vec![],
            protocol_names: vec![],
            protocol_ref_status: vec![],
            object_ref_status: vec![],
            reference_warnings: vec![],
            source: String::new(),
            destination: String::new(),
            schedule: vec![],
            valid_until: None,
            remark: String::new(),
            update_at: 0.0,
        }
    }

    #[tokio::test]
    async fn acl_l7_rule_crud_roundtrip() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.acl_l7_rule_store();
        assert!(repo.list().await.unwrap().is_empty());

        let created = repo.checked_upsert(rule("视频网站", 10)).await.unwrap().new;
        assert_eq!(created.name, "视频网站");
        assert_eq!(created.action, AclL7Action::Block);
        assert_eq!(created.match_set.custom, vec!["example.com".to_string()]);

        let mut changed = created.clone();
        changed.prio = 99;
        changed.name = "视频网站-改".to_string();
        let updated = repo.checked_upsert(changed).await.unwrap().new;
        assert_eq!(updated.prio, 99);
        assert_eq!(repo.list().await.unwrap().len(), 1);

        assert!(repo.find_by_id(created.id).await.unwrap().is_some());
        let deleted = repo.delete_and_get(created.id).await.unwrap();
        assert!(deleted.is_some());
        assert!(repo.list().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn acl_l7_rule_empty_name_is_rejected() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.acl_l7_rule_store();
        assert!(repo.checked_upsert(rule("", 1)).await.is_err());
        assert!(repo.list().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn acl_l7_rule_schedule_and_valid_until_roundtrip() {
        use landscape_common::behavior::{ScheduleWindow, Weekday};

        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.acl_l7_rule_store();
        let mut item = rule("scheduled", 1);
        item.schedule = vec![ScheduleWindow {
            days: vec![Weekday::Mon],
            start_minute: 8 * 60,
            end_minute: 18 * 60,
        }];
        item.valid_until = Some(1234.0);
        let created = repo.checked_upsert(item).await.unwrap().new;

        let loaded = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(loaded.schedule.len(), 1);
        assert_eq!(loaded.schedule[0].days, vec![Weekday::Mon]);
        assert_eq!(loaded.schedule[0].start_minute, 480);
        assert_eq!(loaded.valid_until, Some(1234.0));
    }

    #[tokio::test]
    async fn checked_upsert_many_is_all_or_nothing() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.acl_l7_rule_store();
        let first = repo.checked_upsert(rule("first", 1)).await.unwrap().new;
        let mut bad = rule("bad", 2);
        bad.name = String::new();

        assert!(repo.checked_upsert_many(vec![first.clone(), bad]).await.is_err());
        assert_eq!(repo.list().await.unwrap().len(), 1);
        assert_eq!(repo.find_by_id(first.id).await.unwrap().unwrap().name, "first");
    }

    #[tokio::test]
    async fn delete_many_atomic_deletes_only_the_requested_ids() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.acl_l7_rule_store();
        let first = repo.checked_upsert(rule("first", 1)).await.unwrap().new;
        let second = repo.checked_upsert(rule("second", 2)).await.unwrap().new;

        assert_eq!(repo.delete_many_atomic(&[first.id]).await.unwrap(), 1);
        assert!(repo.find_by_id(first.id).await.unwrap().is_none());
        assert!(repo.find_by_id(second.id).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn acl_l7_rule_persists_protocol_ids_without_names() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.acl_l7_rule_store();
        let mut item = rule("protocol rule", 1);
        item.protocols = vec!["p.video.short".into()];
        item.protocol_names = vec!["短视频".into()];

        let created = repo.checked_upsert(item).await.unwrap().new;
        assert_eq!(created.protocols, vec!["p.video.short".to_string()]);
        assert!(created.protocol_names.is_empty());

        let loaded = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(loaded.protocols, vec!["p.video.short".to_string()]);
        assert!(loaded.protocol_names.is_empty());
    }
}
