//! Pull / merge requests via the GitHub (`gh`) and GitLab (`glab`) CLIs, so the
//! user's existing login is reused and no tokens pass through this app.
use crate::bail;
use crate::cli::{exec, find_tool};
use crate::error::{Error, Result};
use crate::ops::OpOutput;
use git2::Repository;
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Debug, Serialize)]
pub struct ForgeStatus {
    pub provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authenticated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_url: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PullRequest {
    pub number: usize,
    pub title: String,
    pub author: Option<String>,
    pub head: String,
    pub base: String,
    pub draft: bool,
    pub url: String,
    pub updated_at: Option<String>,
    pub review: Option<String>,
    pub cross: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PullRequestList {
    pub provider: String,
    pub prs: Vec<PullRequest>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DefaultBase {
    pub base: String,
}

struct Forge {
    kind: &'static str,
    bin: &'static str,
}

fn remote_url(repo: &Repository) -> Option<String> {
    let remotes = repo.remotes().ok()?;
    let name = if remotes.iter().flatten().any(|r| r == "origin") {
        "origin".to_string()
    } else {
        remotes.iter().flatten().next()?.to_string()
    };
    repo.find_remote(&name).ok()?.url().map(String::from)
}

fn detect(repo: &Repository) -> Option<(Forge, String)> {
    let url = remote_url(repo)?;
    let lower = url.to_lowercase();
    if lower.contains("github") {
        Some((Forge { kind: "github", bin: "gh" }, url))
    } else if lower.contains("gitlab") {
        Some((Forge { kind: "gitlab", bin: "glab" }, url))
    } else {
        None
    }
}

fn require(repo: &Repository) -> Result<(Forge, String)> {
    let (forge, _) = detect(repo).ok_or_else(|| Error::msg("no GitHub or GitLab remote found"))?;
    let bin = find_tool(forge.bin).ok_or_else(|| {
        Error(format!("the {} CLI was not found. Install it and make sure it is on PATH.", forge.bin))
    })?;
    Ok((forge, bin))
}

/// GitHub hides private repos from accounts without access ("Could not resolve to a
/// Repository"). When `gh` has several accounts logged in, retry with each one's token
/// and remember which account worked for this remote.
fn run_gh(bin: &str, wd: &std::path::Path, url: &str, args: &[&str]) -> Result<crate::cli::Output> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static WORKS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let remembered = WORKS.lock().unwrap().as_ref().and_then(|m| m.get(url).cloned());
    let with_user = |user: &str| -> Option<Result<crate::cli::Output>> {
        let token = exec(bin, wd, &["auth", "token", "--hostname", "github.com", "--user", user], None, &[]).ok()?;
        let token = token.stdout.trim().to_string();
        (!token.is_empty()).then(|| exec(bin, wd, args, None, &[("GH_TOKEN", token.as_str())]))
    };
    if let Some(user) = &remembered {
        if let Some(Ok(out)) = with_user(user) { return Ok(out); }
    }
    let first = exec(bin, wd, args, None, &[]);
    match &first {
        Err(e) if e.0.contains("Could not resolve to a Repository") => {}
        _ => return first,
    }
    for user in gh_accounts(bin, wd) {
        if remembered.as_deref() == Some(user.as_str()) { continue; }
        if let Some(Ok(out)) = with_user(&user) {
            WORKS.lock().unwrap().get_or_insert_with(HashMap::new).insert(url.to_string(), user);
            return Ok(out);
        }
    }
    first.map_err(|e| Error(format!("{}\nNone of your GitHub CLI accounts can see this repository. Sign in with one that can: gh auth login", e.0)))
}

/// Accounts logged in to github.com, from `gh auth status`.
fn gh_accounts(bin: &str, wd: &std::path::Path) -> Vec<String> {
    let text = match exec(bin, wd, &["auth", "status", "--hostname", "github.com"], None, &[]) {
        Ok(o) => format!("{}{}", o.stdout, o.stderr),
        Err(e) => e.0,
    };
    text.lines()
        .filter_map(|l| l.split_once("account ").map(|(_, rest)| rest.split_whitespace().next().unwrap_or("").to_string()))
        .filter(|u| !u.is_empty())
        .collect()
}

pub fn status(repo: &Repository) -> Result<ForgeStatus> {
    let Some((forge, url)) = detect(repo) else {
        return Ok(ForgeStatus::default());
    };
    let bin = find_tool(forge.bin);
    let wd = crate::ops::workdir(repo)?;
    let authenticated = bin.as_ref().is_some_and(|b| exec(b, &wd, &["auth", "status"], None, &[]).is_ok());
    Ok(ForgeStatus {
        provider: Some(forge.kind.to_string()),
        cli: Some(forge.bin.to_string()),
        installed: Some(bin.is_some()),
        authenticated: Some(authenticated),
        remote_url: Some(url),
    })
}

// gh and glab use different keys for the same fields.
#[derive(Deserialize)]
struct CliAuthor {
    #[serde(alias = "username")]
    login: Option<String>,
}

#[derive(Deserialize)]
struct CliRequest {
    #[serde(alias = "iid")]
    number: usize,
    title: String,
    author: Option<CliAuthor>,
    #[serde(rename = "headRefName", alias = "source_branch")]
    head: String,
    #[serde(rename = "baseRefName", alias = "target_branch")]
    base: String,
    #[serde(alias = "isDraft")]
    draft: Option<bool>,
    work_in_progress: Option<bool>,
    #[serde(alias = "web_url")]
    url: String,
    #[serde(alias = "updatedAt")]
    updated_at: Option<String>,
    #[serde(rename = "reviewDecision")]
    review: Option<String>,
    #[serde(rename = "isCrossRepository")]
    cross: Option<bool>,
    source_project_id: Option<u64>,
    target_project_id: Option<u64>,
}

fn parse_requests(stdout: &str) -> Result<Vec<PullRequest>> {
    let requests: Vec<CliRequest> = serde_json::from_str(stdout)?;
    Ok(requests.into_iter().map(|p| PullRequest {
        number: p.number,
        title: p.title,
        author: p.author.and_then(|a| a.login),
        head: p.head,
        base: p.base,
        draft: p.draft.or(p.work_in_progress).unwrap_or(false),
        url: p.url,
        updated_at: p.updated_at,
        review: Some(p.review.unwrap_or_default()),
        cross: Some(p.cross.unwrap_or(p.source_project_id != p.target_project_id)),
    }).collect())
}

pub fn list(repo: &Repository) -> Result<PullRequestList> {
    let (forge, bin) = require(repo)?;
    let wd = crate::ops::workdir(repo)?;
    let url = remote_url(repo).unwrap_or_default();
    let out = if forge.kind == "github" {
        run_gh(&bin, &wd, &url, &["pr", "list", "--state", "open", "--limit", "100", "--json",
            "number,title,author,headRefName,baseRefName,isDraft,url,updatedAt,reviewDecision,isCrossRepository"])?
    } else {
        exec(&bin, &wd, &["mr", "list", "--output", "json", "--per-page", "100"], None, &[])?
    };
    Ok(PullRequestList { provider: forge.kind.to_string(), prs: parse_requests(&out.stdout)? })
}

pub fn create(repo: &Repository, title: &str, body: &str, base: &str, draft: bool) -> Result<OpOutput> {
    let (forge, bin) = require(repo)?;
    let wd = crate::ops::workdir(repo)?;
    let head = repo.head()?;
    if !head.is_branch() {
        bail!("check out a branch to open a pull request");
    }
    let branch = head.shorthand().unwrap_or("").to_string();
    let mut args: Vec<&str> = if forge.kind == "github" {
        vec!["pr", "create", "--title", title, "--body", body, "--base", base, "--head", &branch]
    } else {
        vec!["mr", "create", "--title", title, "--description", body, "--target-branch", base, "--source-branch", &branch, "--yes"]
    };
    if draft {
        args.push("--draft");
    }
    let out = if forge.kind == "github" {
        run_gh(&bin, &wd, &remote_url(repo).unwrap_or_default(), &args)?
    } else {
        exec(&bin, &wd, &args, None, &[])?
    };
    let url = out.stdout.lines().rev().find(|l| l.starts_with("http")).unwrap_or("").to_string();
    Ok(OpOutput { url: Some(url), ..crate::ops::out(out.stdout) })
}

pub fn checkout(repo: &Repository, number: u64) -> Result<OpOutput> {
    let (forge, bin) = require(repo)?;
    let wd = crate::ops::workdir(repo)?;
    let n = number.to_string();
    let sub = if forge.kind == "github" { "pr" } else { "mr" };
    let out = if forge.kind == "github" {
        run_gh(&bin, &wd, &remote_url(repo).unwrap_or_default(), &[sub, "checkout", &n])?
    } else {
        exec(&bin, &wd, &[sub, "checkout", &n], None, &[])?
    };
    Ok(crate::ops::out(format!("{}{}", out.stdout, out.stderr)))
}

/// The remote's default branch (from refs/remotes/<remote>/HEAD), or main/master.
pub fn default_base(repo: &Repository) -> Result<DefaultBase> {
    for remote in repo.remotes()?.iter().flatten() {
        if let Ok(r) = repo.find_reference(&format!("refs/remotes/{remote}/HEAD")) {
            if let Some(t) = r.symbolic_target() {
                let prefix = format!("refs/remotes/{remote}/");
                return Ok(DefaultBase { base: t.trim_start_matches(&prefix).to_string() });
            }
        }
    }
    for c in ["main", "master", "develop"] {
        if repo.find_branch(c, git2::BranchType::Local).is_ok() {
            return Ok(DefaultBase { base: c.to_string() });
        }
    }
    Ok(DefaultBase { base: "main".to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_github_and_gitlab_request_fields() {
        let prs = parse_requests(r#"[
            {"number":1,"title":"PR","author":{"login":"alice"},"headRefName":"a","baseRefName":"main",
             "isDraft":false,"url":"pr","reviewDecision":"APPROVED","isCrossRepository":true},
            {"iid":2,"title":"MR","author":{"username":"bob"},"source_branch":"b","target_branch":"main",
             "work_in_progress":true,"web_url":"mr","source_project_id":5,"target_project_id":5}
        ]"#).unwrap();
        assert_eq!(prs[0].author.as_deref(), Some("alice"));
        assert_eq!(prs[0].review.as_deref(), Some("APPROVED"));
        assert_eq!(prs[0].cross, Some(true));
        assert_eq!(prs[1].number, 2);
        assert_eq!(prs[1].author.as_deref(), Some("bob"));
        assert!(prs[1].draft);
        assert_eq!(prs[1].cross, Some(false));
    }
}
