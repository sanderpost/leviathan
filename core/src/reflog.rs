use crate::{cli, error::{Error, Result}, ops};
use git2::{Oid, Repository};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Clone, Debug, Serialize)]
pub struct ReflogResult {
    pub entries: Vec<ReflogEntry>,
    pub total: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReflogEntry {
    pub index: usize,
    pub target: String,
    pub previous: Option<String>,
    pub message: String,
    pub actor: String,
    pub timestamp: i64,
    pub available: bool,
    pub unreachable: bool,
}

pub fn entries(repo: &Repository, name: &str, limit: usize) -> Result<ReflogResult> {
    if name != "HEAD" && !name.starts_with("refs/heads/") {
        return Err(Error("Expected HEAD or a local branch".into()));
    }
    if !repo.reference_has_log(name)? {
        return Ok(ReflogResult { entries: vec![], total: 0 });
    }
    let log = repo.reflog(name)?;
    // Graph pagination and user filters say nothing about actual reachability.
    let lost = cli::git_stdout(&ops::workdir(repo)?, &["rev-list", "--reflog", "--not", "--all"])?;
    let unreachable: HashSet<_> = lost.lines().collect();
    let mut entries = Vec::new();
    for (index, entry) in log.iter().take(limit).enumerate() {
        let id = entry.id_new();
        let old = entry.id_old();
        let actor = entry.committer();
        let message = String::from_utf8_lossy(entry.message_bytes().unwrap_or_default());
        let target = id.to_string();
        entries.push(ReflogEntry {
            index,
            unreachable: unreachable.contains(target.as_str()),
            target,
            previous: (!old.is_zero() && old != id && repo.find_commit(old).is_ok()).then(|| old.to_string()),
            message: message.into_owned(),
            actor: actor.name().unwrap_or_default().into(),
            timestamp: actor.when().seconds(),
            available: repo.find_commit(id).is_ok(),
        });
    }
    Ok(ReflogResult { entries, total: log.len() })
}

// Only offer files present in the source. Never remove paths absent from it.
pub fn files(repo: &Repository, id: &str) -> Result<Vec<String>> {
    let source = repo.find_commit(Oid::from_str(id)?)?.tree()?;
    let head = repo.head()?.peel_to_tree()?;
    let diff = repo.diff_tree_to_tree(Some(&head), Some(&source), None)?;
    let mut paths = Vec::new();
    for delta in diff.deltas() {
        let file = delta.new_file();
        if matches!(file.mode(), git2::FileMode::Blob | git2::FileMode::BlobExecutable | git2::FileMode::Link) {
            if let Some(path) = file.path().and_then(|p| p.to_str()) {
                paths.push(path.to_owned());
            }
        }
    }
    Ok(paths)
}

pub fn restore(repo: &Repository, id: &str, paths: &[String]) -> Result<()> {
    let allowed: HashSet<_> = files(repo, id)?.into_iter().collect();
    if paths.is_empty() || paths.iter().any(|p| !allowed.contains(p)) {
        return Err(Error("Select files that differ from HEAD in this revision".into()));
    }
    let cwd = ops::workdir(repo)?;
    let mut status = vec!["--literal-pathspecs", "status", "--porcelain", "--ignored", "-uall", "--"];
    status.extend(paths.iter().map(String::as_str));
    if !cli::git_stdout(&cwd, &status)?.is_empty() {
        return Err(Error("Selected paths have local changes. Commit or stash them before restoring.".into()));
    }
    let source = format!("--source={}", Oid::from_str(id)?);
    let mut args = vec!["--literal-pathspecs", "restore", "--worktree", &source, "--"];
    args.extend(paths.iter().map(String::as_str));
    cli::git(&cwd, &args)?;
    Ok(())
}
