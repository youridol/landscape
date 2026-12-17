use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::policy::MatchSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UrlCategory {
    pub id: String,
    pub name: String,
    pub names: BTreeMap<String, String>,
    pub domains: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UrlLibrary {
    pub categories: Vec<UrlCategory>,
}

impl UrlLibrary {
    pub fn category_name(&self, id: &str, lang: &str) -> Option<&str> {
        let category = self.categories.iter().find(|category| category.id == id)?;
        category.names.get(lang).map(String::as_str).or(Some(category.name.as_str()))
    }

    pub fn classify_domain(&self, domain: &str) -> Option<&UrlCategory> {
        let host = domain.trim().trim_end_matches('.').to_ascii_lowercase();
        self.categories.iter().find(|category| {
            category.domains.iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
        })
    }

    /// 批量导入（去重、小写归一）；返回新增条数。
    pub fn import_domains(&mut self, category_id: &str, lines: &[String]) -> usize {
        let Some(category) = self.categories.iter_mut().find(|c| c.id == category_id) else {
            return 0;
        };
        let mut existing: BTreeSet<String> =
            category.domains.iter().map(|d| d.trim().to_ascii_lowercase()).collect();
        let mut added = 0;
        for line in lines {
            let domain = line.trim().to_ascii_lowercase();
            if domain.is_empty() || domain.starts_with('#') {
                continue;
            }
            if existing.insert(domain.clone()) {
                category.domains.push(domain);
                added += 1;
            }
        }
        added
    }

    /// 规则模型复用 MatchSet：URL 库分类以稳定 ID（`urlcat:<id>`）作为引用。
    pub fn category_matchset(&self, ids: &[String]) -> MatchSet {
        MatchSet {
            custom: ids.iter().map(|id| format!("urlcat:{id}")).collect(),
            object: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UrlListAction {
    Allow,
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UrlListEntry {
    pub domain: String,
    pub action: UrlListAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UrlFilterMode {
    /// HTTPS 不解密：只看 SNI / 域名。
    HttpsSni,
    /// 可选代理模式：TLS 解密后才可看完整 URL。
    TlsDecryptProxy,
}

/// 仅用 SNI / 域名匹配，不需要解密 HTTPS。
pub fn sni_domain_matches(host: &str, domain_suffix: &str) -> bool {
    let host = host.trim().to_ascii_lowercase();
    let suffix = domain_suffix.trim().trim_start_matches('.').to_ascii_lowercase();
    host == suffix || host.ends_with(&format!(".{suffix}"))
}

pub fn filter_url_by_sni(mode: UrlFilterMode, sni_or_domain: &str, entry: &UrlListEntry) -> bool {
    match mode {
        UrlFilterMode::HttpsSni => sni_domain_matches(sni_or_domain, &entry.domain),
        UrlFilterMode::TlsDecryptProxy => sni_domain_matches(sni_or_domain, &entry.domain),
    }
}

/// 第三方 URL 库对接：只收稳定 ID + 域名，不新造数据通道。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThirdPartyUrlSource {
    pub source_id: String,
    pub categories: Vec<UrlCategory>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> UrlLibrary {
        UrlLibrary {
            categories: vec![UrlCategory {
                id: "ads".into(),
                name: "广告".into(),
                names: BTreeMap::from([("en".to_string(), "Ads".to_string())]),
                domains: vec!["ads.example.com".into()],
            }],
        }
    }

    #[test]
    fn url_library_classifies_and_supports_multilanguage_names() {
        let lib = library();
        assert_eq!(lib.classify_domain("sub.ads.example.com").unwrap().id, "ads");
        assert_eq!(lib.category_name("ads", "en"), Some("Ads"));
        assert_eq!(lib.category_name("ads", "zh"), Some("广告"));
    }

    #[test]
    fn bulk_import_dedupes_case_insensitively() {
        let mut lib = library();
        let lines = vec!["a.com".into(), "A.COM".into(), "b.com".into(), "# comment".into()];
        assert_eq!(lib.import_domains("ads", &lines), 2);
        assert_eq!(lib.import_domains("ads", &lines), 0);
        assert_eq!(lib.categories[0].domains.len(), 3);
    }

    #[test]
    fn https_sni_domain_filter_without_decrypt_and_optional_proxy_mode() {
        let entry = UrlListEntry {
            domain: "example.com".into(),
            action: UrlListAction::Block,
        };
        assert!(sni_domain_matches("sub.example.com", "example.com"));
        assert!(filter_url_by_sni(UrlFilterMode::HttpsSni, "sub.example.com", &entry));
        assert!(filter_url_by_sni(UrlFilterMode::TlsDecryptProxy, "sub.example.com", &entry));
        assert!(!sni_domain_matches("notexample.com", "example.com"));
    }

    #[test]
    fn rule_model_reuses_matchset_and_stable_url_category_id() {
        let lib = library();
        let ms = lib.category_matchset(&["ads".to_string()]);
        assert!(ms.matches("urlcat:ads"));
        assert!(!ms.matches("urlcat:other"));
    }
}
