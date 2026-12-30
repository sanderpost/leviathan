//! Graph ref-pill grouping: a local branch and its remote counterpart share one pill.
use leviathan_core::{graph::RefLabel, worktree::WorktreeInfo};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphPill {
    pub name: String,
    pub display: String,
    pub local: bool,
    pub remote: bool,
    pub remote_name: Option<String>,
    pub tag: bool,
    pub head: bool,
    pub current: bool,
    pub worktree_path: Option<String>,
    pub detached_worktree: bool,
    pub worktree_name: Option<String>,
}

impl GraphPill {
    pub fn remote_only(&self) -> bool {
        self.remote && !self.local
    }
}

fn display_name(label: &RefLabel) -> String {
    if label.kind == "remote" {
        label.name.split_once('/').map(|(_, rest)| rest.to_string()).unwrap_or_else(|| label.name.clone())
    } else {
        label.name.clone()
    }
}

/// Combine local+remote labels that share a short name, matching `RefPills` on macOS.
pub fn group_pills(refs: &[RefLabel]) -> Vec<GraphPill> {
    let mut out: Vec<GraphPill> = Vec::new();
    for r in refs {
        let display = display_name(r);
        if r.kind != "tag" && r.kind != "head" {
            if let Some(existing) = out.iter_mut().find(|p| p.display == display && !p.tag && !p.head) {
                if r.kind == "remote" {
                    existing.remote = true;
                    existing.remote_name = Some(r.name.clone());
                } else if r.kind == "local" {
                    existing.local = true;
                    existing.name = r.name.clone();
                    if existing.worktree_path.is_none() {
                        existing.worktree_path = r.worktree_path.clone();
                    }
                }
                existing.current = existing.current || r.is_current;
                continue;
            }
        }
        let mut pill = GraphPill {
            name: r.name.clone(),
            display: display.clone(),
            local: r.kind == "local",
            remote: r.kind == "remote",
            remote_name: (r.kind == "remote").then(|| r.name.clone()),
            tag: r.kind == "tag",
            head: r.kind == "head",
            current: r.is_current,
            worktree_path: r.worktree_path.clone(),
            detached_worktree: false,
            worktree_name: None,
        };
        if r.kind == "remote" {
            pill.display = display;
        }
        out.push(pill);
    }
    out
}

/// Append a pill for each detached linked worktree whose HEAD is this commit.
/// Matches macOS `RefPills`: skip the current worktree.
pub fn append_detached_worktree_pills(pills: &mut Vec<GraphPill>, commit: &str, trees: &[WorktreeInfo]) {
    for wt in trees {
        if wt.detached && !wt.is_current && wt.head.as_deref() == Some(commit) {
            pills.push(GraphPill {
                name: wt.name.clone(),
                display: wt.name.clone(),
                local: false,
                remote: false,
                remote_name: None,
                tag: false,
                head: false,
                current: false,
                worktree_path: Some(wt.path.clone()),
                detached_worktree: true,
                worktree_name: Some(wt.name.clone()),
            });
        }
    }
}

pub fn row_has_pills(refs: &[RefLabel], commit: &str, trees: &[WorktreeInfo]) -> bool {
    !refs.is_empty() || trees.iter().any(|wt| wt.detached && !wt.is_current && wt.head.as_deref() == Some(commit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use leviathan_core::graph::RefLabel;

    fn label(name: &str, kind: &str, current: bool) -> RefLabel {
        RefLabel { name: name.into(), kind: kind.into(), is_current: current, worktree_path: None }
    }

    #[test]
    fn local_and_remote_share_one_pill() {
        let pills = group_pills(&[
            label("develop", "local", true),
            label("origin/develop", "remote", false),
            label("v1.0", "tag", false),
        ]);
        assert_eq!(pills.len(), 2);
        assert!(pills[0].local && pills[0].remote && pills[0].current);
        assert_eq!(pills[0].display, "develop");
        assert_eq!(pills[0].remote_name.as_deref(), Some("origin/develop"));
        assert!(pills[1].tag);
    }

    #[test]
    fn remote_only_keeps_short_display_name() {
        let pills = group_pills(&[label("origin/feature", "remote", false)]);
        assert_eq!(pills[0].display, "feature");
        assert!(pills[0].remote_only());
    }

    fn tree(name: &str, head: &str, detached: bool, current: bool) -> leviathan_core::worktree::WorktreeInfo {
        leviathan_core::worktree::WorktreeInfo {
            path: format!("/tmp/{name}"),
            name: name.into(),
            head: Some(head.into()),
            branch: None,
            branch_short: None,
            detached,
            bare: false,
            is_main: false,
            is_current: current,
            locked: false,
            lock_reason: None,
            prunable: false,
            prunable_reason: None,
            main_path: "/tmp/repo".into(),
        }
    }

    #[test]
    fn detached_worktrees_append_pills_except_current() {
        let mut pills = group_pills(&[label("main", "local", true)]);
        append_detached_worktree_pills(&mut pills, "abc", &[
            tree("det-wt", "abc", true, false),
            tree("here", "abc", true, true),
            tree("other", "def", true, false),
        ]);
        assert_eq!(pills.len(), 2);
        assert!(pills[1].detached_worktree);
        assert_eq!(pills[1].display, "det-wt");
        assert_eq!(pills[1].worktree_path.as_deref(), Some("/tmp/det-wt"));
        assert!(row_has_pills(&[], "abc", &[tree("det-wt", "abc", true, false)]));
        assert!(!row_has_pills(&[], "abc", &[tree("here", "abc", true, true)]));
    }
}
