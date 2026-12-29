//! Hierarchical branch folders (`feat/foo`) matching the macOS sidebar.
use leviathan_core::refs::BranchInfo;

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub path: String,
    pub branch: Option<BranchInfo>,
    pub children: Vec<Node>,
}

pub fn build(branches: &[BranchInfo], strip_prefix: Option<&str>) -> Vec<Node> {
    let mut root = Node { name: String::new(), path: String::new(), branch: None, children: vec![] };
    for branch in branches {
        let display = match strip_prefix {
            Some(prefix) if branch.name.starts_with(prefix) => branch.name[prefix.len()..].to_string(),
            _ => branch.name.clone(),
        };
        let parts: Vec<&str> = display.split('/').filter(|p| !p.is_empty()).collect();
        let parts = if parts.is_empty() { vec![display.as_str()] } else { parts };
        insert(&mut root, branch, &parts, strip_prefix.unwrap_or(""));
    }
    sort(&mut root.children);
    root.children
}

fn insert(node: &mut Node, branch: &BranchInfo, parts: &[&str], path_prefix: &str) {
    let head = parts[0];
    let full = if path_prefix.is_empty() { head.to_string() } else { format!("{path_prefix}/{head}") };
    if parts.len() == 1 {
        node.children.push(Node { name: head.to_string(), path: full, branch: Some(branch.clone()), children: vec![] });
        return;
    }
    if let Some(i) = node.children.iter().position(|c| c.branch.is_none() && c.name == head) {
        insert(&mut node.children[i], branch, &parts[1..], &full);
    } else {
        let mut folder = Node { name: head.to_string(), path: full.clone(), branch: None, children: vec![] };
        insert(&mut folder, branch, &parts[1..], &full);
        node.children.push(folder);
    }
}

fn sort(nodes: &mut [Node]) {
    for node in nodes.iter_mut() {
        sort(&mut node.children);
    }
    nodes.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
}

pub fn contains_head(node: &Node) -> bool {
    node.branch.as_ref().is_some_and(|b| b.is_head) || node.children.iter().any(contains_head)
}

pub fn leaf_count(node: &Node) -> usize {
    if node.branch.is_some() { 1 } else { node.children.iter().map(leaf_count).sum() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(name: &str) -> BranchInfo {
        BranchInfo {
            name: name.into(), full_name: format!("refs/heads/{name}"), target: "abc".into(),
            is_head: name == "main", upstream: None, ahead: 0, behind: 0, remote: None, worktree_path: None,
        }
    }

    #[test]
    fn slash_names_become_folders() {
        let tree = build(&[branch("main"), branch("feat/login"), branch("feat/ui")], None);
        assert_eq!(tree.len(), 2);
        let feat = tree.iter().find(|n| n.name == "feat").unwrap();
        assert_eq!(feat.children.len(), 2);
        assert_eq!(leaf_count(feat), 2);
    }
}
