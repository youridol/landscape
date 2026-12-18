use crate::repository::{TryFromModel, UpdateActiveModel};
use landscape_common::behavior::{AclL7Action, AclL7Rule};
use sea_orm::{ActiveValue::Set, entity::prelude::*};
use serde::{Deserialize, Serialize};

use crate::{DBId, DBJson, DBTimestamp};

pub type AclL7RuleModel = Model;
pub type AclL7RuleEntity = Entity;
pub type AclL7RuleActiveModel = ActiveModel;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "acl_l7_rule")]
#[cfg_attr(feature = "postgres", sea_orm(schema_name = "public"))]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: DBId,
    pub enable: bool,
    pub name: String,
    pub prio: u32,
    pub action: String,
    pub enforcement_point: String,
    pub on_unclassified: String,
    pub rate_limit_scope: String,
    #[sea_orm(column_type = "Json")]
    pub match_set: DBJson,
    #[sea_orm(column_type = "Json")]
    pub protocols: DBJson,
    pub source: String,
    pub destination: String,
    pub schedule: String,
    pub valid_until: Option<f64>,
    pub remark: String,
    pub update_at: DBTimestamp,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(mut self, _db: &C, insert: bool) -> Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if insert && self.id.is_not_set() {
            self.id = Set(Uuid::new_v4());
        }
        Ok(self)
    }
}

impl From<Model> for AclL7Rule {
    fn from(entity: Model) -> Self {
        AclL7Rule {
            id: entity.id,
            enable: entity.enable,
            name: entity.name,
            prio: entity.prio,
            action: serde_json::from_value(serde_json::Value::String(entity.action))
                .unwrap_or(AclL7Action::Allow),
            enforcement_point: serde_json::from_value(serde_json::Value::String(
                entity.enforcement_point,
            ))
            .unwrap_or_default(),
            on_unclassified: serde_json::from_value(serde_json::Value::String(
                entity.on_unclassified,
            ))
            .unwrap_or_default(),
            rate_limit_scope: serde_json::from_value(serde_json::Value::String(
                entity.rate_limit_scope,
            ))
            .unwrap_or_default(),
            match_set: serde_json::from_value(entity.match_set).unwrap(),
            protocols: serde_json::from_value(entity.protocols).unwrap_or_default(),
            protocol_names: Vec::new(),
            protocol_ref_status: Vec::new(),
            object_ref_status: Vec::new(),
            reference_warnings: Vec::new(),
            source: entity.source,
            destination: entity.destination,
            schedule: serde_json::from_str(&entity.schedule).unwrap_or_default(),
            valid_until: entity.valid_until,
            remark: entity.remark,
            update_at: entity.update_at,
        }
    }
}

impl TryFromModel<Model> for AclL7Rule {
    fn try_from_model(entity: Model) -> Result<Self, landscape_common::database::error::DbError> {
        Ok(Self::from(entity))
    }
}

impl From<AclL7Rule> for ActiveModel {
    fn from(val: AclL7Rule) -> Self {
        let mut active = ActiveModel { id: Set(val.id), ..Default::default() };
        val.update(&mut active);
        active
    }
}

impl UpdateActiveModel<ActiveModel> for AclL7Rule {
    fn update(self, active: &mut ActiveModel) {
        active.enable = Set(self.enable);
        active.name = Set(self.name);
        active.prio = Set(self.prio);
        active.action =
            Set(serde_json::to_value(self.action).unwrap().as_str().unwrap().to_string());
        active.enforcement_point = Set(serde_json::to_value(self.enforcement_point)
            .unwrap()
            .as_str()
            .unwrap()
            .to_string());
        active.on_unclassified =
            Set(serde_json::to_value(self.on_unclassified).unwrap().as_str().unwrap().to_string());
        active.rate_limit_scope =
            Set(serde_json::to_value(self.rate_limit_scope).unwrap().as_str().unwrap().to_string());
        active.match_set = Set(serde_json::to_value(self.match_set).unwrap());
        active.protocols = Set(serde_json::to_value(self.protocols).unwrap());
        active.source = Set(self.source);
        active.destination = Set(self.destination);
        active.schedule = Set(serde_json::to_string(&self.schedule).unwrap());
        active.valid_until = Set(self.valid_until);
        active.remark = Set(self.remark);
        active.update_at = Set(self.update_at);
    }
}
