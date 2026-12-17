use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileType {
    Pdf,
    Zip,
    Png,
    Jpeg,
    Gzip,
    Unknown,
}

/// 真实文件类型按 magic 嗅探（不只看扩展名）。
pub fn sniff_file_type(bytes: &[u8]) -> FileType {
    if bytes.starts_with(b"%PDF-") {
        FileType::Pdf
    } else if bytes.starts_with(b"PK\x03\x04") {
        FileType::Zip
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        FileType::Png
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        FileType::Jpeg
    } else if bytes.starts_with(&[0x1F, 0x8B]) {
        FileType::Gzip
    } else {
        FileType::Unknown
    }
}

pub fn extension_of(file_name: &str) -> String {
    file_name.rsplit('.').next().unwrap_or("").to_ascii_lowercase()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DlpDirection {
    Upload,
    Download,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DlpRule {
    pub name: String,
    pub keywords: Vec<String>,
    pub regex: Vec<String>,
    pub weight: u32,
}

/// 对文本内容按关键字 / 正则加权评分。
pub fn score_dlp(content: &str, rules: &[DlpRule]) -> u32 {
    let mut score: u32 = 0;
    for rule in rules {
        let mut hit = false;
        for kw in &rule.keywords {
            if !kw.is_empty() && content.contains(kw) {
                hit = true;
                break;
            }
        }
        if !hit {
            for pattern in &rule.regex {
                if let Ok(re) = Regex::new(pattern)
                    && re.is_match(content)
                {
                    hit = true;
                    break;
                }
            }
        }
        if hit {
            score = score.saturating_add(rule.weight);
        }
    }
    score
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DlpPolicy {
    pub max_score: u32,
    pub blocked_extensions: Vec<String>,
    pub blocked_file_types: Vec<FileType>,
    pub allow_upload: bool,
    pub allow_download: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DlpVerdict {
    Allow,
    Block,
}

pub fn evaluate_dlp(
    policy: &DlpPolicy,
    file_name: &str,
    content: &[u8],
    direction: DlpDirection,
    text: &str,
    rules: &[DlpRule],
) -> DlpVerdict {
    if direction == DlpDirection::Upload && !policy.allow_upload {
        return DlpVerdict::Block;
    }
    if direction == DlpDirection::Download && !policy.allow_download {
        return DlpVerdict::Block;
    }
    if policy.blocked_extensions.iter().any(|ext| ext == &extension_of(file_name)) {
        return DlpVerdict::Block;
    }
    if policy.blocked_file_types.contains(&sniff_file_type(content)) {
        return DlpVerdict::Block;
    }
    if score_dlp(text, rules) >= policy.max_score {
        return DlpVerdict::Block;
    }
    DlpVerdict::Allow
}

/// 文件 DLP 走用户态旁路 / 代理：不承诺 eBPF 线速。
pub const DLP_MODE: &str = "userspace_bypass_or_proxy";
pub const DLP_EBPF_LINE_SPEED_CLAIMED: bool = false;

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> DlpPolicy {
        DlpPolicy {
            max_score: 10,
            blocked_extensions: vec!["exe".into()],
            blocked_file_types: vec![],
            allow_upload: true,
            allow_download: true,
        }
    }

    #[test]
    fn real_file_type_sniff_and_extension_detection() {
        assert_eq!(sniff_file_type(b"%PDF-1.7 hello"), FileType::Pdf);
        assert_eq!(sniff_file_type(b"PK\x03\x04xx"), FileType::Zip);
        assert_eq!(
            sniff_file_type(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            FileType::Png
        );
        assert_eq!(extension_of("Report.PDF"), "pdf");
    }

    #[test]
    fn upload_download_control_and_file_type_block() {
        let mut p = policy();
        assert_eq!(
            evaluate_dlp(&p, "a.txt", b"hi", DlpDirection::Upload, "hi", &[]),
            DlpVerdict::Allow
        );
        p.allow_upload = false;
        assert_eq!(
            evaluate_dlp(&p, "a.txt", b"hi", DlpDirection::Upload, "hi", &[]),
            DlpVerdict::Block
        );
        p.allow_upload = true;
        assert_eq!(
            evaluate_dlp(&p, "run.exe", b"hi", DlpDirection::Upload, "hi", &[]),
            DlpVerdict::Block
        );
        p.blocked_file_types.push(FileType::Pdf);
        assert_eq!(
            evaluate_dlp(&p, "a.pdf", b"%PDF-1", DlpDirection::Download, "", &[]),
            DlpVerdict::Block
        );
    }

    #[test]
    fn keyword_regex_and_weights_score() {
        let rules = vec![
            DlpRule {
                name: "secret".into(),
                keywords: vec!["机密".into()],
                regex: vec![],
                weight: 6,
            },
            DlpRule {
                name: "code".into(),
                keywords: vec![],
                regex: vec![r"\bapi[_-]?key\b".into()],
                weight: 5,
            },
        ];
        assert_eq!(score_dlp("这是机密内容", &rules), 6);
        assert_eq!(score_dlp("api_key = x", &rules), 5);
        assert_eq!(score_dlp("普通文本", &rules), 0);
        assert_eq!(score_dlp("机密 api_key", &rules), 11);
    }

    #[test]
    fn dlp_is_userspace_bypass_not_ebpf_line_speed() {
        assert_eq!(DLP_MODE, "userspace_bypass_or_proxy");
        assert!(!DLP_EBPF_LINE_SPEED_CLAIMED);
    }
}
