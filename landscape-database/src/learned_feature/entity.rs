use landscape_common::behavior::{LearnedFeature, LearnedFeatureStatus};
use sea_orm::{ActiveValue::Set, entity::prelude::*};
use serde::{Deserialize, Serialize};

use crate::{DBId, DBTimestamp};

pub type LearnedFeatureModel = Model;
pub type LearnedFeatureEntity = Entity;
pub type LearnedFeatureActiveModel = ActiveModel;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "learned_feature")]
#[cfg_attr(feature = "postgres", sea_orm(schema_name = "public"))]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: DBId,
    pub fingerprint: String,
    pub protocol_id: String,
    pub status: String,
    pub observation_count: u32,
    pub confidence: f64,
    pub created_at: DBTimestamp,
    pub updated_at: DBTimestamp,
    pub deprecated_at: Option<f64>,
    pub kind: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

impl From<Model> for LearnedFeature {
    fn from(entity: Model) -> Self {
        LearnedFeature {
            fingerprint: entity.fingerprint,
            protocol_id: entity.protocol_id,
            status: LearnedFeatureStatus::from_db(&entity.status)
                .unwrap_or(LearnedFeatureStatus::Provisional),
            observation_count: entity.observation_count,
            confidence: entity.confidence,
            created_at: entity.created_at,
            updated_at: entity.updated_at,
            deprecated_at: entity.deprecated_at,
        }
    }
}

impl From<LearnedFeature> for ActiveModel {
    fn from(value: LearnedFeature) -> Self {
        ActiveModel {
            id: Set(Uuid::new_v4()),
            fingerprint: Set(value.fingerprint),
            protocol_id: Set(value.protocol_id),
            status: Set(value.status.as_str().to_string()),
            observation_count: Set(value.observation_count),
            confidence: Set(value.confidence),
            created_at: Set(value.created_at),
            updated_at: Set(value.updated_at),
            deprecated_at: Set(value.deprecated_at),
            kind: Set("app".to_string()),
        }
    }
}
