//! Git worktree management (via the `git worktree` CLI).
use crate::bail;
use crate::cli::{git, git_path, git_stdout};
use crate::error::{Error, Result};
use crate::ops::OpOutput;
use git2::Repository;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct WorktreeInfo {
    pub path: String,
    pub name: String,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub branch_short: Option<String>,
    pub detached: bool,
    pub bare: bool,
    pub is_main: bool,
    pub is_current: bool,
    pub locked: bool,
    pub lock_reason: Option<String>,
    pub prunable: bool,
    pub prunable_reason: Option<String>,
    pub main_path: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct WorktreeList {
    pub worktrees: Vec<WorktreeInfo>,
    pub common_git_dir: Option<String>,
    pub is_linked: bool,
}

pub(crate) fn norm_path(p: &Path) -> String {
    let canonical = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = git_path(&canonical);
    if canonical.parent().is_some() { s.trim_end_matches('/').to_string() } else { s }
}

fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b }
}

fn dir_name(p: &str) -> String {
    Path::new(p)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| p.to_string())
}

/// Parses `git worktree list --porcelain -z` output.
pub fn parse_porcelain_z(raw: &str, current_workdir: &Path) -> Vec<WorktreeInfo> {
    let cur = norm_path(current_workdir);
    let mut entries: Vec<WorktreeInfo> = Vec::new();

    struct Acc {
        path: String,
        head: Option<String>,
        branch: Option<String>,
        detached: bool,
        bare: bool,
        locked: bool,
        lock_reason: Option<String>,
        prunable: bool,
        prunable_reason: Option<String>,
    }
    impl Acc {
        fn empty() -> Self {
            Self {
                path: String::new(),
                head: None,
                branch: None,
                detached: false,
                bare: false,
                locked: false,
                lock_reason: None,
                prunable: false,
                prunable_reason: None,
            }
        }
        fn finish(self, cur: &str) -> Option<WorktreeInfo> {
            if self.path.is_empty() {
                return None;
            }
            let normalized = norm_path(Path::new(&self.path));
            let branch_short = self
                .branch
                .as_deref()
                .map(|b| b.strip_prefix("refs/heads/").unwrap_or(b).to_string());
            let is_current = same_path(&normalized, cur);
            Some(WorktreeInfo {
                name: dir_name(&normalized),
                path: normalized,
                head: self.head,
                branch: self.branch,
                branch_short,
                detached: self.detached,
                bare: self.bare,
                is_main: false,
                is_current,
                locked: self.locked,
                lock_reason: self.lock_reason,
                prunable: self.prunable,
                prunable_reason: self.prunable_reason,
                main_path: String::new(),
            })
        }
    }

    let mut cur_acc = Acc::empty();
    for tok in raw.split('\0') {
        if tok.is_empty() {
            if let Some(item) = cur_acc.finish(&cur) {
                entries.push(item);
            }
            cur_acc = Acc::empty();
            continue;
        }
        if let Some(rest) = tok.strip_prefix("worktree ") {
            cur_acc.path = rest.to_string();
        } else if let Some(rest) = tok.strip_prefix("HEAD ") {
            cur_acc.head = Some(rest.to_string());
        } else if let Some(rest) = tok.strip_prefix("branch ") {
            cur_acc.branch = Some(rest.to_string());
        } else if tok == "detached" {
            cur_acc.detached = true;
        } else if tok == "bare" {
            cur_acc.bare = true;
        } else if tok == "locked" {
            cur_acc.locked = true;
        } else if let Some(rest) = tok.strip_prefix("locked ") {
            cur_acc.locked = true;
            if !rest.is_empty() {
                cur_acc.lock_reason = Some(rest.to_string());
            }
        } else if tok == "prunable" {
            cur_acc.prunable = true;
        } else if let Some(rest) = tok.strip_prefix("prunable ") {
            cur_acc.prunable = true;
            if !rest.is_empty() {
                cur_acc.prunable_reason = Some(rest.to_string());
            }
        }
    }
    if let Some(item) = cur_acc.finish(&cur) {
        entries.push(item);
    }

    if let Some(first) = entries.first_mut() {
        first.is_main = true;
        let main_path = first.path.clone();
        for e in &mut entries {
            e.main_path = main_path.clone();
        }
    }
    entries
}

pub fn common_git_dir(repo: &Repository) -> Option<String> {
    let p = repo.commondir();
    Some(norm_path(p))
}

pub fn list_entries(wd: &Path) -> Result<Vec<WorktreeInfo>> {
    let raw = git_stdout(wd, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(parse_porcelain_z(&raw, wd))
}

fn main_workdir(wd: &Path) -> Result<(PathBuf, Vec<WorktreeInfo>)> {
    let entries = list_entries(wd)?;
    let main = entries
        .first()
        .map(|e| PathBuf::from(&e.path))
        .unwrap_or_else(|| wd.to_path_buf());
    Ok((main, entries))
}

/// Fast map from full branch ref (`refs/heads/...`) to worktree path for branches
/// checked out in *other* worktrees. Skips spawning git when no linked worktrees exist.
pub fn branch_worktree_map(repo: &Repository) -> HashMap<String, String> {
    let has_linked = repo.is_worktree() || repo.commondir().join("worktrees").is_dir();
    if !has_linked {
        return HashMap::new();
    }
    let Ok(wd) = crate::ops::workdir(repo) else {
        return HashMap::new();
    };
    let Ok(entries) = list_entries(&wd) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for e in entries {
        if !e.is_current {
            if let Some(branch) = e.branch {
                map.insert(branch, e.path);
            }
        }
    }
    map
}

pub fn list(repo: &Repository) -> Result<WorktreeList> {
    let wd = crate::ops::workdir(repo)?;
    let entries = list_entries(&wd)?;
    Ok(WorktreeList {
        worktrees: entries,
        common_git_dir: common_git_dir(repo),
        is_linked: repo.is_worktree(),
    })
}

pub fn add(
    repo: &Repository,
    dest: &str,
    target: Option<&str>,
    new_branch: Option<&str>,
    detach: bool,
    no_track: bool,
) -> Result<OpOutput> {
    let dest_trimmed = dest.trim();
    if dest_trimmed.is_empty() {
        bail!("worktree path cannot be empty");
    }
    let wd = crate::ops::workdir(repo)?;
    let (main_wd, entries) = main_workdir(&wd)?;

    // Check upfront if checking out an existing local branch that is already used by a worktree.
    if new_branch.is_none() && !detach {
        if let Some(t) = target.map(str::trim).filter(|s| !s.is_empty()) {
            let full = if t.starts_with("refs/heads/") {
                t.to_string()
            } else {
                format!("refs/heads/{t}")
            };
            if let Some(used) = entries.iter().find(|e| e.branch.as_deref() == Some(full.as_str())) {
                bail!("branch '{t}' is already checked out in worktree '{}'", used.path);
            }
        }
    }

    let dest_path = main_wd.join(dest_trimmed);
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let mut args: Vec<&str> = vec!["worktree", "add"];
    if detach {
        args.push("--detach");
    } else if let Some(b) = new_branch.map(str::trim).filter(|s| !s.is_empty()) {
        args.extend(["-b", b]);
    }
    if no_track {
        args.push("--no-track");
    }
    args.push(dest_trimmed);
    if let Some(t) = target.map(str::trim).filter(|s| !s.is_empty()) {
        args.push(t);
    }

    let out = git(&main_wd, &args)?;
    Ok(OpOutput { path: Some(norm_path(&dest_path)), ..crate::ops::out(out) })
}

pub fn lock(repo: &Repository, target_path: &str, reason: Option<&str>) -> Result<OpOutput> {
    let wd = crate::ops::workdir(repo)?;
    let (main_wd, entries) = main_workdir(&wd)?;
    let target_norm = norm_path(&main_wd.join(target_path));
    if entries.iter().any(|e| e.is_main && same_path(&e.path, &target_norm)) {
        bail!("cannot lock the main worktree");
    }
    let mut args = vec!["worktree", "lock"];
    if let Some(r) = reason.map(str::trim).filter(|s| !s.is_empty()) {
        args.extend(["--reason", r]);
    }
    args.push(target_path);
    Ok(crate::ops::out(git(&main_wd, &args)?))
}

pub fn unlock(repo: &Repository, target_path: &str) -> Result<OpOutput> {
    let wd = crate::ops::workdir(repo)?;
    let (main_wd, _) = main_workdir(&wd)?;
    Ok(crate::ops::out(git(&main_wd, &["worktree", "unlock", target_path])?))
}

pub fn prune(repo: &Repository, dry_run: bool) -> Result<OpOutput> {
    let wd = crate::ops::workdir(repo)?;
    let (main_wd, _) = main_workdir(&wd)?;
    let args: &[&str] = if dry_run {
        &["worktree", "prune", "--dry-run", "-v"]
    } else {
        &["worktree", "prune", "-v"]
    };
    Ok(crate::ops::out(git(&main_wd, args)?))
}

pub fn remove(repo: &Repository, target_path: &str, force: bool, delete_branch: bool) -> Result<OpOutput> {
    let wd = crate::ops::workdir(repo)?;
    let (main_wd, entries) = main_workdir(&wd)?;
    let target_norm = norm_path(&main_wd.join(target_path));
    let entry = entries
        .iter()
        .find(|e| same_path(&e.path, &target_norm))
        .cloned()
        .ok_or_else(|| Error::msg(format!("worktree not found: {target_path}")))?;
    if entry.is_main {
        bail!("cannot remove the main worktree");
    }

    let mut args = vec!["worktree", "remove"];
    if force {
        // Double --force is required by git to remove locked or submodule-containing worktrees.
        args.extend(["--force", "--force"]);
    }
    args.push(&entry.path);
    let mut output = git(&main_wd, &args)?;

    if delete_branch {
        if let Some(branch) = entry.branch_short.as_deref() {
            let del_out = git(&main_wd, &["branch", "-D", branch])?;
            if !del_out.trim().is_empty() {
                if !output.is_empty() {
                    output.push('\n');
                }
                output.push_str(del_out.trim());
            }
        }
    }
    Ok(crate::ops::out(output))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_native_and_git_paths_for_current_worktree() {
        let dir = tempfile::tempdir().unwrap();
        let native = dir.path().join("work tree");
        std::fs::create_dir(&native).unwrap();
        let raw = format!("worktree {}/\0\0", git_path(&native));
        let current = native.canonicalize().unwrap();
        let list = parse_porcelain_z(&raw, &current);
        assert!(list[0].is_current);
        assert_eq!(list[0].name, "work tree");
        assert_eq!(list[0].path, git_path(&current));
        assert_eq!(same_path("C:/Repo", "c:/repo"), cfg!(windows));
    }

    #[test]
    fn parses_porcelain_z_worktrees() {
        let raw = concat!(
            "worktree /tmp/repo\0",
            "HEAD 1111111111111111111111111111111111111111\0",
            "branch refs/heads/main\0",
            "\0",
            "worktree /tmp/repo.worktrees/feat\0",
            "HEAD 2222222222222222222222222222222222222222\0",
            "branch refs/heads/feature/x\0",
            "locked on usb drive\0",
            "\0",
            "worktree /tmp/repo.worktrees/det\0",
            "HEAD 3333333333333333333333333333333333333333\0",
            "detached\0",
            "prunable gitdir file points to non-existent location\0",
            "\0",
        );
        let list = parse_porcelain_z(raw, Path::new("/tmp/repo.worktrees/feat"));
        assert_eq!(list.len(), 3);

        assert!(list[0].is_main);
        assert!(!list[0].is_current);
        assert_eq!(list[0].branch_short.as_deref(), Some("main"));
        assert_eq!(list[0].main_path, list[0].path);

        assert!(!list[1].is_main);
        assert!(list[1].is_current);
        assert_eq!(list[1].branch.as_deref(), Some("refs/heads/feature/x"));
        assert_eq!(list[1].branch_short.as_deref(), Some("feature/x"));
        assert!(list[1].locked);
        assert_eq!(list[1].lock_reason.as_deref(), Some("on usb drive"));
        assert!(!list[1].prunable);
        assert_eq!(list[1].main_path, list[0].path);

        assert!(list[2].detached);
        assert_eq!(list[2].branch, None);
        assert!(list[2].prunable);
        assert_eq!(
            list[2].prunable_reason.as_deref(),
            Some("gitdir file points to non-existent location")
        );
    }

    #[test]
    fn parses_bare_and_reasonless_locked() {
        let raw = concat!(
            "worktree /tmp/bare.git\0",
            "bare\0",
            "\0",
            "worktree /tmp/wt1\0",
            "HEAD 4444444444444444444444444444444444444444\0",
            "branch refs/heads/dev\0",
            "locked\0",
            "\0",
        );
        let list = parse_porcelain_z(raw, Path::new("/tmp/wt1"));
        assert_eq!(list.len(), 2);
        assert!(list[0].bare);
        assert!(list[0].is_main);
        assert!(list[1].locked);
        assert_eq!(list[1].lock_reason, None);
    }
}
