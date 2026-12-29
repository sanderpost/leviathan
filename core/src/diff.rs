//! Diffs for commits and the working tree, plus hunk-level staging.
use crate::bail;
use crate::error::Result;
use git2::{ApplyLocation, ApplyOptions, Commit, Delta, Diff, DiffFindOptions, DiffOptions, Oid, Patch, Repository};
use serde::Serialize;
use std::path::Path;

const MAX_LINES: usize = 20_000;

#[derive(Clone, Debug, Serialize)]
pub struct FileStat {
    pub path: String,
    pub old_path: Option<String>,
    pub status: String,
    pub additions: usize,
    pub deletions: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct CommitDetail {
    pub id: String,
    pub short_id: String,
    pub summary: String,
    pub message: String,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub committer: String,
    pub committer_email: String,
    pub commit_time: i64,
    pub parents: Vec<String>,
    pub files: Vec<FileStat>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CompareResult {
    pub from_id: String,
    pub from_short_id: String,
    pub from_summary: String,
    pub to_id: String,
    pub to_short_id: String,
    pub to_summary: String,
    pub files: Vec<FileStat>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DiffLine {
    pub origin: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spans: Option<Vec<crate::highlight::SyntaxSpan>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hunk {
    pub header: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub status: String,
    pub binary: bool,
    pub hunks: Vec<Hunk>,
    pub additions: usize,
    pub deletions: usize,
    pub truncated: bool,
}

pub fn delta_status(d: Delta) -> &'static str {
    match d {
        Delta::Added => "added",
        Delta::Deleted => "deleted",
        Delta::Modified => "modified",
        Delta::Renamed => "renamed",
        Delta::Copied => "copied",
        Delta::Typechange => "typechange",
        Delta::Untracked => "untracked",
        Delta::Conflicted => "conflicted",
        _ => "modified",
    }
}

fn base_opts(ignore_whitespace: bool, full_file: bool) -> DiffOptions {
    let mut o = DiffOptions::new();
    o.context_lines(if full_file { MAX_LINES as u32 } else { 3 }).interhunk_lines(0);
    if ignore_whitespace {
        o.ignore_whitespace(true);
    }
    o
}

fn path_str(p: Option<&Path>) -> Option<String> {
    p.map(|p| p.to_string_lossy().to_string())
}

fn empty_diff(path: &str) -> FileDiff {
    FileDiff {
        path: path.to_string(),
        old_path: None,
        status: "unmodified".into(),
        binary: false,
        hunks: vec![],
        additions: 0,
        deletions: 0,
        truncated: false,
    }
}

fn patch_to_file(diff: &Diff, idx: usize, highlight: bool) -> Result<FileDiff> {
    let delta = diff.get_delta(idx).ok_or_else(|| crate::error::Error::msg("no such delta"))?;
    let path = path_str(delta.new_file().path()).or_else(|| path_str(delta.old_file().path())).unwrap_or_default();
    let old = path_str(delta.old_file().path());
    let status = delta_status(delta.status()).to_string();
    let old_path = if old.as_deref() != Some(path.as_str()) { old } else { None };

    let patch = Patch::from_diff(diff, idx)?;
    let mut fd = FileDiff { path, old_path, status, binary: false, hunks: vec![], additions: 0, deletions: 0, truncated: false };
    let patch = match patch {
        Some(p) => p,
        None => {
            fd.binary = true;
            return Ok(fd);
        }
    };
    if patch.delta().flags().contains(git2::DiffFlags::BINARY) {
        fd.binary = true;
        return Ok(fd);
    }
    let (_, adds, dels) = patch.line_stats()?;
    fd.additions = adds;
    fd.deletions = dels;
    let mut total = 0;
    let mut old_hl = highlight.then(|| crate::highlight::Highlighter::new(&fd.path));
    let mut new_hl = highlight.then(|| crate::highlight::Highlighter::new(&fd.path));
    for h in 0..patch.num_hunks() {
        let (hunk, n) = patch.hunk(h)?;
        let header = String::from_utf8_lossy(hunk.header()).trim_end().to_string();
        let mut lines = Vec::with_capacity(n);
        for l in 0..n {
            let line = patch.line_in_hunk(h, l)?;
            let origin = match line.origin() {
                '+' | '-' | ' ' => line.origin().to_string(),
                '>' | '<' | '=' => "\\".to_string(),
                _ => continue,
            };
            let content = if origin == "\\" {
                "\\ No newline at end of file".to_string()
            } else {
                String::from_utf8_lossy(line.content()).trim_end_matches(['\n', '\r']).to_string()
            };
            // Old and new sides are parsed separately so multi-line constructs stay consistent.
            let spans = match origin.as_str() {
                "-" => old_hl.as_mut().and_then(|h| h.line(&content)),
                "+" => new_hl.as_mut().and_then(|h| h.line(&content)),
                " " => {
                    let _ = old_hl.as_mut().and_then(|h| h.line(&content));
                    new_hl.as_mut().and_then(|h| h.line(&content))
                }
                _ => None,
            };
            lines.push(DiffLine { origin, old_no: line.old_lineno(), new_no: line.new_lineno(), content, spans });
            total += 1;
        }
        fd.hunks.push(Hunk { header, lines });
        if total > MAX_LINES {
            fd.truncated = true;
            break;
        }
    }
    Ok(fd)
}

fn commit_diff<'r>(repo: &'r Repository, c: &Commit, ignore_whitespace: bool, full_file: bool) -> Result<Diff<'r>> {
    let tree = c.tree()?;
    let parent_tree = if c.parent_count() > 0 { Some(c.parent(0)?.tree()?) } else { None };
    let mut o = base_opts(ignore_whitespace, full_file);
    let mut d = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), Some(&mut o))?;
    let mut fo = DiffFindOptions::new();
    fo.renames(true);
    d.find_similar(Some(&mut fo))?;
    Ok(d)
}

fn diff_files_summary(d: &Diff) -> Vec<FileStat> {
    let n = d.deltas().len();
    let mut files = Vec::with_capacity(n);
    for (i, delta) in d.deltas().enumerate() {
        let path = path_str(delta.new_file().path()).or_else(|| path_str(delta.old_file().path())).unwrap_or_default();
        let old = path_str(delta.old_file().path());
        let (mut adds, mut dels) = (0, 0);
        if n <= 400 {
            if let Ok(Some(p)) = Patch::from_diff(d, i) {
                if let Ok((_, a, r)) = p.line_stats() {
                    adds = a;
                    dels = r;
                }
            }
        }
        files.push(FileStat {
            old_path: if old.as_deref() != Some(path.as_str()) { old } else { None },
            path,
            status: delta_status(delta.status()).into(),
            additions: adds,
            deletions: dels,
        });
    }
    files
}

pub fn commit_detail(repo: &Repository, id: &str) -> Result<CommitDetail> {
    let c = repo.find_commit(Oid::from_str(id)?)?;
    let d = commit_diff(repo, &c, false, false)?;
    let files = diff_files_summary(&d);
    let a = c.author();
    let cm = c.committer();
    let full = c.id().to_string();
    Ok(CommitDetail {
        short_id: full[..7].into(),
        id: full,
        summary: c.summary().unwrap_or("").into(),
        message: c.message().unwrap_or("").into(),
        author: a.name().unwrap_or("").into(),
        email: a.email().unwrap_or("").into(),
        time: a.when().seconds(),
        committer: cm.name().unwrap_or("").into(),
        committer_email: cm.email().unwrap_or("").into(),
        commit_time: cm.when().seconds(),
        parents: c.parent_ids().map(|p| p.to_string()).collect(),
        files,
    })
}

pub fn commit_file_diff(repo: &Repository, id: &str, file: &str, highlight: bool, ignore_whitespace: bool, full_file: bool) -> Result<FileDiff> {
    let c = repo.find_commit(Oid::from_str(id)?)?;
    let d = commit_diff(repo, &c, ignore_whitespace, full_file)?;
    file_diff(&d, file, highlight)
}

fn file_diff(d: &Diff, file: &str, highlight: bool) -> Result<FileDiff> {
    let matches = |p: &Path| Path::new(p.to_string_lossy().as_ref()) == Path::new(file);
    for (i, delta) in d.deltas().enumerate() {
        if delta.new_file().path().is_some_and(matches) || delta.old_file().path().is_some_and(matches) {
            return patch_to_file(d, i, highlight);
        }
    }
    Ok(empty_diff(file))
}

fn tree_pair_diff<'r>(repo: &'r Repository, from: &str, to: &str, ignore_whitespace: bool, full_file: bool) -> Result<(Commit<'r>, Commit<'r>, Diff<'r>)> {
    let c_from = repo.revparse_single(from)?.peel_to_commit()?;
    let c_to = repo.revparse_single(to)?.peel_to_commit()?;
    let t_from = c_from.tree()?;
    let t_to = c_to.tree()?;
    let mut o = base_opts(ignore_whitespace, full_file);
    let mut d = repo.diff_tree_to_tree(Some(&t_from), Some(&t_to), Some(&mut o))?;
    let mut fo = DiffFindOptions::new();
    fo.renames(true);
    d.find_similar(Some(&mut fo))?;
    Ok((c_from, c_to, d))
}

pub fn compare(repo: &Repository, from: &str, to: &str, ignore_whitespace: bool) -> Result<CompareResult> {
    let (c_from, c_to, d) = tree_pair_diff(repo, from, to, ignore_whitespace, false)?;
    let files = diff_files_summary(&d);
    let from_id = c_from.id().to_string();
    let to_id = c_to.id().to_string();
    Ok(CompareResult {
        from_short_id: from_id[..7].into(),
        from_id,
        from_summary: c_from.summary().unwrap_or("").into(),
        to_short_id: to_id[..7].into(),
        to_id,
        to_summary: c_to.summary().unwrap_or("").into(),
        files,
    })
}

pub fn compare_file_diff(repo: &Repository, from: &str, to: &str, file: &str, highlight: bool, ignore_whitespace: bool, full_file: bool) -> Result<FileDiff> {
    let (_, _, d) = tree_pair_diff(repo, from, to, ignore_whitespace, full_file)?;
    file_diff(&d, file, highlight)
}

fn head_tree(repo: &Repository) -> Option<git2::Tree<'_>> {
    repo.head().ok().and_then(|h| h.peel_to_tree().ok())
}

pub fn workdir_diff(repo: &Repository, file: &str, staged: bool, highlight: bool, ignore_whitespace: bool, full_file: bool) -> Result<FileDiff> {
    let mut o = base_opts(ignore_whitespace, full_file);
    o.pathspec(file).disable_pathspec_match(true);
    let d = if staged {
        repo.diff_tree_to_index(head_tree(repo).as_ref(), None, Some(&mut o))?
    } else {
        o.include_untracked(true).recurse_untracked_dirs(true).show_untracked_content(true);
        repo.diff_index_to_workdir(None, Some(&mut o))?
    };
    if d.deltas().len() == 0 {
        return Ok(empty_diff(file));
    }
    patch_to_file(&d, 0, highlight)
}

#[derive(Clone, Copy, Debug, Serialize)]
pub enum HunkAction {
    Stage,
    Unstage,
    Discard,
}

/// Applies exactly one hunk (by index, as shown by `workdir_diff`) to the index
/// or the working tree.
/// Returns a backup id when the working tree was modified (discard), for undo.
pub fn apply_hunk(repo: &Repository, file: &str, hunk: usize, action: HunkAction) -> Result<Option<String>> {
    if let HunkAction::Stage = action {
        if repo.status_file(Path::new(file)).map(|s| s.is_wt_new()).unwrap_or(false) {
            return crate::status::stage(repo, &[file.to_string()]).map(|_| None);
        }
    }
    let mut o = base_opts(false, false);
    o.pathspec(file).disable_pathspec_match(true);
    let (diff, loc) = match action {
        HunkAction::Stage => (repo.diff_index_to_workdir(None, Some(&mut o))?, ApplyLocation::Index),
        HunkAction::Unstage => {
            o.reverse(true);
            (repo.diff_tree_to_index(head_tree(repo).as_ref(), None, Some(&mut o))?, ApplyLocation::Index)
        }
        HunkAction::Discard => {
            o.reverse(true);
            (repo.diff_index_to_workdir(None, Some(&mut o))?, ApplyLocation::WorkDir)
        }
    };
    if diff.deltas().len() == 0 {
        bail!("no changes for {file}");
    }
    let backup = match action {
        HunkAction::Discard => Some(crate::backup::save(repo, &[file.to_string()])?),
        _ => None,
    };
    let mut seen = 0usize;
    let mut matched = false;
    {
        let mut ao = ApplyOptions::new();
        ao.hunk_callback(|_h| {
            let keep = seen == hunk;
            if keep {
                matched = true;
            }
            seen += 1;
            keep
        });
        repo.apply(&diff, loc, Some(&mut ao))?;
    }
    if !matched {
        bail!("hunk {hunk} no longer exists; refresh and try again");
    }
    Ok(backup)
}

/// Applies selected line indices (0-based within `hunk` as returned by `workdir_diff`)
/// to the index or working tree via a synthesized minimal unified patch.
/// Returns a backup id when discarding from the working tree.
pub fn apply_lines(
    repo: &Repository,
    file: &str,
    hunk_idx: usize,
    line_indices: &[usize],
    action: HunkAction,
) -> Result<Option<String>> {
    if line_indices.is_empty() {
        bail!("no lines selected");
    }
    let selected: std::collections::HashSet<usize> = line_indices.iter().copied().collect();
    let wd = crate::ops::workdir(repo)?;

    let mut o = base_opts(false, false);
    o.pathspec(file).disable_pathspec_match(true);
    let diff = match action {
        HunkAction::Stage => {
            o.include_untracked(true).recurse_untracked_dirs(true).show_untracked_content(true);
            repo.diff_index_to_workdir(None, Some(&mut o))?
        }
        HunkAction::Unstage => repo.diff_tree_to_index(head_tree(repo).as_ref(), None, Some(&mut o))?,
        HunkAction::Discard => {
            o.include_untracked(true).recurse_untracked_dirs(true).show_untracked_content(true);
            repo.diff_index_to_workdir(None, Some(&mut o))?
        }
    };
    if diff.deltas().len() == 0 {
        bail!("no changes for {file}");
    }
    let patch = Patch::from_diff(&diff, 0)?
        .ok_or_else(|| crate::error::Error::msg(format!("cannot apply line patch to binary file {file}")))?;
    if hunk_idx >= patch.num_hunks() {
        bail!("hunk {hunk_idx} no longer exists; refresh and try again");
    }

    let delta = patch.delta();
    let delta_status = delta.status();
    let is_new_file = matches!(delta_status, Delta::Added | Delta::Untracked);
    let is_deleted_file = matches!(delta_status, Delta::Deleted);

    let (hunk, n) = patch.hunk(hunk_idx)?;
    let old_start = hunk.old_start();
    let new_start = hunk.new_start();

    let mut body = String::new();
    let mut old_count = 0u32;
    let mut new_count = 0u32;
    let mut changed = 0usize;
    let mut display_idx = 0usize;
    let mut last_kept = false;

    for l in 0..n {
        let line = patch.line_in_hunk(hunk_idx, l)?;
        let origin = line.origin();
        if matches!(origin, '>' | '<' | '=') {
            if last_kept {
                body.push_str("\\ No newline at end of file\n");
            }
            display_idx += 1;
            continue;
        }
        if !matches!(origin, '+' | '-' | ' ') {
            continue;
        }
        let idx = display_idx;
        display_idx += 1;
        let text = String::from_utf8_lossy(line.content());
        let has_nl = text.ends_with('\n');

        let emit: Option<char> = match action {
            HunkAction::Stage => match origin {
                ' ' => Some(' '),
                '+' => if selected.contains(&idx) { changed += 1; Some('+') } else { None },
                '-' => if selected.contains(&idx) { changed += 1; Some('-') } else { Some(' ') },
                _ => None,
            },
            HunkAction::Unstage | HunkAction::Discard => match origin {
                ' ' => Some(' '),
                '+' => if selected.contains(&idx) { changed += 1; Some('+') } else { Some(' ') },
                '-' => if selected.contains(&idx) { changed += 1; Some('-') } else { None },
                _ => None,
            },
        };

        if let Some(ch) = emit {
            match ch {
                ' ' => { old_count += 1; new_count += 1; }
                '-' => { old_count += 1; }
                '+' => { new_count += 1; }
                _ => {}
            }
            body.push(ch);
            body.push_str(&text);
            if !has_nl {
                body.push('\n');
            }
            last_kept = true;
        } else {
            last_kept = false;
        }
    }

    if changed == 0 {
        bail!("no changed lines selected");
    }

    let backup = match action {
        HunkAction::Discard => Some(crate::backup::save(repo, &[file.to_string()])?),
        _ => None,
    };

    let (old_hdr, new_hdr, adj_old_start, adj_new_start) = match action {
        HunkAction::Stage => {
            if is_new_file {
                ("/dev/null".to_string(), format!("b/{file}"), 0, 1)
            } else if is_deleted_file && new_count == 0 {
                (format!("a/{file}"), "/dev/null".to_string(), old_start, 0)
            } else {
                (format!("a/{file}"), format!("b/{file}"), old_start, new_start.max(1))
            }
        }
        HunkAction::Unstage | HunkAction::Discard => {
            if is_new_file && old_count == 0 {
                ("/dev/null".to_string(), format!("b/{file}"), 0, new_start.max(1))
            } else if is_deleted_file && new_count == 0 {
                (format!("a/{file}"), "/dev/null".to_string(), old_start.max(1), 0)
            } else {
                (format!("a/{file}"), format!("b/{file}"), old_start.max(1), new_start.max(1))
            }
        }
    };

    let full_patch = format!(
        "diff --git a/{file} b/{file}\n--- {old_hdr}\n+++ {new_hdr}\n@@ -{adj_old_start},{old_count} +{adj_new_start},{new_count} @@\n{body}"
    );

    let args: Vec<&str> = match action {
        HunkAction::Stage => vec!["apply", "--cached", "--unidiff-zero", "-"],
        HunkAction::Unstage => vec!["apply", "--cached", "--reverse", "--unidiff-zero", "-"],
        HunkAction::Discard => vec!["apply", "--reverse", "--unidiff-zero", "-"],
    };
    crate::cli::run(&wd, &args, Some(&full_patch))?;
    Ok(backup)
}
