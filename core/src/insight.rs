//! Code insight: blame, file history and commit search.
use crate::bail;
use crate::cli;
use crate::error::Result;
use crate::highlight::{Highlighter, SyntaxSpan, PLAIN};
use git2::{BlameOptions, Oid, Repository, Sort};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct BlameHunk {
    pub id: String,
    pub short_id: String,
    pub author: String,
    pub time: i64,
    pub summary: String,
    pub start_line: usize,
    pub line_count: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct BlameResult {
    pub lines: Vec<String>,
    pub hunks: Vec<BlameHunk>,
    pub spans: Option<Vec<Vec<SyntaxSpan>>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HistoryEntry {
    pub id: String,
    pub short_id: String,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub summary: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct HistoryResult {
    pub entries: Vec<HistoryEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SearchResult {
    pub ids: Vec<String>,
}

pub fn blame(repo: &Repository, file: &str, highlight: bool) -> Result<BlameResult> {
    let head = repo.head()?.peel_to_commit()?;
    let entry = head.tree()?.get_path(Path::new(file))?;
    let blob = repo.find_blob(entry.id())?;
    if blob.is_binary() {
        bail!("{file} is a binary file");
    }
    let content = String::from_utf8_lossy(blob.content()).to_string();
    let lines: Vec<String> = content.lines().map(|l| l.trim_end_matches('\r').to_string()).collect();

    let mut opts = BlameOptions::new();
    opts.newest_commit(head.id());
    let blame = repo.blame_file(Path::new(file), Some(&mut opts))?;

    let mut summaries: HashMap<Oid, String> = HashMap::new();
    let mut hunks = Vec::new();
    for h in blame.iter() {
        let id = h.final_commit_id();
        let summary = summaries
            .entry(id)
            .or_insert_with(|| repo.find_commit(id).ok().and_then(|c| c.summary().map(String::from)).unwrap_or_default())
            .clone();
        let sig = h.final_signature();
        let full = id.to_string();
        hunks.push(BlameHunk {
            short_id: full[..7].into(),
            id: full,
            author: sig.name().unwrap_or("").into(),
            time: sig.when().seconds(),
            summary,
            start_line: h.final_start_line(),
            line_count: h.lines_in_hunk(),
        });
    }
    let spans = if highlight && lines.len() <= 30_000 {
        let mut h = Highlighter::new(file);
        h.enabled().then(|| lines.iter().map(|l| h.line(l).unwrap_or_else(|| vec![SyntaxSpan { cat: PLAIN, text: l.clone() }])).collect())
    } else {
        None
    };
    Ok(BlameResult { lines, hunks, spans })
}

/// History of a single file, following renames (via `git log --follow`).
pub fn file_history(workdir: &Path, file: &str, limit: usize) -> Result<HistoryResult> {
    let n = limit.to_string();
    let out = cli::git(
        workdir,
        &["log", "--follow", "-n", &n, "--format=%H%x1f%an%x1f%ae%x1f%at%x1f%s%x1e", "--", file],
    )?;
    let mut entries = Vec::new();
    for rec in out.split('\x1e') {
        let rec = rec.trim_matches(['\n', '\r']);
        if rec.is_empty() {
            continue;
        }
        let f: Vec<&str> = rec.split('\x1f').collect();
        if f.len() < 5 {
            continue;
        }
        entries.push(HistoryEntry {
            id: f[0].into(),
            short_id: f[0][..7.min(f[0].len())].into(),
            author: f[1].into(),
            email: f[2].into(),
            time: f[3].parse::<i64>().unwrap_or(0),
            summary: f[4].into(),
        });
    }
    Ok(HistoryResult { entries })
}

pub fn search(repo: &Repository, query: &str, max_scan: usize) -> Result<SearchResult> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(SearchResult { ids: vec![] });
    }
    let is_hex = q.chars().all(|c| c.is_ascii_hexdigit()) && q.len() >= 4;
    let mut walk = repo.revwalk()?;
    walk.set_sorting(Sort::TIME)?;
    let _ = walk.push_head();
    for g in ["refs/heads", "refs/remotes", "refs/tags"] {
        let _ = walk.push_glob(g);
    }
    let mut ids = Vec::new();
    for oid in walk.take(max_scan) {
        let oid = match oid { Ok(o) => o, Err(_) => continue };
        let s = oid.to_string();
        let hit = if is_hex && s.starts_with(&q) {
            true
        } else if let Ok(c) = repo.find_commit(oid) {
            let a = c.author();
            c.message().map_or(false, |m| m.to_lowercase().contains(&q))
                || a.name().map_or(false, |n| n.to_lowercase().contains(&q))
                || a.email().map_or(false, |e| e.to_lowercase().contains(&q))
        } else {
            false
        };
        if hit {
            ids.push(s);
            if ids.len() >= 2000 {
                break;
            }
        }
    }
    Ok(SearchResult { ids })
}
