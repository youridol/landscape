//! `/behavior/modules` — 16 个零生产入口行为模块的只读「模块总览」入口。
//!
//! 数据源是同目录的 `behavior_module_catalog.json`（账本能力清单生成的静态只读目录）：
//! 每个模块一条总览 + 其能力条目（说明 / 测试名 / file:line）。
//! 这是「用户入口走得到」六环的第一环（API 路由）；生成类型、Vue 路由、菜单、
//! i18n、组件见 `scripts/verify/behavior_entry_reachability.py`。

use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

use axum::extract::Path;
use landscape_common::api_response::LandscapeApiResp as CommonApiResp;
use landscape_common::behavior::{
    BehaviorModuleConfig, BehaviorModuleListResponse, BehaviorModuleOverview,
};
use landscape_common::database::ServiceConfigError;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;
use crate::api::{JsonBody, LandscapeApiResp};
use crate::error::{LandscapeApiError, LandscapeApiResult};

const CATALOG_JSON: &str = include_str!("behavior_module_catalog.json");

#[derive(serde::Deserialize)]
struct CatalogFile {
    modules: Vec<BehaviorModuleOverview>,
}

fn catalog() -> &'static CatalogFile {
    static CATALOG: OnceLock<CatalogFile> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(CATALOG_JSON).expect("behavior_module_catalog.json must be valid JSON")
    })
}

pub fn is_known_module(module: &str) -> bool {
    catalog().modules.iter().any(|m| m.id == module)
}

fn module_configs() -> &'static RwLock<BTreeMap<String, BehaviorModuleConfig>> {
    static CONFIGS: OnceLock<RwLock<BTreeMap<String, BehaviorModuleConfig>>> = OnceLock::new();
    CONFIGS.get_or_init(|| RwLock::new(BTreeMap::new()))
}

fn ensure_known_module(module: &str) -> Result<(), LandscapeApiError> {
    if catalog().modules.iter().any(|m| m.id == module) {
        Ok(())
    } else {
        Err(LandscapeApiError::ServiceConfig(ServiceConfigError::NotFound {
            service_name: "behavior_module",
        }))
    }
}

pub fn get_behavior_module_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        .routes(routes!(list_behavior_modules))
        .routes(routes!(get_behavior_module_overview))
        .routes(routes!(get_behavior_module_config, put_behavior_module_config))
}

#[utoipa::path(
    get,
    path = "/modules",
    tag = "Behavior Modules",
    responses((status = 200, description = "Success", body = CommonApiResp<BehaviorModuleListResponse>))
)]
async fn list_behavior_modules() -> LandscapeApiResult<BehaviorModuleListResponse> {
    LandscapeApiResp::success(BehaviorModuleListResponse { modules: catalog().modules.clone() })
}

#[utoipa::path(
    get,
    path = "/modules/{module}",
    tag = "Behavior Modules",
    params(("module" = String, Path, description = "behavior module id")),
    responses(
        (status = 200, description = "Success", body = CommonApiResp<BehaviorModuleOverview>),
        (status = 404, description = "Unknown module id")
    )
)]
async fn get_behavior_module_overview(
    Path(module): Path<String>,
) -> LandscapeApiResult<BehaviorModuleOverview> {
    match catalog().modules.iter().find(|m| m.id == module).cloned() {
        Some(module) => LandscapeApiResp::success(module),
        None => Err(LandscapeApiError::ServiceConfig(ServiceConfigError::NotFound {
            service_name: "behavior_module",
        })),
    }
}

#[utoipa::path(
    get,
    path = "/modules/{module}/config",
    tag = "Behavior Modules",
    params(("module" = String, Path, description = "behavior module id")),
    responses(
        (status = 200, description = "Success", body = CommonApiResp<BehaviorModuleConfig>),
        (status = 404, description = "Unknown module id")
    )
)]
async fn get_behavior_module_config(
    Path(module): Path<String>,
) -> LandscapeApiResult<BehaviorModuleConfig> {
    ensure_known_module(&module)?;
    let config =
        module_configs().read().unwrap().get(&module).cloned().unwrap_or(BehaviorModuleConfig {
            module: module.clone(),
            config: "{}".into(),
            updated_at: 0.0,
        });
    LandscapeApiResp::success(config)
}

#[utoipa::path(
    put,
    path = "/modules/{module}/config",
    tag = "Behavior Modules",
    params(("module" = String, Path, description = "behavior module id")),
    request_body = String,
    responses(
        (status = 200, description = "Success", body = CommonApiResp<BehaviorModuleConfig>),
        (status = 404, description = "Unknown module id")
    )
)]
async fn put_behavior_module_config(
    Path(module): Path<String>,
    JsonBody(config): JsonBody<String>,
) -> LandscapeApiResult<BehaviorModuleConfig> {
    ensure_known_module(&module)?;
    let saved = BehaviorModuleConfig {
        module: module.clone(),
        config,
        updated_at: landscape_common::utils::time::get_f64_timestamp(),
    };
    module_configs().write().unwrap().insert(module, saved.clone());
    LandscapeApiResp::success(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIXTEEN: [&str; 16] = [
        "admission",
        "archive",
        "classify",
        "dns_security",
        "dpi",
        "feature_ops",
        "file_dlp",
        "learning_policy",
        "mail_protocol_audit",
        "performance",
        "shared_detection",
        "signature",
        "terminal",
        "third_party",
        "url_class",
        "value_added",
    ];

    #[test]
    fn catalog_covers_all_sixteen_zero_entry_modules() {
        let ids: Vec<&str> = catalog().modules.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids.len(), 16);
        for want in SIXTEEN {
            assert!(ids.contains(&want), "missing module {want}");
        }
    }

    #[test]
    fn catalog_capabilities_carry_test_name_and_file_line() {
        let terminal = catalog().modules.iter().find(|m| m.id == "terminal").unwrap();
        assert!(!terminal.capabilities.is_empty());
        let c = terminal.capabilities.iter().find(|c| c.id == "16-1").unwrap();
        assert!(c.test_name.contains("terminal_table_maintains_mac_ip_type_and_online_record"));
        assert!(c.file_line.contains("landscape-behavior/src/terminal.rs"));

        let empty = catalog().modules.iter().find(|m| m.id == "classify").unwrap();
        assert!(empty.capabilities.is_empty(), "classify is a placeholder module (empty state)");
    }

    #[test]
    fn unknown_module_error_is_404() {
        let err = LandscapeApiError::ServiceConfig(ServiceConfigError::NotFound {
            service_name: "behavior_module",
        });
        assert_eq!(err.http_status(), axum::http::StatusCode::NOT_FOUND);
    }
}
