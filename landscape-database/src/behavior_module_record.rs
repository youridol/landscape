//! `behavior_module_record` — 16 个行为模块的业务记录持久化。

use landscape_common::behavior::BehaviorModuleRecord;
use landscape_common::database::error::DbError;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder,
};

use crate::DBId;

pub mod record_entity {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "behavior_module_record")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub module: String,
        pub payload: String,
        pub updated_at: f64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn from_model(m: record_entity::Model) -> BehaviorModuleRecord {
    BehaviorModuleRecord {
        id: m.id,
        module: m.module,
        payload: m.payload,
        updated_at: m.updated_at,
    }
}

#[derive(Clone)]
pub struct BehaviorModuleRecordRepository {
    db: DatabaseConnection,
}

impl BehaviorModuleRecordRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub async fn list(
        &self,
        module: &str,
        page: u32,
        page_size: u32,
    ) -> Result<(Vec<BehaviorModuleRecord>, u64), DbError> {
        let models = record_entity::Entity::find()
            .filter(record_entity::Column::Module.eq(module))
            .order_by_desc(record_entity::Column::UpdatedAt)
            .all(&self.db)
            .await
            .map_err(DbError::database)?;
        let total = models.len() as u64;
        let start = ((page.max(1) - 1) as usize) * (page_size.max(1) as usize);
        let items =
            models.into_iter().skip(start).take(page_size as usize).map(from_model).collect();
        Ok((items, total))
    }

    pub async fn upsert(
        &self,
        module: &str,
        id: Option<&str>,
        payload: String,
        now_ms: f64,
    ) -> Result<BehaviorModuleRecord, DbError> {
        if let Some(id) = id {
            if let Some(model) = record_entity::Entity::find()
                .filter(record_entity::Column::Id.eq(id))
                .filter(record_entity::Column::Module.eq(module))
                .one(&self.db)
                .await
                .map_err(DbError::database)?
            {
                let mut active: record_entity::ActiveModel = model.into();
                active.payload = Set(payload);
                active.updated_at = Set(now_ms);
                let saved = active.update(&self.db).await.map_err(DbError::database)?;
                return Ok(from_model(saved));
            }
        }
        let active = record_entity::ActiveModel {
            id: Set(DBId::new_v4().to_string()),
            module: Set(module.to_string()),
            payload: Set(payload),
            updated_at: Set(now_ms),
        };
        let saved = active.insert(&self.db).await.map_err(DbError::database)?;
        Ok(from_model(saved))
    }

    pub async fn delete(&self, module: &str, id: &str) -> Result<bool, DbError> {
        let result = record_entity::Entity::delete_many()
            .filter(record_entity::Column::Id.eq(id))
            .filter(record_entity::Column::Module.eq(module))
            .exec(&self.db)
            .await
            .map_err(DbError::database)?;
        Ok(result.rows_affected > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::LandscapeDBServiceProvider;

    #[tokio::test]
    async fn module_record_crud_is_scoped_by_module() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.behavior_module_record_store();
        let rec = repo.upsert("dpi", None, r#"{"k":1}"#.into(), 1.0).await.unwrap();
        assert_eq!(repo.list("dpi", 1, 20).await.unwrap().1, 1);
        assert_eq!(repo.list("url_class", 1, 20).await.unwrap().1, 0);
        let updated = repo.upsert("dpi", Some(&rec.id), r#"{"k":2}"#.into(), 2.0).await.unwrap();
        assert_eq!(updated.id, rec.id);
        assert_eq!(updated.payload, r#"{"k":2}"#);
        assert!(repo.delete("dpi", &rec.id).await.unwrap());
        assert!(!repo.delete("dpi", &rec.id).await.unwrap());
    }
}
