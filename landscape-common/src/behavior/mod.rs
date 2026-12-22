//! 上网行为管理（landscape-behavior）的公共领域类型。

pub use landscape_behavior::acceptance::{AcceptanceCheck, run_acceptance_checks};
pub use landscape_behavior::audit::{AUDIT_DB_FILENAME, AuditEvent, AuditEventKind};
pub use landscape_behavior::audit_query::{AuditQueryParams, normalize_audit_query};
pub use landscape_behavior::conflict::{
    AclL7Conflict, ConflictCandidate, conflict_ids, detect_acl_l7_conflicts, matchset_overlaps,
};
pub use landscape_behavior::decision::PerFlowDecisionEntry;
pub use landscape_behavior::decision_compile::{
    DecisionRule, EnforcementPoint, OnUnclassified, compile_decision_table, stable_protocol_id,
};
pub use landscape_behavior::flow_match::{FlowDescriptor, RuleMatchShape, rule_matches_flow};
pub use landscape_behavior::learning::{
    LearnedFeature, LearnedFeatureStatus, ObservationAggregate, ObservationKey, ObservationWindow,
    learned_feature_fingerprint,
};
pub use landscape_behavior::policy::MatchSet;
pub use landscape_behavior::protocol_tree::{ProtocolLeaf, ProtocolNode, ProtocolTree};
pub use landscape_behavior::rate_limit::{BehaviorDimension, RateLimitScope};
pub use landscape_behavior::reference::{
    ObjectRefStatus, ObjectRefStatusEntry, ProtocolRefStatus, ProtocolRefStatusEntry,
    ReferenceCatalog,
};
pub use landscape_behavior::schedule::{ScheduleWindow, Weekday};
pub use landscape_behavior::terminal::{
    BehaviorTerminal, TerminalEvent, TerminalEventKind, TerminalType,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::utils::id::gen_database_uuid;
use crate::utils::time::get_f64_timestamp;

/// `acl_l7` 规则的动作。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AclL7Action {
    #[default]
    Allow,
    Block,
    Mark,
    RateLimit,
    Redirect,
}

fn default_acl_l7_enable() -> bool {
    true
}

/// 一条 `acl_l7` 规则。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AclL7Rule {
    #[serde(default = "gen_database_uuid")]
    #[cfg_attr(feature = "openapi", schema(required = false))]
    pub id: Uuid,
    #[serde(default = "default_acl_l7_enable")]
    pub enable: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub prio: u32,
    #[serde(default)]
    pub action: AclL7Action,
    #[serde(default)]
    pub enforcement_point: EnforcementPoint,
    #[serde(default)]
    pub on_unclassified: OnUnclassified,
    #[serde(default)]
    pub rate_limit_scope: RateLimitScope,
    #[serde(default)]
    pub match_set: MatchSet,
    #[serde(default)]
    pub protocols: Vec<String>,
    #[serde(default)]
    pub protocol_names: Vec<String>,
    #[serde(default)]
    pub protocol_ref_status: Vec<ProtocolRefStatusEntry>,
    #[serde(default)]
    pub object_ref_status: Vec<ObjectRefStatusEntry>,
    #[serde(default)]
    pub reference_warnings: Vec<String>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub destination: String,
    #[serde(default)]
    pub schedule: Vec<ScheduleWindow>,
    #[serde(default)]
    pub valid_until: Option<f64>,
    #[serde(default)]
    pub remark: String,
    #[serde(default = "get_f64_timestamp")]
    #[cfg_attr(feature = "openapi", schema(required = false))]
    pub update_at: f64,
}

impl crate::database::repository::LandscapeDBStore<Uuid> for AclL7Rule {
    fn get_id(&self) -> Uuid {
        self.id
    }

    fn get_update_at(&self) -> f64 {
        self.update_at
    }

    fn set_update_at(&mut self, ts: f64) {
        self.update_at = ts;
    }
}

impl crate::database::validator::ValidatableConfig for AclL7Rule {
    fn validate(&self) -> Result<(), crate::database::ServiceConfigError> {
        if self.name.trim().is_empty() {
            return Err(crate::database::ServiceConfigError::InvalidConfig {
                reason: "acl_l7 rule name must not be empty".into(),
            });
        }
        if let Err(reason) = landscape_behavior::schedule::validate_schedule(&self.schedule) {
            return Err(crate::database::ServiceConfigError::InvalidConfig { reason });
        }
        Ok(())
    }
}

/// `acl_l7` 规则列表的一页。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AclL7RulePage {
    pub items: Vec<AclL7Rule>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProtocolTreeGroup {
    pub id: String,
    pub name: String,
    pub children: Vec<ProtocolLeaf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProtocolTreeResponse {
    pub version: String,
    pub groups: Vec<ProtocolTreeGroup>,
    pub leaves: Vec<ProtocolLeaf>,
}

/// 地址对象 / IP-MAC 分组 / protocol_cidr_extension 的可选目录项。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorReferenceGroup {
    pub id: String,
    pub members: Vec<String>,
}

/// `/reference-catalog` 的响应：地址子组件「IP/MAC 分组选择」的数据源。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorReferenceCatalogResponse {
    pub address_objects: Vec<BehaviorReferenceGroup>,
    pub ip_mac_groups: Vec<BehaviorReferenceGroup>,
    pub protocol_cidr_extensions: Vec<BehaviorReferenceGroup>,
}

/// 行为管理「模块总览」的一条能力（来自验收账本：说明 + 测试名 + file:line）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorModuleCapability {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub test_name: String,
    #[serde(default)]
    pub file_line: String,
}

/// 一个行为模块的只读总览（16 个零生产入口模块的二级 tab 数据源）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorModuleOverview {
    pub id: String,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub capabilities: Vec<BehaviorModuleCapability>,
}

/// `/behavior/modules` 的响应：16 个模块的总览列表。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorModuleListResponse {
    pub modules: Vec<BehaviorModuleOverview>,
}

/// 一个行为模块的可编辑配置（`/behavior/modules/{module}/config`）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorModuleConfig {
    pub module: String,
    pub config: String,
    #[serde(default)]
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuditEventPage {
    pub items: Vec<AuditEvent>,
    pub total: u64,
    pub page: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuditAggRow {
    pub rule_id: u64,
    pub bucket_hour: u64,
    pub hit_count: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuditAggResponse {
    pub items: Vec<AuditAggRow>,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuditExportResponse {
    pub items: Vec<AuditEvent>,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DecisionTableResponse {
    pub count: u32,
    pub entries: Vec<PerFlowDecisionEntry>,
    #[serde(default)]
    pub written: u32,
    #[serde(default)]
    pub matched: u32,
    #[serde(default)]
    pub cleared: u32,
    /// 本次 apply 扫描到的 route cache slot 数（诊断用）。
    #[serde(default)]
    pub scanned: u32,
    #[serde(default)]
    pub epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AclL7BatchRequest {
    pub ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AclL7BatchResult {
    pub ok: bool,
    pub changed: u32,
    pub conflict_ids: Vec<Uuid>,
}

/// `/api/v1/behavior/terminal/list` 的一页。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorTerminalPage {
    pub items: Vec<BehaviorTerminal>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// `/api/v1/behavior/terminal/events` 的一页。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorTerminalEventPage {
    pub items: Vec<TerminalEvent>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// 终端统计（终端数 / 在线数 / 共享数）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorTerminalStats {
    pub total: u64,
    pub online: u64,
    pub shared: u64,
}

/// `PATCH /api/v1/behavior/terminal/{mac}` 的可选字段。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorTerminalPatch {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub device_type: Option<TerminalType>,
    #[serde(default)]
    pub shared_flag: Option<bool>,
}

/// `/api/v1/behavior/learning-policy/features` 的一页。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LearnedFeaturePage {
    pub items: Vec<LearnedFeature>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// 自学习特征按状态统计。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LearnedFeatureStats {
    pub total: u64,
    pub provisional: u64,
    pub confirmed: u64,
    pub deprecated: u64,
}

/// 行为模块通用业务记录（模块业务数据的持久化载体）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorModuleRecord {
    pub id: String,
    pub module: String,
    pub payload: String,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorModuleRecordPage {
    pub items: Vec<BehaviorModuleRecord>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorModuleRecordInput {
    pub payload: String,
}

/// `/api/v1/behavior/acceptance/selfcheck` 的响应：运行态验收场景结果（同场景批量覆盖 claim）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BehaviorAcceptanceReport {
    pub total: u32,
    pub passed: u32,
    pub failed: u32,
    pub checks: Vec<AcceptanceCheck>,
}
