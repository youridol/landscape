use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolNode {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub children: Vec<ProtocolNode>,
}

impl ProtocolNode {
    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProtocolLeaf {
    pub id: String,
    pub name: String,
    pub group_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolTree {
    pub version: String,
    pub groups: Vec<ProtocolNode>,
}

impl ProtocolTree {
    pub fn builtin() -> Self {
        Self {
            version: "2026-12-17".to_string(),
            groups: vec![
                ProtocolNode {
                    id: "g.video".into(),
                    name: "视频".into(),
                    children: vec![
                        ProtocolNode {
                            id: "p.video.short".into(),
                            name: "短视频".into(),
                            children: vec![],
                        },
                        ProtocolNode {
                            id: "p.video.long".into(),
                            name: "长视频".into(),
                            children: vec![],
                        },
                    ],
                },
                ProtocolNode {
                    id: "g.social".into(),
                    name: "社交通信".into(),
                    children: vec![ProtocolNode {
                        id: "p.social.chat".into(),
                        name: "即时通讯".into(),
                        children: vec![],
                    }],
                },
                ProtocolNode {
                    id: "g.game".into(),
                    name: "游戏".into(),
                    children: vec![ProtocolNode {
                        id: "p.game.online".into(),
                        name: "网络游戏".into(),
                        children: vec![],
                    }],
                },
                ProtocolNode {
                    id: "g.office".into(),
                    name: "办公".into(),
                    children: vec![ProtocolNode {
                        id: "p.office.docs".into(),
                        name: "在线文档".into(),
                        children: vec![],
                    }],
                },
                ProtocolNode {
                    id: "g.learned".into(),
                    name: "自学习协议".into(),
                    children: vec![],
                },
            ],
        }
    }

    /// 下一版协议树：同一批稳定 ID 换显示名，并新增一个叶子。
    pub fn next_version() -> Self {
        let mut tree = Self::builtin();
        tree.version = "2026-12-18".to_string();
        for group in &mut tree.groups {
            for leaf in &mut group.children {
                if leaf.id == "p.video.short" {
                    leaf.name = "短视频（新）".to_string();
                }
            }
            if group.id == "g.video" {
                group.children.push(ProtocolNode {
                    id: "p.video.live".into(),
                    name: "直播".into(),
                    children: vec![],
                });
            }
        }
        tree
    }

    pub fn find(&self, id: &str) -> Option<&ProtocolNode> {
        fn find_in<'a>(nodes: &'a [ProtocolNode], id: &str) -> Option<&'a ProtocolNode> {
            for node in nodes {
                if node.id == id {
                    return Some(node);
                }
                if let Some(found) = find_in(&node.children, id) {
                    return Some(found);
                }
            }
            None
        }
        find_in(&self.groups, id)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.find(id).is_some()
    }

    pub fn name_of(&self, id: &str) -> Option<&str> {
        self.find(id).map(|node| node.name.as_str())
    }

    pub fn leaf_ids(&self) -> Vec<String> {
        fn collect(nodes: &[ProtocolNode], out: &mut Vec<String>) {
            for node in nodes {
                if node.is_leaf() {
                    if !node.id.starts_with("g.") {
                        out.push(node.id.clone());
                    }
                } else {
                    collect(&node.children, out);
                }
            }
        }
        let mut out = Vec::new();
        collect(&self.groups, &mut out);
        out
    }

    pub fn leaves(&self) -> Vec<ProtocolLeaf> {
        fn collect(nodes: &[ProtocolNode], path: &mut Vec<String>, out: &mut Vec<ProtocolLeaf>) {
            for node in nodes {
                if node.is_leaf() {
                    if !node.id.starts_with("g.") {
                        out.push(ProtocolLeaf {
                            id: node.id.clone(),
                            name: node.name.clone(),
                            group_ids: path.clone(),
                        });
                    }
                } else {
                    path.push(node.id.clone());
                    collect(&node.children, path, out);
                    path.pop();
                }
            }
        }
        let mut out = Vec::new();
        let mut path = Vec::new();
        collect(&self.groups, &mut path, &mut out);
        out
    }

    pub fn search(&self, keyword: &str) -> Self {
        let needle = keyword.trim().to_lowercase();
        if needle.is_empty() {
            return self.clone();
        }
        fn filter_node(node: &ProtocolNode, needle: &str) -> Option<ProtocolNode> {
            if node.name.to_lowercase().contains(needle) {
                return Some(node.clone());
            }
            let children: Vec<ProtocolNode> =
                node.children.iter().filter_map(|child| filter_node(child, needle)).collect();
            if children.is_empty() {
                None
            } else {
                Some(ProtocolNode {
                    id: node.id.clone(),
                    name: node.name.clone(),
                    children,
                })
            }
        }
        Self {
            version: self.version.clone(),
            groups: self.groups.iter().filter_map(|node| filter_node(node, &needle)).collect(),
        }
    }

    pub fn resolve_names(&self, ids: &[String]) -> Vec<String> {
        ids.iter().map(|id| self.name_of(id).unwrap_or(id).to_string()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_tree_has_version_groups_and_leaves() {
        let tree = ProtocolTree::builtin();
        assert_eq!(tree.version, "2026-12-17");
        assert_eq!(tree.groups.len(), 5);
        assert!(
            tree.groups
                .iter()
                .filter(|group| group.id != "g.learned")
                .all(|group| !group.children.is_empty())
        );
        assert_eq!(tree.name_of("g.learned"), Some("自学习协议"));
        assert_eq!(tree.leaf_ids().len(), 5);
        assert_eq!(tree.name_of("p.video.short"), Some("短视频"));
        assert_eq!(tree.name_of("g.video"), Some("视频"));
    }

    #[test]
    fn search_keeps_ancestors() {
        let tree = ProtocolTree::builtin().search("短视频");
        assert_eq!(tree.groups.len(), 1);
        assert_eq!(tree.groups[0].id, "g.video");
        assert_eq!(tree.groups[0].children.len(), 1);
        assert_eq!(tree.groups[0].children[0].id, "p.video.short");
    }

    #[test]
    fn group_search_returns_whole_subtree() {
        let tree = ProtocolTree::builtin().search("视频");
        let video = tree.find("g.video").unwrap();
        assert_eq!(video.children.len(), 2);
    }

    #[test]
    fn ids_stay_resolvable_after_version_switch() {
        let old = ProtocolTree::builtin();
        let next = ProtocolTree::next_version();
        assert_eq!(old.version, "2026-12-17");
        assert_eq!(next.version, "2026-12-18");
        for id in old.leaf_ids() {
            assert!(old.contains(&id));
            assert!(next.contains(&id), "stable id {id} must survive a protocol tree version bump");
        }
        assert_eq!(old.name_of("p.video.short"), Some("短视频"));
        assert_eq!(next.name_of("p.video.short"), Some("短视频（新）"));
    }

    #[test]
    fn resolve_names_uses_stable_ids() {
        let tree = ProtocolTree::builtin();
        let ids = vec!["p.video.short".to_string(), "g.social".to_string()];
        assert_eq!(tree.resolve_names(&ids), vec!["短视频".to_string(), "社交通信".to_string()]);
    }
}
