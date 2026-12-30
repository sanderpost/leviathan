//! Mutating operations. History-changing and network commands go through the
//! git CLI so hooks, signing, credential helpers and SSH agents just work.
use crate::bail;
use crate::cli::{git, run};
use crate::error::{Error, Result};
use git2::{BranchType, Repository};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub struct RepoInfo {
    pub path: String,
    pub name: String,
    pub common_git_dir: Option<String>,
    pub is_worktree: Option<bool>,
}

#[derive(Default, Clone, Debug, Serialize)]
pub struct OpOutput {
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parents: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stashed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reapplied: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stash_error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TagRemotesResult {
    pub remotes: Vec<String>,
}

pub fn out(s: String) -> OpOutput {
    OpOutput { output: s.trim().to_string(), ..Default::default() }
}

pub fn workdir(repo: &Repository) -> Result<PathBuf> {
    repo.workdir().map(|p| p.to_path_buf()).ok_or_else(|| Error::msg("bare repositories are not supported"))
}

pub fn open_repo(path: &str) -> Result<RepoInfo> {
    let repo = Repository::discover(path)?;
    let wd = workdir(&repo)?;
    let s = crate::worktree::norm_path(&wd);
    let name = Path::new(&s).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| s.clone());
    Ok(RepoInfo {
        path: s,
        name,
        common_git_dir: crate::worktree::common_git_dir(&repo),
        is_worktree: Some(repo.is_worktree()),
    })
}

pub fn init_repo(path: &str, default_branch: Option<&str>) -> Result<RepoInfo> {
    std::fs::create_dir_all(path)?;
    if let Some(branch) = default_branch.map(str::trim).filter(|s| !s.is_empty()) {
        git(Path::new(path), &["init", "-b", branch])?;
    } else {
        Repository::init(path)?;
    }
    open_repo(path)
}

pub fn clone(url: &str, dest: &str) -> Result<RepoInfo> {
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
pub fn commit(wd: &Path, message: &str, amend: bool, no_verify: bool, sign: Option<bool>) -> Result<OpOutput> {
    let mut v = commit_cli(wd, message, amend, no_verify, sign)?;
    if let Ok(repo) = Repository::open(wd) {
        if let Ok(c) = repo.head().and_then(|h| h.peel_to_commit()) {
            v.parents = Some(c.parent_ids().map(|p| p.to_string()).collect());
        }
    }
    Ok(v)
}

fn commit_cli(wd: &Path, message: &str, amend: bool, no_verify: bool, sign: Option<bool>) -> Result<OpOutput> {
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

pub fn checkout(repo: &Repository, target: &str, remote: bool, auto_stash: bool) -> Result<OpOutput> {
    let wd = workdir(repo)?;
    let run_checkout = || -> Result<String> {
        if remote {
            let local = target.split_once('/').map(|(_, b)| b).unwrap_or(target);
            if repo.find_branch(local, BranchType::Local).is_ok() {
                return git(&wd, &["checkout", local]);
            }
            return git(&wd, &["checkout", "--track", target]);
        }
        git(&wd, &["checkout", target])
    };

    match run_checkout() {
        Ok(s) => Ok(OpOutput { stashed: Some(false), ..out(s) }),
        Err(e) if auto_stash && is_dirty_checkout_error(&e.0) => {
            let stash_msg = format!("Auto-stash before checkout {target}");
            git(&wd, &["stash", "push", "--include-untracked", "-m", &stash_msg])?;
            match run_checkout() {
                Ok(co_out) => {
                    let pop = git(&wd, &["stash", "pop"]);
                    Ok(OpOutput {
                        stashed: Some(true),
                        reapplied: Some(pop.is_ok()),
                        stash_error: pop.err().map(|e| e.0),
                        ..out(co_out)
                    })
                }
                Err(co_err) => {
                    let _ = git(&wd, &["stash", "pop"]);
                    Err(co_err)
                }
            }
        }
        Err(e) => Err(e),
    }
}

fn is_dirty_checkout_error(msg: &str) -> bool {
    let m = msg.to_lowercase();
    m.contains("would be overwritten by checkout")
        || m.contains("commit your changes or stash them")
}

pub fn branch_create(wd: &Path, name: &str, start: Option<&str>, checkout: bool) -> Result<OpOutput> {
    let mut args: Vec<&str> = if checkout { vec!["checkout", "-b", name] } else { vec!["branch", name] };
    if let Some(s) = start {
        args.push(s);
    }
    Ok(out(git(wd, &args)?))
}

pub fn branch_delete(wd: &Path, name: &str, force: bool, remote: Option<&str>) -> Result<OpOutput> {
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

pub fn push(repo: &Repository, force: bool, skip_lease: bool) -> Result<OpOutput> {
    let wd = workdir(repo)?;
    let branch = current_branch(repo)?;
    let has_upstream = repo.find_branch(&branch, BranchType::Local)?.upstream().is_ok();
    let mut args = vec!["push"];
    if force {
        args.push(if skip_lease { "--force" } else { "--force-with-lease" });
    }
    let remote;
    if !has_upstream {
        remote = default_remote(repo)?;
        args.extend(["-u", remote.as_str(), branch.as_str()]);
    }
    Ok(out(git(&wd, &args)?))
}

pub fn pull(repo: &Repository, mode: &str) -> Result<OpOutput> {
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

pub fn continue_or_abort(repo: &Repository, abort: bool) -> Result<OpOutput> {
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
pub fn merge_resume(repo: &Repository, target: &str, message: Option<&str>) -> Result<OpOutput> {
    let oid = git2::Oid::from_str(target)?;
    repo.find_commit(oid)?;
    std::fs::write(repo.path().join("MERGE_HEAD"), format!("{oid}\n"))?;
    std::fs::write(repo.path().join("MERGE_MODE"), "")?;
    if let Some(m) = message.filter(|m| !m.trim().is_empty()) {
        std::fs::write(repo.path().join("MERGE_MSG"), format!("{}\n", m.trim_end()))?;
    }
    Ok(OpOutput::default())
}

pub fn conflict_take(wd: &Path, file: &str, side: &str) -> Result<OpOutput> {
    let flag = match side {
        "ours" => "--ours",
        "theirs" => "--theirs",
        _ => bail!("side must be 'ours' or 'theirs'"),
    };
    git(wd, &["checkout", flag, "--", file])?;
    Ok(out(git(wd, &["add", "--", file])?))
}

pub fn reset(wd: &Path, target: &str, mode: &str) -> Result<OpOutput> {
    let flag = match mode {
        "soft" => "--soft",
        "hard" => "--hard",
        "keep" => "--keep",
        _ => "--mixed",
    };
    Ok(out(git(wd, &["reset", flag, target])?))
}

pub fn stash_save(wd: &Path, message: &str, untracked: bool) -> Result<OpOutput> {
    let mut args = vec!["stash", "push"];
    if untracked {
        args.push("--include-untracked");
    }
    if !message.trim().is_empty() {
        args.extend(["-m", message]);
    }
    Ok(out(git(wd, &args)?))
}

pub fn stash_op(wd: &Path, op: &str, index: usize) -> Result<OpOutput> {
    let r = format!("stash@{{{index}}}");
    Ok(out(git(wd, &["stash", op, &r])?))
}

pub fn tag_create(wd: &Path, name: &str, target: &str, message: Option<&str>) -> Result<OpOutput> {
    match message.filter(|m| !m.trim().is_empty()) {
        Some(m) => Ok(out(git(wd, &["tag", "-a", name, "-m", m, target])?)),
        None => Ok(out(git(wd, &["tag", name, target])?)),
    }
}

pub fn tag_remotes(repo: &Repository, name: &str) -> Result<TagRemotesResult> {
    let wd = workdir(repo)?;
    let ref_pattern = format!("refs/tags/{name}");
    let mut found = Vec::new();
    for r in repo.remotes()?.iter().flatten() {
        if let Ok(output) = git(&wd, &["ls-remote", "--tags", r, &ref_pattern]) {
            if !output.trim().is_empty() {
                found.push(r.to_string());
            }
        }
    }
    Ok(TagRemotesResult { remotes: found })
}

pub fn tag_delete_remote(wd: &Path, name: &str, remote: &str) -> Result<OpOutput> {
    Ok(out(git(wd, &["push", remote, "--delete", &format!("refs/tags/{name}")])?))
}

pub fn tag_delete_remotes(wd: &Path, name: &str, remotes: &[String]) -> Result<OpOutput> {
    if remotes.is_empty() {
        bail!("no remotes to delete tag {name} from");
    }
    let mut output = String::new();
    for remote in remotes {
        let deleted = tag_delete_remote(wd, name, remote)?;
        if !deleted.output.is_empty() {
            if !output.is_empty() {
                output.push('\n');
            }
            output.push_str(&deleted.output);
        }
    }
    Ok(out(output))
}

pub fn merge(wd: &Path, target: &str, mode: &str) -> Result<OpOutput> {
    let args: Vec<&str> = match mode {
        "ff-only" => vec!["merge", "--ff-only", target],
        "no-ff" => vec!["merge", "--no-ff", "--no-edit", target],
        "squash" => vec!["merge", "--squash", target],
        _ => vec!["merge", "--no-edit", target],
    };
    Ok(out(git(wd, &args)?))
}

pub fn cherry_pick(wd: &Path, id: &str, no_commit: bool) -> Result<OpOutput> {
    let args: Vec<&str> = if no_commit {
        vec!["cherry-pick", "--no-commit", id]
    } else {
        vec!["cherry-pick", id]
    };
    Ok(out(git(wd, &args)?))
}

pub fn revert(wd: &Path, id: &str, no_commit: bool) -> Result<OpOutput> {
    let args: Vec<&str> = if no_commit {
        vec!["revert", "--no-commit", id]
    } else {
        vec!["revert", "--no-edit", id]
    };
    Ok(out(git(wd, &args)?))
}

pub fn fetch(wd: &Path, remote: Option<&str>, prune: bool) -> Result<OpOutput> {
    let mut args = vec!["fetch"];
    match remote.map(str::trim).filter(|s| !s.is_empty()) {
        Some(r) => {
            if prune { args.push("--prune"); }
            args.push(r);
        }
        None => {
            args.push("--all");
            if prune { args.push("--prune"); }
        }
    }
    Ok(out(git(wd, &args)?))
}

/// Deletes untracked `.orig` merge backup files (either for a single resolved file
/// or across the working tree after a merge completes).
pub fn delete_orig_files(repo: &Repository, specific_file: Option<&str>) {
    let Ok(wd) = workdir(repo) else { return };
    if let Some(f) = specific_file {
        let orig = wd.join(format!("{f}.orig"));
        if orig.is_file() {
            let _ = std::fs::remove_file(orig);
        }
        return;
    }
    let mut opts = git2::StatusOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true).include_ignored(false);
    if let Ok(statuses) = repo.statuses(Some(&mut opts)) {
        for e in statuses.iter() {
            if e.status().is_wt_new() {
                if let Some(path) = e.path() {
                    if path.ends_with(".orig") {
                        let full = wd.join(path);
                        if full.is_file() {
                            let _ = std::fs::remove_file(full);
                        }
                    }
                }
            }
        }
    }
}

pub fn stash_branch(wd: &Path, name: &str, index: usize) -> Result<OpOutput> {
    let r = format!("stash@{{{index}}}");
    Ok(out(git(wd, &["stash", "branch", name, &r])?))
}

pub fn remote_set_url(wd: &Path, name: &str, url: &str) -> Result<OpOutput> {
    Ok(out(git(wd, &["remote", "set-url", name, url])?))
}

pub fn branch_delete_both(wd: &Path, local: &str, remote: &str, remote_branch: &str, force: bool) -> Result<OpOutput> {
    let b_short = remote_branch.strip_prefix(&format!("{remote}/")).unwrap_or(remote_branch);
    let mut parts = Vec::new();
    let local_out = git(wd, &["branch", if force { "-D" } else { "-d" }, local])?;
    if !local_out.trim().is_empty() {
        parts.push(local_out.trim().to_string());
    }
    let remote_out = git(wd, &["push", remote, "--delete", b_short])?;
    if !remote_out.trim().is_empty() {
        parts.push(remote_out.trim().to_string());
    }
    Ok(out(parts.join("\n")))
}

pub fn create_patch(wd: &Path, id: &str, dest: &str) -> Result<OpOutput> {
    let patch = crate::cli::git_stdout(wd, &["format-patch", "-1", "--stdout", id])?;
    std::fs::write(dest, patch)?;
    Ok(OpOutput { path: Some(dest.to_string()), ..Default::default() })
}

pub fn apply_patch(wd: &Path, patch_path: &str) -> Result<OpOutput> {
    Ok(out(git(wd, &["apply", patch_path])?))
}

pub fn drop_commit(repo: &Repository, id: &str) -> Result<OpOutput> {
    let target = repo.find_commit(git2::Oid::from_str(id)?)?;
    if target.parent_count() > 1 {
        bail!("cannot drop a merge commit directly; use reset or interactive rebase");
    }
    let base = if target.parent_count() == 1 {
        Some(target.parent_id(0)?.to_string())
    } else {
        None
    };
    let commits = crate::rebase::plan(repo, base.as_deref())?.commits;
    if !commits.iter().any(|c| c.id == id) {
        bail!("commit {} is not reachable on HEAD's linear history", &id[..7.min(id.len())]);
    }
    if commits.len() == 1 {
        // Dropping the only commit (HEAD) is a hard reset to its parent.
        if let Some(parent) = base.as_deref() {
            return reset(&workdir(repo)?, parent, "hard");
        }
        bail!("cannot drop the only root commit");
    }
    let steps: Vec<crate::rebase::Step> = commits
        .into_iter()
        .map(|c| crate::rebase::Step {
            action: if c.id == id { "drop".into() } else { "pick".into() },
            id: c.id,
            message: None,
        })
        .collect();
    crate::rebase::run(repo, base.as_deref(), &steps)
}
