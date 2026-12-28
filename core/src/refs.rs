//! Branches, remotes, tags and stashes for the sidebar.
use crate::error::Result;
use git2::{BranchType, Repository};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct BranchInfo {
    pub name: String,
    pub full_name: String,
    pub target: String,
    pub is_head: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub remote: Option<String>,
    pub worktree_path: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TagInfo {
    pub name: String,
    pub target: String,
    pub oid: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct StashInfo {
    pub index: usize,
    pub message: String,
    pub target: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RemoteInfo {
    pub name: String,
    pub url: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RefsInfo {
    pub local: Vec<BranchInfo>,
    #[serde(serialize_with = "serialize_remote_branches")]
    pub remote: Vec<BranchInfo>,
    pub tags: Vec<TagInfo>,
    pub stashes: Vec<StashInfo>,
    pub remotes: Vec<RemoteInfo>,
    pub detached: bool,
}

// Local branches include a nullable worktree_path; remote branches omit it.
fn serialize_remote_branches<S: serde::Serializer>(branches: &[BranchInfo], serializer: S) -> std::result::Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct RemoteBranch<'a> {
        name: &'a str,
        full_name: &'a str,
        target: &'a str,
        is_head: bool,
        upstream: Option<&'a str>,
        ahead: usize,
        behind: usize,
        remote: Option<&'a str>,
    }
    serializer.collect_seq(branches.iter().map(|b| RemoteBranch {
        name: &b.name,
        full_name: &b.full_name,
        target: &b.target,
        is_head: b.is_head,
        upstream: b.upstream.as_deref(),
        ahead: b.ahead,
        behind: b.behind,
        remote: b.remote.as_deref(),
    }))
}

pub fn refs(repo: &mut Repository) -> Result<RefsInfo> {
    let mut stashes = Vec::new();
    let _ = repo.stash_foreach(|index, message, oid| {
        stashes.push(StashInfo { index, message: message.into(), target: oid.to_string() });
        true
    });

    let wt_map = crate::worktree::branch_worktree_map(repo);
    let mut local = Vec::new();
    for b in repo.branches(Some(BranchType::Local))? {
        let (b, _) = b?;
        let name = b.name()?.unwrap_or("").to_string();
        let full_name = b.get().name().unwrap_or("");
        let target = b.get().target();
        let (mut upstream, mut ahead, mut behind) = (None, 0usize, 0usize);
        if let Ok(up) = b.upstream() {
            upstream = up.name().ok().flatten().map(String::from);
            if let (Some(l), Some(u)) = (target, up.get().target()) {
                if let Ok((a, bh)) = repo.graph_ahead_behind(l, u) {
                    ahead = a;
                    behind = bh;
                }
            }
        }
        local.push(BranchInfo {
            name,
            full_name: full_name.into(),
            target: target.map(|t| t.to_string()).unwrap_or_default(),
            is_head: b.is_head(),
            upstream,
            ahead,
            behind,
            remote: None,
            worktree_path: wt_map.get(full_name).cloned(),
        });
    }

    let mut remote = Vec::new();
    for b in repo.branches(Some(BranchType::Remote))? {
        let (b, _) = b?;
        let name = b.name()?.unwrap_or("").to_string();
        if name.ends_with("/HEAD") {
            continue;
        }
        let remote_name = name.split_once('/').map(|(r, _)| r.to_string());
        let target = b.get().target().or_else(|| b.get().resolve().ok().and_then(|r| r.target()));
        remote.push(BranchInfo {
            name,
            full_name: b.get().name().unwrap_or("").into(),
            target: target.map(|t| t.to_string()).unwrap_or_default(),
            is_head: false,
            upstream: None,
            ahead: 0,
            behind: 0,
            remote: remote_name,
            worktree_path: None,
        });
    }

    let mut tag_names: Vec<String> = repo.tag_names(None)?.iter().flatten().map(String::from).collect();
    tag_names.sort_by(|a, b| compare_tag_names(a, b));
    let mut tags = Vec::with_capacity(tag_names.len());
    for name in tag_names {
        let target = repo
            .revparse_single(&format!("refs/tags/{name}"))
            .ok()
            .and_then(|o| o.peel_to_commit().ok())
            .map(|c| c.id().to_string())
            .unwrap_or_default();
        let oid = repo.refname_to_id(&format!("refs/tags/{name}")).map(|o| o.to_string()).unwrap_or_default();
        tags.push(TagInfo { name, target, oid });
    }

    let mut remotes = Vec::new();
    for name in repo.remotes()?.iter().flatten() {
        let url = repo.find_remote(name).ok().and_then(|r| r.url().map(String::from));
        remotes.push(RemoteInfo { name: name.into(), url });
    }

    Ok(RefsInfo {
        local,
        remote,
        tags,
        stashes,
        remotes,
        detached: repo.head_detached().unwrap_or(false),
    })
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedSemver {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<String>,
}

fn parse_semver(tag: &str) -> Option<ParsedSemver> {
    let s = tag.strip_prefix('v').or_else(|| tag.strip_prefix('V')).unwrap_or(tag);
    // Strip optional build metadata (+...).
    let s = s.split_once('+').map(|(a, _)| a).unwrap_or(s);
    let (core, pre_str) = match s.split_once('-') {
        Some((c, p)) if !p.is_empty() => (c, Some(p)),
        Some(_) => return None,
        None => (s, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let major = parts[0].parse::<u64>().ok()?;
    let minor = parts[1].parse::<u64>().ok()?;
    let patch = if parts.len() == 3 { parts[2].parse::<u64>().ok()? } else { 0 };
    let pre = match pre_str {
        Some(p) => p.split('.').map(String::from).collect(),
        None => Vec::new(),
    };
    Some(ParsedSemver { major, minor, patch, pre })
}

fn compare_semver_asc(a: &ParsedSemver, b: &ParsedSemver) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    a.major
        .cmp(&b.major)
        .then(a.minor.cmp(&b.minor))
        .then(a.patch.cmp(&b.patch))
        .then_with(|| match (a.pre.is_empty(), b.pre.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                for (x, y) in a.pre.iter().zip(b.pre.iter()) {
                    let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
                        (Ok(nx), Ok(ny)) => nx.cmp(&ny),
                        (Ok(_), Err(_)) => Ordering::Less,
                        (Err(_), Ok(_)) => Ordering::Greater,
                        (Err(_), Err(_)) => x.cmp(y),
                    };
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                a.pre.len().cmp(&b.pre.len())
            }
        })
}

/// GitKraken-style tag ordering (`compareSemverOrAlpha`):
/// non-semver tags first sorted A->Z (case-insensitive), followed by semver tags
/// sorted newest/highest first (`rcompare`).
pub fn compare_tag_names(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (parse_semver(a), parse_semver(b)) {
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(sa), Some(sb)) => compare_semver_asc(&sb, &sa)
            .then_with(|| a.to_lowercase().cmp(&b.to_lowercase()))
            .then_with(|| a.cmp(b)),
        (None, None) => a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_branches_serialize_worktree_path() {
        let local = BranchInfo {
            name: "main".into(), full_name: "refs/heads/main".into(), target: String::new(),
            is_head: true, upstream: None, ahead: 0, behind: 0, remote: None, worktree_path: None,
        };
        let remote = BranchInfo {
            name: "origin/main".into(), full_name: "refs/remotes/origin/main".into(),
            is_head: false, remote: Some("origin".into()), ..local.clone()
        };
        let refs = RefsInfo {
            local: vec![local], remote: vec![remote], tags: vec![], stashes: vec![], remotes: vec![], detached: false,
        };
        let value = serde_json::to_value(refs).unwrap();
        assert!(value["local"][0].get("worktree_path").unwrap().is_null());
        assert!(value["remote"][0].get("worktree_path").is_none());
    }

    #[test]
    fn sorts_tags_non_semver_alpha_then_semver_descending() {
        let mut tags = vec![
            "2.8.0",
            "2.25.2-alpha.1",
            "2.25.2",
            "sonarqube",
            "2.9.3",
            "2.32.0-alpha.1",
            "2.32.0-alpha.10",
            "2.32.0-alpha.7",
            "klaas",
            "2.30.5",
            "nats",
            "2.31.1",
        ];
        tags.sort_by(|a, b| compare_tag_names(a, b));
        assert_eq!(
            tags,
            vec![
                "klaas",
                "nats",
                "sonarqube",
                "2.32.0-alpha.10",
                "2.32.0-alpha.7",
                "2.32.0-alpha.1",
                "2.31.1",
                "2.30.5",
                "2.25.2",
                "2.25.2-alpha.1",
                "2.9.3",
                "2.8.0",
            ]
        );
    }

    #[test]
    fn sorts_v_prefixed_tags_descending() {
        let mut tags = vec!["v0.1.0", "v0.10.0", "v0.3.3", "v0.2.0", "v0.3.0"];
        tags.sort_by(|a, b| compare_tag_names(a, b));
        assert_eq!(tags, vec!["v0.10.0", "v0.3.3", "v0.3.0", "v0.2.0", "v0.1.0"]);
    }
}
