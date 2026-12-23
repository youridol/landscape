use axum::extract::{Path, Query, State};
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{
    AclL7BatchRequest, AclL7BatchResult, AclL7Conflict, AclL7Rule, AclL7RulePage,
    ConflictCandidate, ObjectRefStatus, ObjectRefStatusEntry, ProtocolRefStatus,
    ProtocolRefStatusEntry, ProtocolTree, ReferenceCatalog, conflict_ids, detect_acl_l7_conflicts,
};
use landscape_common::database::store::{ConfigStore, WriteMode};
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use crate::LandscapeApp;
use crate::api::JsonBody;
use crate::api::LandscapeApiResp;
use crate::error::LandscapeApiResult;

pub fn get_acl_l7_rule_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        .routes(routes!(get_acl_l7_rules))
        .routes(routes!(add_acl_l7_rule))
        .routes(routes!(get_acl_l7_rule, del_acl_l7_rule))
        .routes(routes!(get_acl_l7_conflicts))
        .routes(routes!(batch_enable_acl_l7_rules))
        .routes(routes!(batch_disable_acl_l7_rules))
        .routes(routes!(batch_delete_acl_l7_rules))
}

#[derive(Debug, Default, serde::Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AclL7RuleQuery {
    /// 1-based page number, default 1
    pub page: Option<u32>,
    /// page size, default 20, max 200
    pub page_size: Option<u32>,
    /// substring search over name / remark / source / destination
    pub keyword: Option<String>,
}

#[utoipa::path(
    get,
    path = "/acl-l7/rules",
    tag = "ACL L7 Rules",
    params(AclL7RuleQuery),
    responses((status = 200, description = "Success", body = CommonApiResp<AclL7RulePage>))
)]
async fn get_acl_l7_rules(
    State(state): State<LandscapeApp>,
    Query(query): Query<AclL7RuleQuery>,
) -> LandscapeApiResult<AclL7RulePage> {
    let items = state.managed.acl_l7_rule_store.list().await?;
    LandscapeApiResp::success(page_acl_l7_rules(items, &query))
}

fn with_protocol_names(mut rule: AclL7Rule) -> AclL7Rule {
    let catalog = ReferenceCatalog::builtin();
    rule.protocol_names = if rule.protocols.is_empty() {
        Vec::new()
    } else {
        ProtocolTree::builtin().resolve_names(&rule.protocols)
    };
    rule.protocol_ref_status = rule
        .protocols
        .iter()
        .map(|id| ProtocolRefStatusEntry {
            id: id.clone(),
            status: catalog.protocol_ref_status(id),
        })
        .collect();
    rule.object_ref_status = rule
        .match_set
        .object
        .iter()
        .map(|id| ObjectRefStatusEntry {
            id: id.clone(),
            status: catalog.object_ref_status(id),
        })
        .collect();
    let mut warnings = Vec::new();
    for entry in &rule.protocol_ref_status {
        match entry.status {
            ProtocolRefStatus::Active => {}
            ProtocolRefStatus::Deprecated => warnings.push(format!("协议已失效: {}", entry.id)),
            ProtocolRefStatus::Unknown => {
                warnings.push(format!("协议已失效: {} (unknown)", entry.id))
            }
        }
    }
    for entry in &rule.object_ref_status {
        match entry.status {
            ObjectRefStatus::Active => {}
            ObjectRefStatus::SourceDeprecated => warnings.push(format!("引用已失效: {}", entry.id)),
            ObjectRefStatus::DeletedPlaceholder => {
                warnings.push(format!("引用已删除: {}", entry.id))
            }
        }
    }
    rule.reference_warnings = warnings;
    rule
}

fn page_acl_l7_rules(mut items: Vec<AclL7Rule>, query: &AclL7RuleQuery) -> AclL7RulePage {
    items = items.into_iter().map(with_protocol_names).collect();
    if let Some(keyword) = query.keyword.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        let needle = keyword.to_lowercase();
        items.retain(|rule| {
            rule.name.to_lowercase().contains(&needle)
                || rule.remark.to_lowercase().contains(&needle)
                || rule.source.to_lowercase().contains(&needle)
                || rule.destination.to_lowercase().contains(&needle)
        });
    }

    items.sort_by(|a, b| a.prio.cmp(&b.prio).then_with(|| a.name.cmp(&b.name)));

    let total = items.len() as u64;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 200);
    let start = ((page - 1) as usize).saturating_mul(page_size as usize);
    let items = items.into_iter().skip(start).take(page_size as usize).collect();

    AclL7RulePage { items, total, page, page_size }
}

#[utoipa::path(
    get,
    path = "/acl-l7/rules/{id}",
    tag = "ACL L7 Rules",
    params(("id" = Uuid, Path, description = "acl_l7 rule ID")),
    responses((status = 200, description = "Success", body = CommonApiResp<AclL7Rule>))
)]
async fn get_acl_l7_rule(
    State(state): State<LandscapeApp>,
    Path(id): Path<Uuid>,
) -> LandscapeApiResult<Option<AclL7Rule>> {
    LandscapeApiResp::success(
        state.managed.acl_l7_rule_store.find_by_id(id).await?.map(with_protocol_names),
    )
}

#[utoipa::path(
    post,
    path = "/acl-l7/rules",
    tag = "ACL L7 Rules",
    request_body = AclL7Rule,
    responses((status = 200, description = "Success", body = CommonApiResp<AclL7Rule>))
)]
async fn add_acl_l7_rule(
    State(state): State<LandscapeApp>,
    JsonBody(mut rule): JsonBody<AclL7Rule>,
) -> LandscapeApiResult<AclL7Rule> {
    rule.protocol_names = Vec::new();
    let mode = if state.managed.acl_l7_rule_store.find_by_id(rule.id).await?.is_some() {
        WriteMode::Update
    } else {
        WriteMode::Insert
    };
    let saved = state.managed.acl_l7_rule_store.write(rule, mode).await?;
    crate::behavior::decision::recompile_and_apply(&state).await?;
    LandscapeApiResp::success(with_protocol_names(saved.new))
}

#[utoipa::path(
    delete,
    path = "/acl-l7/rules/{id}",
    tag = "ACL L7 Rules",
    params(("id" = Uuid, Path, description = "acl_l7 rule ID")),
    responses((status = 200, description = "Success"))
)]
async fn del_acl_l7_rule(
    State(state): State<LandscapeApp>,
    Path(id): Path<Uuid>,
) -> LandscapeApiResult<()> {
    state.managed.acl_l7_rule_store.delete_and_get(id).await?;
    crate::behavior::decision::recompile_and_apply(&state).await?;
    LandscapeApiResp::success(())
}

fn conflict_candidate(rule: &AclL7Rule) -> ConflictCandidate {
    ConflictCandidate {
        id: rule.id.to_string(),
        enable: rule.enable,
        prio: rule.prio,
        match_set: rule.match_set.clone(),
    }
}

#[utoipa::path(
    get,
    path = "/acl-l7/conflicts",
    tag = "ACL L7 Rules",
    responses((status = 200, description = "Success", body = CommonApiResp<Vec<AclL7Conflict>>))
)]
async fn get_acl_l7_conflicts(
    State(state): State<LandscapeApp>,
) -> LandscapeApiResult<Vec<AclL7Conflict>> {
    let rules = state.managed.acl_l7_rule_store.list().await?;
    let candidates = rules.iter().map(conflict_candidate).collect::<Vec<_>>();
    LandscapeApiResp::success(detect_acl_l7_conflicts(&candidates))
}

fn missing_ids(all: &[AclL7Rule], ids: &[Uuid]) -> Vec<Uuid> {
    let known: std::collections::HashSet<Uuid> = all.iter().map(|rule| rule.id).collect();
    ids.iter().copied().filter(|id| !known.contains(id)).collect()
}

fn conflict_uuid_ids(conflicts: &[AclL7Conflict]) -> Vec<Uuid> {
    conflict_ids(conflicts).into_iter().filter_map(|id| Uuid::parse_str(&id).ok()).collect()
}

#[utoipa::path(
    post,
    path = "/acl-l7/rules/batch/enable",
    tag = "ACL L7 Rules",
    request_body = AclL7BatchRequest,
    responses((status = 200, description = "Success", body = CommonApiResp<AclL7BatchResult>))
)]
async fn batch_enable_acl_l7_rules(
    State(state): State<LandscapeApp>,
    JsonBody(request): JsonBody<AclL7BatchRequest>,
) -> LandscapeApiResult<AclL7BatchResult> {
    let all = state.managed.acl_l7_rule_store.list().await?;
    let missing = missing_ids(&all, &request.ids);
    if !missing.is_empty() {
        return LandscapeApiResp::success(AclL7BatchResult {
            ok: false,
            changed: 0,
            conflict_ids: missing,
        });
    }
    let selected: std::collections::HashSet<Uuid> = request.ids.into_iter().collect();
    let mut hypothetical = all.clone();
    for rule in &mut hypothetical {
        if selected.contains(&rule.id) {
            rule.enable = true;
        }
    }
    let conflicts =
        detect_acl_l7_conflicts(&hypothetical.iter().map(conflict_candidate).collect::<Vec<_>>());
    if !conflicts.is_empty() {
        return LandscapeApiResp::success(AclL7BatchResult {
            ok: false,
            changed: 0,
            conflict_ids: conflict_uuid_ids(&conflicts),
        });
    }
    let targets: Vec<AclL7Rule> =
        hypothetical.into_iter().filter(|rule| selected.contains(&rule.id)).collect();
    let changed = targets.len() as u32;
    state.managed.acl_l7_rule_store.write_many(targets, WriteMode::Update).await?;
    crate::behavior::decision::recompile_and_apply(&state).await?;
    LandscapeApiResp::success(AclL7BatchResult { ok: true, changed, conflict_ids: vec![] })
}

#[utoipa::path(
    post,
    path = "/acl-l7/rules/batch/disable",
    tag = "ACL L7 Rules",
    request_body = AclL7BatchRequest,
    responses((status = 200, description = "Success", body = CommonApiResp<AclL7BatchResult>))
)]
async fn batch_disable_acl_l7_rules(
    State(state): State<LandscapeApp>,
    JsonBody(request): JsonBody<AclL7BatchRequest>,
) -> LandscapeApiResult<AclL7BatchResult> {
    let all = state.managed.acl_l7_rule_store.list().await?;
    let missing = missing_ids(&all, &request.ids);
    if !missing.is_empty() {
        return LandscapeApiResp::success(AclL7BatchResult {
            ok: false,
            changed: 0,
            conflict_ids: missing,
        });
    }
    let selected: std::collections::HashSet<Uuid> = request.ids.into_iter().collect();
    let mut targets: Vec<AclL7Rule> =
        all.into_iter().filter(|rule| selected.contains(&rule.id)).collect();
    let changed = targets.len() as u32;
    for rule in &mut targets {
        rule.enable = false;
    }
    state.managed.acl_l7_rule_store.write_many(targets, WriteMode::Update).await?;
    crate::behavior::decision::recompile_and_apply(&state).await?;
    LandscapeApiResp::success(AclL7BatchResult { ok: true, changed, conflict_ids: vec![] })
}

#[utoipa::path(
    post,
    path = "/acl-l7/rules/batch/delete",
    tag = "ACL L7 Rules",
    request_body = AclL7BatchRequest,
    responses((status = 200, description = "Success", body = CommonApiResp<AclL7BatchResult>))
)]
async fn batch_delete_acl_l7_rules(
    State(state): State<LandscapeApp>,
    JsonBody(request): JsonBody<AclL7BatchRequest>,
) -> LandscapeApiResult<AclL7BatchResult> {
    let all = state.managed.acl_l7_rule_store.list().await?;
    let missing = missing_ids(&all, &request.ids);
    if !missing.is_empty() {
        return LandscapeApiResp::success(AclL7BatchResult {
            ok: false,
            changed: 0,
            conflict_ids: missing,
        });
    }
    let ids: Vec<Uuid> =
        request.ids.into_iter().collect::<std::collections::HashSet<_>>().into_iter().collect();
    let changed = state.managed.acl_l7_rule_store.delete_many_atomic(&ids).await? as u32;
    crate::behavior::decision::recompile_and_apply(&state).await?;
    LandscapeApiResp::success(AclL7BatchResult { ok: true, changed, conflict_ids: vec![] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use landscape_common::behavior::AclL7Action;

    fn rule(name: &str, prio: u32) -> AclL7Rule {
        AclL7Rule {
            id: Uuid::new_v4(),
            enable: true,
            name: name.into(),
            prio,
            action: AclL7Action::Allow,
            enforcement_point: Default::default(),
            on_unclassified: Default::default(),
            rate_limit_scope: Default::default(),
            match_set: Default::default(),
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

    #[test]
    fn list_is_sorted_by_prio_and_paginated() {
        let items = vec![rule("b", 20), rule("a", 10), rule("c", 30)];
        let page = page_acl_l7_rules(
            items,
            &AclL7RuleQuery {
                page: Some(1),
                page_size: Some(2),
                ..Default::default()
            },
        );
        assert_eq!(page.total, 3);
        assert_eq!(page.page, 1);
        assert_eq!(page.page_size, 2);
        assert_eq!(page.items.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);

        let page2 = page_acl_l7_rules(
            vec![rule("b", 20), rule("a", 10), rule("c", 30)],
            &AclL7RuleQuery {
                page: Some(2),
                page_size: Some(2),
                ..Default::default()
            },
        );
        assert_eq!(page2.items.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["c"]);
    }

    #[test]
    fn keyword_filters_rule_name() {
        let items = vec![rule("视频网站", 10), rule("游戏", 20)];
        let page = page_acl_l7_rules(
            items,
            &AclL7RuleQuery {
                keyword: Some("视频".into()), ..Default::default()
            },
        );
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].name, "视频网站");
    }

    #[test]
    fn list_resolves_protocol_names_from_stable_ids() {
        let mut item = rule("视频规则", 1);
        item.protocols = vec!["p.video.short".into(), "g.social".into()];
        let page = page_acl_l7_rules(vec![item], &AclL7RuleQuery::default());
        assert_eq!(
            page.items[0].protocol_names,
            vec!["短视频".to_string(), "社交通信".to_string()]
        );
    }

    #[test]
    fn list_reports_object_ref_status_and_warnings() {
        let mut item = rule("引用规则", 1);
        item.match_set.object = vec!["geosite:category-ads-all".into(), "geosite:missing".into()];
        let page = page_acl_l7_rules(vec![item], &AclL7RuleQuery::default());
        assert_eq!(page.items[0].object_ref_status[0].status, ObjectRefStatus::Active);
        assert_eq!(page.items[0].object_ref_status[1].status, ObjectRefStatus::SourceDeprecated);
        assert!(page.items[0].reference_warnings.iter().any(|w| w.contains("geosite:missing")));
    }

    #[test]
    fn list_reports_unknown_protocol_ref_and_warning() {
        let mut item = rule("未知协议规则", 1);
        item.protocols = vec!["p.does.not.exist".into()];
        let page = page_acl_l7_rules(vec![item], &AclL7RuleQuery::default());
        assert_eq!(page.items[0].protocol_ref_status[0].status, ProtocolRefStatus::Unknown);
        assert!(page.items[0].reference_warnings.iter().any(|w| w.contains("p.does.not.exist")));
        assert!(page.items[0].reference_warnings.iter().any(|w| w.contains("协议已失效")));
    }

    #[test]
    fn conflict_detection_flags_same_prio_overlap_for_acl_l7_rules() {
        let mut left = rule("left", 10);
        left.match_set.custom = vec!["example.com".into()];
        let mut right = rule("right", 10);
        right.match_set.custom = vec!["example.com".into()];
        let left_id = left.id;
        let right_id = right.id;

        let conflicts =
            detect_acl_l7_conflicts(&[conflict_candidate(&left), conflict_candidate(&right)]);
        assert_eq!(conflicts.len(), 1);
        let mut expected = vec![left_id.to_string(), right_id.to_string()];
        expected.sort();
        assert_eq!(conflicts[0].rule_ids, expected);
        assert_eq!(conflict_uuid_ids(&conflicts).len(), 2);
    }
}
