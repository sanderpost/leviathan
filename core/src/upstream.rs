//! Compare a local branch with the remote branch it tracks, and update the local ref.
use crate::cli::git;
use crate::error::{Error, Result};
use crate::ops::{self, OpOutput};
use git2::{BranchType, Repository};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct LostCommit {
    pub id: String,
    pub short_id: String,
    pub summary: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UpstreamSyncPlan {
    pub remote: String,
    pub local: Option<String>,
    /// `none`, `up_to_date`, `ahead`, `behind`, or `diverged`.
    pub relation: String,
    pub checked_out: bool,
    pub dirty: bool,
    pub lost: Vec<LostCommit>,
}

fn remote_ref(name: &str) -> String {
    if name.starts_with("refs/remotes/") { name.to_string() } else { format!("refs/remotes/{name}") }
}

fn short_remote(name: &str) -> String {
    name.strip_prefix("refs/remotes/").unwrap_or(name).to_string()
}

fn local_tracking(repo: &Repository, remote: &str) -> Result<Option<String>> {
    let want = remote_ref(remote);
    let short = short_remote(remote);
    let mut fallback = None;
    let preferred = short.split_once('/').map(|(_, b)| b.to_string());
    for branch in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch?;
        let Ok(upstream) = branch.upstream() else { continue };
        let up_name = upstream.get().name().unwrap_or("");
        if up_name != want && upstream.name().ok().flatten() != Some(short.as_str()) {
            continue;
        }
        let name = branch.name()?.unwrap_or("").to_string();
        if preferred.as_deref() == Some(name.as_str()) {
            return Ok(Some(name));
        }
        if fallback.is_none() {
            fallback = Some(name);
        }
    }
    Ok(fallback)
}

fn dirty(repo: &Repository) -> Result<bool> {
    let st = crate::status::status(repo)?;
    Ok(!st.staged.is_empty() || !st.unstaged.is_empty() || !st.conflicted.is_empty())
}

fn lost_commits(repo: &Repository, local: git2::Oid, remote: git2::Oid) -> Result<Vec<LostCommit>> {
    let mut walk = repo.revwalk()?;
    walk.push(local)?;
    walk.hide(remote)?;
    let mut out = Vec::new();
    for oid in walk {
        let oid = oid?;
        let commit = repo.find_commit(oid)?;
        let id = oid.to_string();
        out.push(LostCommit {
            short_id: id[..7.min(id.len())].to_string(),
            summary: commit.summary().unwrap_or("").to_string(),
            id,
        });
    }
    Ok(out)
}

pub fn plan(repo: &Repository, remote: &str) -> Result<UpstreamSyncPlan> {
    let remote_name = short_remote(remote);
    let remote_oid = repo
        .revparse_single(&remote_ref(&remote_name))
        .or_else(|_| repo.revparse_single(&remote_name))?
        .peel_to_commit()?
        .id();
    let Some(local) = local_tracking(repo, &remote_name)? else {
        return Ok(UpstreamSyncPlan {
            remote: remote_name, local: None, relation: "none".into(),
            checked_out: false, dirty: false, lost: vec![],
        });
    };
    let local_oid = repo.find_branch(&local, BranchType::Local)?.get().peel_to_commit()?.id();
    let (ahead, behind) = repo.graph_ahead_behind(local_oid, remote_oid)?;
    let relation = match (ahead, behind) {
        (0, 0) => "up_to_date",
        (_, 0) => "ahead",
        (0, _) => "behind",
        _ => "diverged",
    };
    let head = repo.head().ok();
    let checked_out = head.as_ref().and_then(|h| h.shorthand()) == Some(local.as_str()) && !repo.head_detached().unwrap_or(false);
    let lost = if relation == "diverged" { lost_commits(repo, local_oid, remote_oid)? } else { vec![] };
    Ok(UpstreamSyncPlan {
        remote: remote_name,
        local: Some(local),
        relation: relation.into(),
        checked_out,
        dirty: checked_out && dirty(repo)?,
        lost,
    })
}

pub fn sync(repo: &Repository, remote: &str, hard: bool, stash: bool) -> Result<OpOutput> {
    let plan = plan(repo, remote)?;
    let Some(local) = plan.local.clone() else {
        return Err(Error::msg(format!("no local branch tracks {}", plan.remote)));
    };
    match plan.relation.as_str() {
        "behind" if hard => return Err(Error::msg("local branch is only behind; fast-forward it instead of resetting")),
        "diverged" if !hard => return Err(Error::msg("local branch has diverged; a fast-forward would drop local commits")),
        "behind" | "diverged" => {}
        other => return Err(Error::msg(format!("local {local} is {other} relative to {}; nothing to update", plan.remote))),
    }
    if plan.checked_out && plan.dirty && !stash {
        return Err(Error::msg("working tree has uncommitted changes; stash them before updating the branch"));
    }
    let wd = ops::workdir(repo)?;
    let mut stashed = false;
    if plan.checked_out && plan.dirty && stash {
        git(&wd, &["stash", "push", "--include-untracked", "-m", &format!("Before updating {local} to {}", plan.remote)])?;
        stashed = true;
    }
    let result = (|| -> Result<String> {
        if plan.checked_out {
            if hard {
                git(&wd, &["reset", "--hard", &plan.remote])
            } else {
                git(&wd, &["merge", "--ff-only", &plan.remote])
            }
        } else {
            let remote_oid = repo.revparse_single(&remote_ref(&plan.remote))?.peel_to_commit()?.id();
            if !hard {
                let local_oid = repo.find_branch(&local, BranchType::Local)?.get().peel_to_commit()?.id();
                if !repo.graph_descendant_of(remote_oid, local_oid)? {
                    return Err(Error::msg(format!("{local} cannot fast-forward to {}", plan.remote)));
                }
            }
            git(&wd, &["branch", "-f", &local, &plan.remote])
        }
    })();
    let output = match result {
        Ok(output) => output,
        Err(err) => {
            if stashed {
                let _ = git(&wd, &["stash", "pop"]);
            }
            return Err(err);
        }
    };
    let mut reapplied = None;
    let mut stash_error = None;
    if stashed {
        match git(&wd, &["stash", "pop"]) {
            Ok(_) => reapplied = Some(true),
            Err(err) => {
                reapplied = Some(false);
                stash_error = Some(err.0);
            }
        }
    }
    Ok(OpOutput { stashed: Some(stashed), reapplied, stash_error, ..ops::out(output) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path, process::Command};

    fn git_ok(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").current_dir(dir).args(args).status().unwrap().success();
        assert!(ok, "git {args:?}");
    }

    fn commit(dir: &Path, file: &str, body: &str, message: &str) {
        fs::write(dir.join(file), body).unwrap();
        git_ok(dir, &["add", file]);
        git_ok(dir, &["commit", "-m", message]);
    }

    struct Fixture {
        _tmp: tempfile::TempDir,
        local: std::path::PathBuf,
    }

    fn fixture() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let remote = tmp.path().join("remote.git");
        let seed = tmp.path().join("seed");
        let local = tmp.path().join("local");
        git_ok(tmp.path(), &["init", "--bare", remote.to_str().unwrap()]);
        git_ok(&remote, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        fs::create_dir(&seed).unwrap();
        git_ok(&seed, &["init"]);
        git_ok(&seed, &["config", "user.name", "Test"]);
        git_ok(&seed, &["config", "user.email", "test@example.com"]);
        git_ok(&seed, &["config", "commit.gpgsign", "false"]);
        commit(&seed, "a.txt", "one\n", "initial");
        git_ok(&seed, &["branch", "-M", "main"]);
        git_ok(&seed, &["remote", "add", "origin", remote.to_str().unwrap()]);
        git_ok(&seed, &["push", "-u", "origin", "main"]);
        git_ok(tmp.path(), &["clone", remote.to_str().unwrap(), local.to_str().unwrap()]);
        git_ok(&local, &["config", "user.name", "Test"]);
        git_ok(&local, &["config", "user.email", "test@example.com"]);
        git_ok(&local, &["config", "commit.gpgsign", "false"]);
        Fixture { _tmp: tmp, local }
    }

    fn advance_remote(fx: &Fixture, message: &str) {
        let remote = fx._tmp.path().join("remote.git");
        let seed = fx._tmp.path().join("seed");
        commit(&seed, "a.txt", &format!("{message}\n"), message);
        git_ok(&seed, &["push", "origin", "main"]);
        git_ok(&fx.local, &["fetch", "origin"]);
        let _ = remote;
    }

    #[test]
    fn detects_behind_and_fast_forwards_checked_out_branch() {
        let fx = fixture();
        advance_remote(&fx, "remote work");
        let repo = Repository::open(&fx.local).unwrap();
        let plan = plan(&repo, "origin/main").unwrap();
        assert_eq!(plan.relation, "behind");
        assert_eq!(plan.local.as_deref(), Some("main"));
        assert!(plan.checked_out);
        sync(&repo, "origin/main", false, false).unwrap();
        let repo = Repository::open(&fx.local).unwrap();
        assert_eq!(plan_after(&repo), "up_to_date");
    }

    fn plan_after(repo: &Repository) -> String {
        plan(repo, "origin/main").unwrap().relation
    }

    #[test]
    fn diverged_lists_lost_commits_and_hard_resets() {
        let fx = fixture();
        commit(&fx.local, "local.txt", "mine\n", "local only");
        advance_remote(&fx, "remote work");
        let repo = Repository::open(&fx.local).unwrap();
        let plan = plan(&repo, "origin/main").unwrap();
        assert_eq!(plan.relation, "diverged");
        assert_eq!(plan.lost.len(), 1);
        assert_eq!(plan.lost[0].summary, "local only");
        assert!(sync(&repo, "origin/main", false, false).is_err());
        sync(&repo, "origin/main", true, false).unwrap();
        assert!(!fx.local.join("local.txt").exists());
        let repo = Repository::open(&fx.local).unwrap();
        assert_eq!(plan_after(&repo), "up_to_date");
    }

    #[test]
    fn ahead_is_left_alone() {
        let fx = fixture();
        commit(&fx.local, "local.txt", "mine\n", "local only");
        let repo = Repository::open(&fx.local).unwrap();
        let plan = plan(&repo, "origin/main").unwrap();
        assert_eq!(plan.relation, "ahead");
        assert!(sync(&repo, "origin/main", false, false).is_err());
    }

    #[test]
    fn dirty_checked_out_tree_requires_stash() {
        let fx = fixture();
        advance_remote(&fx, "remote work");
        fs::write(fx.local.join("a.txt"), "dirty\n").unwrap();
        let repo = Repository::open(&fx.local).unwrap();
        let plan = plan(&repo, "origin/main").unwrap();
        assert!(plan.dirty);
        let err = sync(&repo, "origin/main", false, false).unwrap_err();
        assert!(err.0.contains("uncommitted"));
        assert_eq!(fs::read_to_string(fx.local.join("a.txt")).unwrap(), "dirty\n");
        sync(&repo, "origin/main", false, true).unwrap();
        let repo = Repository::open(&fx.local).unwrap();
        assert_eq!(plan_after(&repo), "up_to_date");
    }

    #[test]
    fn updates_local_ref_without_checkout() {
        let fx = fixture();
        git_ok(&fx.local, &["checkout", "-b", "topic"]);
        advance_remote(&fx, "remote work");
        let before = fs::read_to_string(fx.local.join("a.txt")).unwrap();
        let repo = Repository::open(&fx.local).unwrap();
        let plan = plan(&repo, "origin/main").unwrap();
        assert_eq!(plan.relation, "behind");
        assert!(!plan.checked_out);
        sync(&repo, "origin/main", false, false).unwrap();
        assert_eq!(fs::read_to_string(fx.local.join("a.txt")).unwrap(), before);
        let repo = Repository::open(&fx.local).unwrap();
        assert_eq!(repo.head().unwrap().shorthand(), Some("topic"));
        assert_eq!(plan_after(&repo), "up_to_date");
    }
}
