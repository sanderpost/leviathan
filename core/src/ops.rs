//! Mutating operations. History-changing and network commands go through the
//! git CLI so hooks, signing, credential helpers and SSH agents just work.
use crate::bail;
use crate::cli::{git, run};
use crate::error::{Error, Result};
use git2::{BranchType, Repository};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn out(s: String) -> Value {
    json!({ "output": s.trim() })
}

pub fn workdir(repo: &Repository) -> Result<PathBuf> {
    repo.workdir().map(|p| p.to_path_buf()).ok_or_else(|| Error::msg("bare repositories are not supported"))
}

pub fn open_repo(path: &str) -> Result<Value> {
    let repo = Repository::discover(path)?;
    let wd = workdir(&repo)?;
    let s = wd.to_string_lossy().trim_end_matches('/').to_string();
    let name = Path::new(&s).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| s.clone());
    Ok(json!({
        "path": s,
        "name": name,
        "common_git_dir": crate::worktree::common_git_dir(&repo),
        "is_worktree": repo.is_worktree(),
    }))
}

pub fn init_repo(path: &str) -> Result<Value> {
    std::fs::create_dir_all(path)?;
    Repository::init(path)?;
    open_repo(path)
}

pub fn clone(url: &str, dest: &str) -> Result<Value> {
    let dest_p = Path::new(dest);
    if dest_p.exists() && dest_p.read_dir().map(|mut d| d.next().is_some()).unwrap_or(false) {
        bail!("destination {dest} already exists and is not empty");
    }
    let parent = dest_p.parent().ok_or_else(|| Error::msg("invalid destination"))?;
    std::fs::create_dir_all(parent)?;
    git(parent, &["clone", "--", url, dest])?;
    open_repo(dest)
}

/// Commits via the CLI (hooks + signing). Returns the new commit's parents so a
/// merge commit can be undone back into the in-progress merge.
pub fn commit(wd: &Path, message: &str, amend: bool, no_verify: bool, sign: Option<bool>) -> Result<Value> {
    let mut v = commit_cli(wd, message, amend, no_verify, sign)?;
    if let Ok(repo) = Repository::open(wd) {
        if let Ok(c) = repo.head().and_then(|h| h.peel_to_commit()) {
            v["parents"] = json!(c.parent_ids().map(|p| p.to_string()).collect::<Vec<_>>());
        }
    }
    Ok(v)
}

fn commit_cli(wd: &Path, message: &str, amend: bool, no_verify: bool, sign: Option<bool>) -> Result<Value> {
    let mut args = vec!["commit"];
    if amend {
        args.push("--amend");
    }
    if no_verify {
        args.push("--no-verify");
    }
    match sign {
        Some(true) => args.push("-S"),
        Some(false) => args.push("--no-gpg-sign"),
        None => {}
    }
    if message.trim().is_empty() {
        if !amend {
            bail!("commit message is empty");
        }
        args.push("--no-edit");
        return Ok(out(git(wd, &args)?));
    }
    args.extend(["--cleanup=strip", "-F", "-"]);
    Ok(out(run(wd, &args, Some(message))?))
}

pub fn checkout(repo: &Repository, target: &str, remote: bool) -> Result<Value> {
    let wd = workdir(repo)?;
    if remote {
        let local = target.split_once('/').map(|(_, b)| b).unwrap_or(target);
        if repo.find_branch(local, BranchType::Local).is_ok() {
            return Ok(out(git(&wd, &["checkout", local])?));
        }
        return Ok(out(git(&wd, &["checkout", "--track", target])?));
    }
    Ok(out(git(&wd, &["checkout", target])?))
}

pub fn branch_create(wd: &Path, name: &str, start: Option<&str>, checkout: bool) -> Result<Value> {
    let mut args: Vec<&str> = if checkout { vec!["checkout", "-b", name] } else { vec!["branch", name] };
    if let Some(s) = start {
        args.push(s);
    }
    Ok(out(git(wd, &args)?))
}

pub fn branch_delete(wd: &Path, name: &str, force: bool, remote: Option<&str>) -> Result<Value> {
    if let Some(r) = remote {
        let branch = name.strip_prefix(&format!("{r}/")).unwrap_or(name);
        return Ok(out(git(wd, &["push", r, "--delete", branch])?));
    }
    Ok(out(git(wd, &["branch", if force { "-D" } else { "-d" }, name])?))
}

fn current_branch(repo: &Repository) -> Result<String> {
    let head = repo.head()?;
    if !head.is_branch() {
        bail!("HEAD is detached; check out a branch first");
    }
    Ok(head.shorthand().unwrap_or("").to_string())
}

fn default_remote(repo: &Repository) -> Result<String> {
    let remotes = repo.remotes()?;
    if remotes.iter().flatten().any(|r| r == "origin") {
        return Ok("origin".into());
    }
    remotes.iter().flatten().next().map(String::from).ok_or_else(|| Error::msg("this repository has no remotes"))
}

pub fn push(repo: &Repository, force: bool) -> Result<Value> {
    let wd = workdir(repo)?;
    let branch = current_branch(repo)?;
    let has_upstream = repo.find_branch(&branch, BranchType::Local)?.upstream().is_ok();
    let mut args = vec!["push"];
    if force {
        args.push("--force-with-lease");
    }
    let remote;
    if !has_upstream {
        remote = default_remote(repo)?;
        args.extend(["-u", remote.as_str(), branch.as_str()]);
    }
    Ok(out(git(&wd, &args)?))
}

pub fn pull(repo: &Repository, mode: &str) -> Result<Value> {
    let wd = workdir(repo)?;
    let branch = current_branch(repo)?;
    if repo.find_branch(&branch, BranchType::Local)?.upstream().is_err() {
        bail!("branch '{branch}' has no upstream; push it first or set one");
    }
    let flag = match mode {
        "ff-only" => "--ff-only",
        "rebase" => "--rebase",
        _ => "--no-rebase",
    };
    Ok(out(git(&wd, &["pull", "--no-edit", flag])?))
}

pub fn continue_or_abort(repo: &Repository, abort: bool) -> Result<Value> {
    let wd = workdir(repo)?;
    let state = crate::status::state_name(repo.state());
    let args: Vec<&str> = match (state, abort) {
        ("merge", true) => vec!["merge", "--abort"],
        ("merge", false) => vec!["commit", "--no-edit"],
        ("rebase", a) => vec!["rebase", if a { "--abort" } else { "--continue" }],
        ("cherry-pick", a) => vec!["cherry-pick", if a { "--abort" } else { "--continue" }],
        ("revert", a) => vec!["revert", if a { "--abort" } else { "--continue" }],
        ("am", a) => vec!["am", if a { "--abort" } else { "--continue" }],
        ("bisect", _) => vec!["bisect", "reset"],
        _ => bail!("no operation in progress"),
    };
    Ok(out(git(&wd, &args)?))
}

/// Puts the repository back into an in-progress merge (used to undo a merge
/// commit). Git refuses `update-ref MERGE_HEAD`, so write the state files directly.
pub fn merge_resume(repo: &Repository, target: &str, message: Option<&str>) -> Result<Value> {
    let oid = git2::Oid::from_str(target)?;
    repo.find_commit(oid)?;
    std::fs::write(repo.path().join("MERGE_HEAD"), format!("{oid}\n"))?;
    std::fs::write(repo.path().join("MERGE_MODE"), "")?;
    if let Some(m) = message.filter(|m| !m.trim().is_empty()) {
        std::fs::write(repo.path().join("MERGE_MSG"), format!("{}\n", m.trim_end()))?;
    }
    Ok(json!({ "output": "" }))
}

pub fn conflict_take(wd: &Path, file: &str, side: &str) -> Result<Value> {
    let flag = match side {
        "ours" => "--ours",
        "theirs" => "--theirs",
        _ => bail!("side must be 'ours' or 'theirs'"),
    };
    git(wd, &["checkout", flag, "--", file])?;
    Ok(out(git(wd, &["add", "--", file])?))
}

pub fn reset(wd: &Path, target: &str, mode: &str) -> Result<Value> {
    let flag = match mode {
        "soft" => "--soft",
        "hard" => "--hard",
        "keep" => "--keep",
        _ => "--mixed",
    };
    Ok(out(git(wd, &["reset", flag, target])?))
}

pub fn stash_save(wd: &Path, message: &str, untracked: bool) -> Result<Value> {
    let mut args = vec!["stash", "push"];
    if untracked {
        args.push("--include-untracked");
    }
    if !message.trim().is_empty() {
        args.extend(["-m", message]);
    }
    Ok(out(git(wd, &args)?))
}

pub fn stash_op(wd: &Path, op: &str, index: usize) -> Result<Value> {
    let r = format!("stash@{{{index}}}");
    Ok(out(git(wd, &["stash", op, &r])?))
}

pub fn tag_create(wd: &Path, name: &str, target: &str, message: Option<&str>) -> Result<Value> {
    match message.filter(|m| !m.trim().is_empty()) {
        Some(m) => Ok(out(git(wd, &["tag", "-a", name, "-m", m, target])?)),
        None => Ok(out(git(wd, &["tag", name, target])?)),
    }
}

pub fn merge(wd: &Path, target: &str, mode: &str) -> Result<Value> {
    let args: Vec<&str> = match mode {
        "ff-only" => vec!["merge", "--ff-only", target],
        "no-ff" => vec!["merge", "--no-ff", "--no-edit", target],
        "squash" => vec!["merge", "--squash", target],
        _ => vec!["merge", "--no-edit", target],
    };
    Ok(out(git(wd, &args)?))
}

pub fn cherry_pick(wd: &Path, id: &str, no_commit: bool) -> Result<Value> {
    let args: Vec<&str> = if no_commit {
        vec!["cherry-pick", "--no-commit", id]
    } else {
        vec!["cherry-pick", id]
    };
    Ok(out(git(wd, &args)?))
}

pub fn revert(wd: &Path, id: &str, no_commit: bool) -> Result<Value> {
    let args: Vec<&str> = if no_commit {
        vec!["revert", "--no-commit", id]
    } else {
        vec!["revert", "--no-edit", id]
    };
    Ok(out(git(wd, &args)?))
}

pub fn fetch(wd: &Path, remote: Option<&str>) -> Result<Value> {
    let args: Vec<&str> = match remote.map(str::trim).filter(|s| !s.is_empty()) {
        Some(r) => vec!["fetch", "--prune", r],
        None => vec!["fetch", "--all", "--prune"],
    };
    Ok(out(git(wd, &args)?))
}

pub fn stash_branch(wd: &Path, name: &str, index: usize) -> Result<Value> {
    let r = format!("stash@{{{index}}}");
    Ok(out(git(wd, &["stash", "branch", name, &r])?))
}

pub fn remote_set_url(wd: &Path, name: &str, url: &str) -> Result<Value> {
    Ok(out(git(wd, &["remote", "set-url", name, url])?))
}
