//! `behavior_terminal` / `behavior_terminal_event` — 终端表与上下线记录仓储。

use landscape_common::behavior::{
    BehaviorTerminal, BehaviorTerminalPatch, BehaviorTerminalStats, TerminalEvent,
    TerminalEventKind, TerminalType,
};
use landscape_common::database::error::DbError;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder,
};

use crate::DBId;

pub mod terminal_entity {
    use sea_orm::entity::prelude::*;

    use crate::DBId;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "behavior_terminal")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: DBId,
        pub mac: String,
        pub ip: String,
        pub name: Option<String>,
        pub brand: String,
        pub model: String,
        pub device_type: String,
        pub online: bool,
        pub first_seen_ms: f64,
        pub last_seen_ms: f64,
        pub shared_flag: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod event_entity {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "behavior_terminal_event")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub mac: String,
        pub ip: String,
        pub kind: String,
        pub ts_ms: f64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn type_from_str(s: &str) -> TerminalType {
    serde_json::from_value(serde_json::Value::String(s.to_string())).unwrap_or_default()
}

fn type_to_str(t: TerminalType) -> String {
    serde_json::to_value(t).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

fn kind_from_str(s: &str) -> TerminalEventKind {
    if s == "offline" { TerminalEventKind::Offline } else { TerminalEventKind::Online }
}

fn kind_to_str(k: TerminalEventKind) -> String {
    match k {
        TerminalEventKind::Online => "online".into(),
        TerminalEventKind::Offline => "offline".into(),
    }
}

fn from_model(m: terminal_entity::Model) -> BehaviorTerminal {
    BehaviorTerminal {
        mac: m.mac,
        ip: m.ip,
        name: m.name,
        brand: m.brand,
        model: m.model,
        device_type: type_from_str(&m.device_type),
        online: m.online,
        first_seen_ms: m.first_seen_ms,
        last_seen_ms: m.last_seen_ms,
        shared_flag: m.shared_flag,
    }
}

#[derive(Clone)]
pub struct BehaviorTerminalRepository {
    db: DatabaseConnection,
}

impl BehaviorTerminalRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub async fn list(
        &self,
        keyword: Option<&str>,
        online: Option<bool>,
        page: u32,
        page_size: u32,
    ) -> Result<(Vec<BehaviorTerminal>, u64), DbError> {
        let models = terminal_entity::Entity::find()
            .order_by_asc(terminal_entity::Column::Mac)
            .all(&self.db)
            .await
            .map_err(DbError::database)?;
        let needle = keyword.map(str::trim).filter(|k| !k.is_empty()).map(str::to_lowercase);
        let mut models: Vec<_> = models
            .into_iter()
            .filter(|m| {
                needle.as_ref().is_none_or(|n| {
                    m.mac.to_lowercase().contains(n)
                        || m.ip.to_lowercase().contains(n)
                        || m.name.as_deref().unwrap_or("").to_lowercase().contains(n)
                        || m.brand.to_lowercase().contains(n)
                })
            })
            .filter(|m| online.is_none_or(|o| m.online == o))
            .collect();
        let total = models.len() as u64;
        let start = ((page.max(1) - 1) as usize) * (page_size.max(1) as usize);
        let items = models.drain(..).skip(start).take(page_size as usize).map(from_model).collect();
        Ok((items, total))
    }

    pub async fn find_by_mac(&self, mac: &str) -> Result<Option<BehaviorTerminal>, DbError> {
        let model = terminal_entity::Entity::find()
            .filter(terminal_entity::Column::Mac.eq(mac))
            .one(&self.db)
            .await
            .map_err(DbError::database)?;
        Ok(model.map(from_model))
    }

    pub async fn upsert(&self, terminal: BehaviorTerminal) -> Result<BehaviorTerminal, DbError> {
        if let Some(model) = terminal_entity::Entity::find()
            .filter(terminal_entity::Column::Mac.eq(terminal.mac.clone()))
            .one(&self.db)
            .await
            .map_err(DbError::database)?
        {
            let mut active: terminal_entity::ActiveModel = model.into();
            active.ip = Set(terminal.ip.clone());
            active.name = Set(terminal.name.clone());
            active.brand = Set(terminal.brand.clone());
            active.model = Set(terminal.model.clone());
            active.device_type = Set(type_to_str(terminal.device_type));
            active.online = Set(terminal.online);
            active.first_seen_ms = Set(terminal.first_seen_ms);
            active.last_seen_ms = Set(terminal.last_seen_ms);
            active.shared_flag = Set(terminal.shared_flag);
            let saved = active.update(&self.db).await.map_err(DbError::database)?;
            return Ok(from_model(saved));
        }
        let active = terminal_entity::ActiveModel {
            id: Set(DBId::new_v4()),
            mac: Set(terminal.mac.clone()),
            ip: Set(terminal.ip.clone()),
            name: Set(terminal.name.clone()),
            brand: Set(terminal.brand.clone()),
            model: Set(terminal.model.clone()),
            device_type: Set(type_to_str(terminal.device_type)),
            online: Set(terminal.online),
            first_seen_ms: Set(terminal.first_seen_ms),
            last_seen_ms: Set(terminal.last_seen_ms),
            shared_flag: Set(terminal.shared_flag),
        };
        let saved = active.insert(&self.db).await.map_err(DbError::database)?;
        Ok(from_model(saved))
    }

    pub async fn patch(
        &self,
        mac: &str,
        patch: BehaviorTerminalPatch,
    ) -> Result<Option<BehaviorTerminal>, DbError> {
        let Some(model) = terminal_entity::Entity::find()
            .filter(terminal_entity::Column::Mac.eq(mac))
            .one(&self.db)
            .await
            .map_err(DbError::database)?
        else {
            return Ok(None);
        };
        let mut active: terminal_entity::ActiveModel = model.into();
        if let Some(name) = patch.name {
            active.name = Set(Some(name));
        }
        if let Some(device_type) = patch.device_type {
            active.device_type = Set(type_to_str(device_type));
        }
        if let Some(shared_flag) = patch.shared_flag {
            active.shared_flag = Set(shared_flag);
        }
        let saved = active.update(&self.db).await.map_err(DbError::database)?;
        Ok(Some(from_model(saved)))
    }

    pub async fn append_event(&self, event: TerminalEvent) -> Result<(), DbError> {
        let active = event_entity::ActiveModel {
            id: Set(DBId::new_v4().to_string()),
            mac: Set(event.mac.clone()),
            ip: Set(event.ip.clone()),
            kind: Set(kind_to_str(event.kind)),
            ts_ms: Set(event.ts_ms),
        };
        active.insert(&self.db).await.map_err(DbError::database)?;
        if let Some(model) = terminal_entity::Entity::find()
            .filter(terminal_entity::Column::Mac.eq(event.mac))
            .one(&self.db)
            .await
            .map_err(DbError::database)?
        {
            let mut active: terminal_entity::ActiveModel = model.into();
            active.online = Set(event.kind == TerminalEventKind::Online);
            active.last_seen_ms = Set(event.ts_ms);
            if event.kind == TerminalEventKind::Online && !event.ip.is_empty() {
                active.ip = Set(event.ip.clone());
            }
            active.update(&self.db).await.map_err(DbError::database)?;
        }
        Ok(())
    }

    pub async fn list_events(
        &self,
        mac: Option<&str>,
        page: u32,
        page_size: u32,
    ) -> Result<(Vec<TerminalEvent>, u64), DbError> {
        let mut query = event_entity::Entity::find();
        if let Some(mac) = mac.filter(|m| !m.trim().is_empty()) {
            query = query.filter(event_entity::Column::Mac.eq(mac));
        }
        let models = query
            .order_by_desc(event_entity::Column::TsMs)
            .all(&self.db)
            .await
            .map_err(DbError::database)?;
        let total = models.len() as u64;
        let start = ((page.max(1) - 1) as usize) * (page_size.max(1) as usize);
        let items = models
            .into_iter()
            .skip(start)
            .take(page_size as usize)
            .map(|m| TerminalEvent {
                mac: m.mac,
                ip: m.ip,
                kind: kind_from_str(&m.kind),
                ts_ms: m.ts_ms,
            })
            .collect();
        Ok((items, total))
    }

    pub async fn stats(&self) -> Result<BehaviorTerminalStats, DbError> {
        let models =
            terminal_entity::Entity::find().all(&self.db).await.map_err(DbError::database)?;
        Ok(BehaviorTerminalStats {
            total: models.len() as u64,
            online: models.iter().filter(|m| m.online).count() as u64,
            shared: models.iter().filter(|m| m.shared_flag).count() as u64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::LandscapeDBServiceProvider;

    fn terminal(mac: &str) -> BehaviorTerminal {
        BehaviorTerminal {
            mac: mac.into(),
            ip: "192.168.77.2".into(),
            name: Some("PC".into()),
            brand: "Brand".into(),
            model: "X1".into(),
            device_type: TerminalType::Pc,
            online: false,
            first_seen_ms: 0.0,
            last_seen_ms: 0.0,
            shared_flag: false,
        }
    }

    #[tokio::test]
    async fn terminal_repository_upsert_patch_events_and_stats() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        let repo = provider.behavior_terminal_store();
        repo.upsert(terminal("aa:bb:cc:dd:ee:ff")).await.unwrap();
        assert_eq!(repo.list(None, None, 1, 20).await.unwrap().1, 1);
        let patched = repo
            .patch(
                "aa:bb:cc:dd:ee:ff",
                BehaviorTerminalPatch { name: Some("改".into()), ..Default::default() },
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(patched.name.as_deref(), Some("改"));
        repo.append_event(TerminalEvent {
            mac: "aa:bb:cc:dd:ee:ff".into(),
            ip: "192.168.77.2".into(),
            kind: TerminalEventKind::Online,
            ts_ms: 10.0,
        })
        .await
        .unwrap();
        assert_eq!(repo.list_events(Some("aa:bb:cc:dd:ee:ff"), 1, 20).await.unwrap().1, 1);
        assert!(repo.find_by_mac("aa:bb:cc:dd:ee:ff").await.unwrap().unwrap().online);
        let stats = repo.stats().await.unwrap();
        assert_eq!((stats.total, stats.online), (1, 1));
    }
}
