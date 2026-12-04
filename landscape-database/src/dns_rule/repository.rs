use landscape_common::config::{DEFAULT_FLOW_ID, FlowId};
use landscape_common::database::error::DbError;
use landscape_common::database::store::Change;
use landscape_common::database::validator::{StoreValidator, ValidatableConfig};
use landscape_common::dns::rule::DNSRuleConfig;
use landscape_common::service::ServiceConfigError;
use sea_orm::{
    ColumnTrait, DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait, QueryFilter,
    TransactionTrait,
};

use crate::flow_rule::entity::{Column as FlowConfigColumn, FlowConfigEntity};
use crate::writer::{StoreWriter, UpsertErr, txn_retry_loop};
use crate::{
    DBId,
    dns_rule::entity::{
        DNSRuleConfigActiveModel, DNSRuleConfigColumn, DNSRuleConfigEntity, DNSRuleConfigModel,
    },
};

#[derive(Clone)]
pub struct DNSRuleRepository {
    db: DatabaseConnection,
}

impl DNSRuleRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub async fn find_by_id(&self, id: DBId) -> Result<Option<DNSRuleConfig>, DbErr> {
        Ok(DNSRuleConfigEntity::find_by_id(id).one(&self.db).await?.map(DNSRuleConfig::from))
    }

    // REPO_DESIGN: `impl_repository!` cannot run cross-domain validation inside
    // the write txn yet, so these methods hand-roll a `txn_retry_loop!` that
    // checks flow existence and writes the rule(s) in one transaction. Fold
    // them back into the macro once its redesign runs cross-domain validation
    // inside the write transaction.
    pub async fn checked_upsert_flow_rule(
        &self,
        mut config: DNSRuleConfig,
    ) -> Result<Change<DNSRuleConfig>, DbError> {
        self.validate_for_checked_write(&mut config).await?;
        let writer = StoreWriter::<DNSRuleConfigEntity, DNSRuleConfig>::new(self.db.clone());
        let (writer, config) = (&writer, &config);
        txn_retry_loop!(self, |txn| async move {
            Self::ensure_flow_exists(txn, config.flow_id).await?;
            Self::ensure_index_unique(txn, config).await?;
            crate::dns_wan_validation::ensure_redirect_flow_exists(txn, config.mark).await?;
            Self::ensure_wan_upstreams(txn, config).await?;
            writer.upsert_inner(txn, config.clone(), true).await
        })
    }

    pub async fn checked_upsert_flow_rules(
        &self,
        mut configs: Vec<DNSRuleConfig>,
    ) -> Result<Vec<Change<DNSRuleConfig>>, DbError> {
        for config in &mut configs {
            self.validate_for_checked_write(config).await?;
        }
        let writer = StoreWriter::<DNSRuleConfigEntity, DNSRuleConfig>::new(self.db.clone());
        let (writer, configs) = (&writer, &configs);
        txn_retry_loop!(self, |txn| async move {
            for config in configs.iter() {
                Self::ensure_flow_exists(txn, config.flow_id).await?;
                Self::ensure_index_unique(txn, config).await?;
                crate::dns_wan_validation::ensure_redirect_flow_exists(txn, config.mark).await?;
                Self::ensure_wan_upstreams(txn, config).await?;
            }
            writer.upsert_many_inner(txn, configs, true).await
        })
    }

    /// Mirrors the validation sequence `impl_repository!` injects into
    /// `checked_upsert`. These checks are in-memory or same-table reads, so
    /// the row-level optimistic lock already closes their races; they stay
    /// outside the write txn.
    async fn validate_for_checked_write(&self, config: &mut DNSRuleConfig) -> Result<(), DbError> {
        if let Err(error) = ValidatableConfig::validate(config) {
            return Err(DbError::Validation(error));
        }
        if let Err(error) = StoreValidator::<DNSRuleConfig>::check_zone(self, config).await {
            return Err(DbError::Validation(error));
        }
        if let Err(error) = StoreValidator::<DNSRuleConfig>::validate_cross(self, config).await {
            return Err(DbError::Validation(error));
        }
        Ok(())
    }

    /// Reads the owning flow inside the caller's write txn; `DEFAULT_FLOW_ID`
    /// is the implicit flow for seeded rules and has no `FlowConfig` row.
    /// A validation rejection maps to `UpsertErr::Database`: no retry, the
    /// txn rolls back and the error surfaces unchanged.
    async fn ensure_flow_exists(
        txn: &DatabaseTransaction,
        flow_id: FlowId,
    ) -> Result<(), UpsertErr> {
        if flow_id == DEFAULT_FLOW_ID {
            return Ok(());
        }
        let exists =
            FlowConfigEntity::find().filter(FlowConfigColumn::FlowId.eq(flow_id)).one(txn).await?;
        if exists.is_none() {
            return Err(UpsertErr::Database(DbError::Validation(
                ServiceConfigError::InvalidConfig {
                    reason: format!("flow {flow_id} does not exist"),
                },
            )));
        }
        Ok(())
    }

    /// 同一 Flow 内 `(flow_id, index)` 不允许重复：不同 `id` 撞同一 `index` 直接拒绝。
    ///
    /// 为什么必须有（2026-12-06 真机故障）：
    ///   DNS 规则表主键是 UUID，本来**没有** `(flow_id, index)` 唯一约束；而数据面引擎
    ///   `landscape-dns::server::builder::build_flow` 用 `BTreeMap<index>` 存规则，
    ///   同一个 index 的两条会被后者**静默顶掉**。用户手工"加一条直连域名"若 index
    ///   与兜底规则(index=10000, source=[]) 相同，兜底被顶掉 → 该 Flow 失去唯一
    ///   match-all → 未命中其他规则的域名 `find_match()` 返回 None → 整条 Flow
    ///   解析失败、必须停用 Flow 才恢复。在写入口拒绝重复，从根上杜绝这种静默丢失。
    ///
    /// 同 `id` 的原地更新（改内容/改名）不受影响——它排除自身。
    async fn ensure_index_unique(
        txn: &DatabaseTransaction,
        config: &DNSRuleConfig,
    ) -> Result<(), UpsertErr> {
        let dup = DNSRuleConfigEntity::find()
            .filter(DNSRuleConfigColumn::FlowId.eq(config.flow_id))
            .filter(DNSRuleConfigColumn::Index.eq(config.index))
            .filter(DNSRuleConfigColumn::Id.ne(config.id))
            .one(txn)
            .await?;
        if dup.is_some() {
            return Err(UpsertErr::Conflict);
        }
        Ok(())
    }

    async fn ensure_wan_upstreams(
        txn: &DatabaseTransaction,
        config: &DNSRuleConfig,
    ) -> Result<(), UpsertErr> {
        use crate::dns_upstream::entity::DnsUpstreamConfigEntity;
        use crate::wan_link::entity::WanLinkConfigEntity;
        use landscape_common::dns::config::DnsUpstreamConfig;
        use landscape_common::{flow::config::FlowConfig, wan_link::WanLinkConfig};
        if config.wan_upstreams.is_empty() {
            if DnsUpstreamConfigEntity::find_by_id(config.upstream_id).one(txn).await?.is_none() {
                return Err(UpsertErr::Database(DbError::Validation(
                    ServiceConfigError::InvalidConfig {
                        reason: format!("DNS upstream {} does not exist", config.upstream_id),
                    },
                )));
            }
            return Ok(());
        }
        let flows: Vec<_> = FlowConfigEntity::find()
            .filter(FlowConfigColumn::FlowId.eq(config.flow_id))
            .all(txn)
            .await?
            .into_iter()
            .map(FlowConfig::from)
            .collect();
        let links: Vec<_> = WanLinkConfigEntity::find()
            .all(txn)
            .await?
            .into_iter()
            .map(WanLinkConfig::from)
            .collect();
        let upstreams: Vec<_> = DnsUpstreamConfigEntity::find()
            .all(txn)
            .await?
            .into_iter()
            .map(DnsUpstreamConfig::from)
            .collect();
        crate::dns_wan_validation::validate_rule_wan_flow(config, &flows)
            .and_then(|()| {
                crate::dns_wan_validation::validate_rule_wan_refs(config, &links, &upstreams)
            })
            .map_err(|error| UpsertErr::Database(DbError::Validation(error)))?;
        Ok(())
    }
}

crate::impl_repository!(
    DNSRuleRepository,
    DNSRuleConfigModel,
    DNSRuleConfigEntity,
    DNSRuleConfigActiveModel,
    DNSRuleConfig,
    DBId
);

crate::impl_flow_store!(DNSRuleRepository, DNSRuleConfigModel, DNSRuleConfigEntity);

#[async_trait::async_trait]
impl landscape_common::database::validator::StoreValidator<DNSRuleConfig> for DNSRuleRepository {
    async fn check_zone(
        &self,
        _config: &DNSRuleConfig,
    ) -> Result<(), landscape_common::service::ServiceConfigError> {
        Ok(())
    }

    async fn validate_cross(
        &self,
        config: &mut DNSRuleConfig,
    ) -> Result<(), landscape_common::service::ServiceConfigError> {
        if let Some(existing) = self
            .find_by_id(config.id)
            .await
            .map_err(landscape_common::service::ServiceConfigError::internal)?
            && existing.flow_id != config.flow_id
        {
            return Err(landscape_common::service::ServiceConfigError::InvalidConfig {
                reason: format!(
                    "flow_id of DNS rule '{}' cannot be changed after creation",
                    config.id
                ),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod flow_existence_tests {
    use landscape_common::config::FlowId;
    use landscape_common::database::error::DbError;
    use landscape_common::database::store::ConfigStore;
    use landscape_common::dns::rule::{DNSRuleConfig, FilterResult};
    use landscape_common::flow::config::FlowConfig;
    use sea_orm::prelude::Uuid;

    use crate::provider::LandscapeDBServiceProvider;

    fn flow(flow_id: FlowId) -> FlowConfig {
        FlowConfig {
            id: Uuid::new_v4(),
            enable: true,
            flow_id,
            failover: Default::default(),
            flow_match_rules: vec![],
            flow_targets: vec![],
            name: String::new(),
            remark: String::new(),
            update_at: 0.0,
        }
    }

    fn dns_rule(flow_id: FlowId) -> DNSRuleConfig {
        DNSRuleConfig {
            id: Uuid::new_v4(),
            name: format!("dns-{flow_id}"),
            index: 0,
            enable: true,
            filter: FilterResult::default(),
            upstream_id: Uuid::new_v4(),
            wan_upstreams: vec![],
            resolved_wan: None,
            mark: Default::default(),
            source: vec![],
            flow_id,
            update_at: 0.0,
        }
    }

    async fn rule_with_upstream(
        provider: &LandscapeDBServiceProvider,
        flow_id: FlowId,
    ) -> DNSRuleConfig {
        let mut rule = dns_rule(flow_id);
        let upstream = landscape_common::dns::config::DnsUpstreamConfig::default();
        rule.upstream_id = upstream.id;
        provider.dns_upstream_config_store().upsert(upstream).await.unwrap();
        rule
    }

    #[tokio::test]
    async fn upsert_flow_rule_succeeds_when_flow_exists() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        provider.flow_rule_store().upsert(flow(7)).await.unwrap();

        let rule = rule_with_upstream(&provider, 7).await;
        provider.dns_rule_store().checked_upsert_flow_rule(rule.clone()).await.unwrap();

        let stored = provider.dns_rule_store().find_by_id(rule.id).await.unwrap();
        assert_eq!(stored.map(|rule| rule.flow_id), Some(7));
    }

    #[tokio::test]
    async fn upsert_flow_rule_rejects_missing_flow() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;

        let rule = rule_with_upstream(&provider, 99).await;
        let result = provider.dns_rule_store().checked_upsert_flow_rule(rule.clone()).await;

        assert!(matches!(result, Err(DbError::Validation(_))));
        assert!(provider.dns_rule_store().find_by_id(rule.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn default_flow_rule_succeeds_without_flow_config() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;

        let rule = rule_with_upstream(&provider, landscape_common::config::DEFAULT_FLOW_ID).await;
        provider.dns_rule_store().checked_upsert_flow_rule(rule.clone()).await.unwrap();

        let stored = provider.dns_rule_store().find_by_id(rule.id).await.unwrap();
        assert_eq!(stored.map(|rule| rule.flow_id), Some(0));
    }

    #[tokio::test]
    async fn batch_upsert_rejects_all_when_any_flow_missing() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        provider.flow_rule_store().upsert(flow(7)).await.unwrap();

        let good = rule_with_upstream(&provider, 7).await;
        let bad = rule_with_upstream(&provider, 99).await;
        let result =
            provider.dns_rule_store().checked_upsert_flow_rules(vec![good.clone(), bad]).await;

        assert!(matches!(result, Err(DbError::Validation(_))));
        assert!(provider.dns_rule_store().find_by_id(good.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn duplicate_index_in_same_flow_is_rejected() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        provider.flow_rule_store().upsert(flow(7)).await.unwrap();

        let mut a = rule_with_upstream(&provider, 7).await;
        a.index = 10000;
        provider.dns_rule_store().checked_upsert_flow_rule(a.clone()).await.unwrap();

        // 不同 id、同 flow + 同 index → 必须冲突，且不落库
        let mut b = rule_with_upstream(&provider, 7).await;
        b.index = 10000;
        let result = provider.dns_rule_store().checked_upsert_flow_rule(b.clone()).await;
        assert!(
            matches!(result, Err(DbError::Conflict)),
            "same flow+index with a different id must be rejected (BTreeMap<index> would shadow it)"
        );
        assert!(provider.dns_rule_store().find_by_id(b.id).await.unwrap().is_none());
        // 原有那条仍在
        assert!(provider.dns_rule_store().find_by_id(a.id).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn same_id_same_index_update_is_allowed() {
        let provider = LandscapeDBServiceProvider::mem_test_db().await;
        provider.flow_rule_store().upsert(flow(7)).await.unwrap();

        let mut a = rule_with_upstream(&provider, 7).await;
        a.index = 200;
        provider.dns_rule_store().checked_upsert_flow_rule(a.clone()).await.unwrap();

        // 同 id、同 index、仅改内容 → 放行（原地更新）。
        // 必须取回落库后的记录：update_at 已被服务端刷新，用旧的 0.0 会撞乐观锁(Conflict)。
        let mut a2 = provider.dns_rule_store().find_by_id(a.id).await.unwrap().unwrap();
        a2.name = "renamed".to_string();
        provider.dns_rule_store().checked_upsert_flow_rule(a2.clone()).await.unwrap();
        let stored = provider.dns_rule_store().find_by_id(a.id).await.unwrap().unwrap();
        assert_eq!(stored.name, "renamed");
    }
}
