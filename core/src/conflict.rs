//! Parses conflict markers in a working-tree file for the merge editor.
use crate::error::Result;
use git2::Repository;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Segment {
    Common { lines: Vec<String> },
    Conflict { ours: Vec<String>, base: Option<Vec<String>>, theirs: Vec<String>, ours_label: String, theirs_label: String },
}

#[derive(Clone, Debug, Serialize)]
pub struct ConflictFile {
    pub segments: Vec<Segment>,
    pub trailing_newline: bool,
    pub conflicts: usize,
    pub ours_commit: Option<String>,
    pub ours_branch: Option<String>,
    pub theirs_commit: Option<String>,
    pub theirs_branch: Option<String>,
}

pub fn parse_text(text: &str) -> (Vec<Segment>, bool) {
    let trailing_newline = text.ends_with('\n');
    let body = text.strip_suffix('\n').unwrap_or(text);
    let mut segs: Vec<Segment> = Vec::new();
    let mut common: Vec<String> = Vec::new();

    enum St { Normal, Ours, Base, Theirs }
    let mut st = St::Normal;
    let (mut ours, mut base, mut theirs): (Vec<String>, Option<Vec<String>>, Vec<String>) = (vec![], None, vec![]);
    let mut ours_label = String::new();
    let mut raw: Vec<String> = Vec::new();

    for line in body.split('\n') {
        let l = line.trim_end_matches('\r');
        match st {
            St::Normal if l.starts_with("<<<<<<<") => {
                if !common.is_empty() {
                    segs.push(Segment::Common { lines: std::mem::take(&mut common) });
                }
                ours_label = l.trim_start_matches('<').trim().to_string();
                raw = vec![line.to_string()];
                st = St::Ours;
            }
            St::Normal => common.push(line.to_string()),
            St::Ours | St::Base | St::Theirs => {
                raw.push(line.to_string());
                match st {
                    St::Ours if l.starts_with("|||||||") => { base = Some(vec![]); st = St::Base; }
                    St::Ours | St::Base if l.starts_with("=======") => st = St::Theirs,
                    St::Theirs if l.starts_with(">>>>>>>") => {
                        segs.push(Segment::Conflict {
                            ours: std::mem::take(&mut ours),
                            base: base.take(),
                            theirs: std::mem::take(&mut theirs),
                            ours_label: std::mem::take(&mut ours_label),
                            theirs_label: l.trim_start_matches('>').trim().to_string(),
                        });
                        raw.clear();
                        st = St::Normal;
                    }
                    St::Ours => ours.push(line.to_string()),
                    St::Base => base.get_or_insert_with(Vec::new).push(line.to_string()),
                    St::Theirs => theirs.push(line.to_string()),
                    St::Normal => unreachable!(),
                }
            }
        }
    }
    // An unterminated conflict block is kept verbatim.
    common.extend(raw);
    if !common.is_empty() {
        segs.push(Segment::Common { lines: common });
    }
    (segs, trailing_newline)
}

fn short_oid(oid: git2::Oid) -> String {
    let s = oid.to_string();
    s[..s.len().min(6)].to_string()
}

fn read_state_oid(repo: &Repository) -> Option<git2::Oid> {
    for name in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REBASE_HEAD", "REVERT_HEAD"] {
        let p = repo.path().join(name);
        if let Ok(raw) = std::fs::read_to_string(p) {
            if let Some(first) = raw.lines().next() {
                if let Ok(oid) = git2::Oid::from_str(first.trim()) {
                    return Some(oid);
                }
            }
        }
    }
    None
}

fn branch_for_oid(repo: &Repository, oid: git2::Oid) -> Option<String> {
    for kind in [git2::BranchType::Local, git2::BranchType::Remote] {
        if let Ok(branches) = repo.branches(Some(kind)) {
            for b in branches.flatten() {
                if b.0.get().target() == Some(oid) {
                    if let Ok(Some(name)) = b.0.name() {
                        return Some(name.to_string());
                    }
                }
            }
        }
    }
    None
}

/// If a conflict segment has no `diff3` base lines, try to extract the corresponding
/// ancestor lines from git index stage 1 by matching the surrounding common context.
fn fill_base_from_index(repo: &Repository, file: &str, segments: &mut [Segment]) {
    let needs_base = segments.iter().any(|s| matches!(s, Segment::Conflict { base: None, .. }));
    if !needs_base {
        return;
    }
    let Ok(index) = repo.index() else { return };
    let Some(entry) = index.get_path(std::path::Path::new(file), 1) else { return };
    let Ok(blob) = repo.find_blob(entry.id) else { return };
    let Ok(base_text) = std::str::from_utf8(blob.content()) else { return };
    let base_body = base_text.strip_suffix('\n').unwrap_or(base_text);
    let base_lines: Vec<String> = base_body.split('\n').map(|l| l.to_string()).collect();

    // Advance a cursor through `base_lines` matching Common segments verbatim.
    let mut cursor = 0usize;
    let n = segments.len();
    for i in 0..n {
        if let Segment::Common { lines } = &segments[i] {
            if let Some(pos) = find_subslice(&base_lines, lines, cursor) {
                cursor = pos + lines.len();
            }
            continue;
        }
        let has_base = matches!(&segments[i], Segment::Conflict { base: Some(_), .. });
        if has_base {
            continue;
        }
        let end = if i + 1 < n {
            if let Segment::Common { lines: next_common } = &segments[i + 1] {
                find_subslice(&base_lines, next_common, cursor)
            } else {
                None
            }
        } else {
            Some(base_lines.len())
        };
        if let Some(end_pos) = end {
            if end_pos >= cursor {
                let extracted = base_lines[cursor..end_pos].to_vec();
                if let Segment::Conflict { base, .. } = &mut segments[i] {
                    *base = Some(extracted);
                }
                cursor = end_pos;
            }
        }
    }
}

fn find_subslice(haystack: &[String], needle: &[String], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from);
    }
    if from + needle.len() > haystack.len() {
        return None;
    }
    (from..=haystack.len() - needle.len()).find(|&i| haystack[i..i + needle.len()] == *needle)
}

pub fn get(repo: &Repository, file: &str) -> Result<ConflictFile> {
    let wd = crate::ops::workdir(repo)?;
    let bytes = std::fs::read(wd.join(file))?;
    let text = String::from_utf8_lossy(&bytes);
    let (mut segments, trailing_newline) = parse_text(&text);
    fill_base_from_index(repo, file, &mut segments);
    let conflicts = segments.iter().filter(|s| matches!(s, Segment::Conflict { .. })).count();

    let (ours_commit, ours_branch) = match repo.head() {
        Ok(h) => {
            let commit = h.target().map(short_oid);
            let branch = if h.is_branch() {
                h.shorthand().map(|s| s.to_string())
            } else {
                Some("HEAD".to_string())
            };
            (commit, branch)
        }
        Err(_) => (None, None),
    };

    let theirs_oid = read_state_oid(repo);
    let theirs_commit = theirs_oid.map(short_oid);
    let label_theirs = segments.iter().find_map(|s| match s {
        Segment::Conflict { theirs_label, .. } if !theirs_label.is_empty() => Some(theirs_label.clone()),
        _ => None,
    });
    let theirs_branch = label_theirs
        .filter(|l| !(l.len() == 40 && l.chars().all(|c| c.is_ascii_hexdigit())))
        .or_else(|| theirs_oid.and_then(|oid| branch_for_oid(repo, oid)))
        .or(theirs_commit.clone());

    Ok(ConflictFile {
        segments,
        trailing_newline,
        conflicts,
        ours_commit,
        ours_branch,
        theirs_commit,
        theirs_branch,
    })
}

pub fn save(repo: &Repository, file: &str, content: &str, stage: bool) -> Result<crate::ops::OpOutput> {
    let wd = crate::ops::workdir(repo)?;
    std::fs::write(wd.join(file), content)?;
    if stage {
        crate::status::stage(repo, &[file.to_string()])?;
    }
    Ok(crate::ops::out(String::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_diff3_conflicts() {
        let t = "a\n<<<<<<< HEAD\nours\n||||||| base\norig\n=======\ntheirs\n>>>>>>> feature\nz\n";
        let (s, nl) = parse_text(t);
        assert!(nl);
        assert_eq!(s.len(), 3);
        assert_eq!(
            s[1],
            Segment::Conflict {
                ours: vec!["ours".into()],
                base: Some(vec!["orig".into()]),
                theirs: vec!["theirs".into()],
                ours_label: "HEAD".into(),
                theirs_label: "feature".into()
            }
        );
    }

    #[test]
    fn unterminated_block_is_kept() {
        let (s, _) = parse_text("x\n<<<<<<< HEAD\ny");
        assert_eq!(s, vec![Segment::Common { lines: vec!["x".into()] }, Segment::Common { lines: vec!["<<<<<<< HEAD".into(), "y".into()] }]);
    }

    #[test]
    fn get_returns_commit_branch_and_base_from_index() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path();
        let run = |args: &[&str]| {
            let out = std::process::Command::new("git").args(args).current_dir(p).output().unwrap();
            assert!(out.status.success(), "git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
        };
        run(&["init", "-b", "develop"]);
        run(&["config", "user.email", "t@t.com"]);
        run(&["config", "user.name", "T"]);
        std::fs::write(p.join("pkg.json"), "{\n  \"version\": \"2.31.1\"\n}\n").unwrap();
        run(&["add", "pkg.json"]);
        run(&["commit", "-m", "base"]);

        run(&["checkout", "-b", "main"]);
        std::fs::write(p.join("pkg.json"), "{\n  \"version\": \"2.31.3\"\n}\n").unwrap();
        run(&["commit", "-am", "main bump"]);

        run(&["checkout", "develop"]);
        std::fs::write(p.join("pkg.json"), "{\n  \"version\": \"2.32.0-alpha.17\"\n}\n").unwrap();
        run(&["commit", "-am", "dev bump"]);

        let merge = std::process::Command::new("git").args(["merge", "main"]).current_dir(p).output().unwrap();
        assert!(!merge.status.success());

        let repo = Repository::open(p).unwrap();
        let res = get(&repo, "pkg.json").unwrap();
        assert_eq!(res.conflicts, 1);
        assert_eq!(res.ours_branch.as_deref(), Some("develop"));
        assert_eq!(res.theirs_branch.as_deref(), Some("main"));
        assert_eq!(res.ours_commit.as_ref().map(|s| s.len()), Some(6));
        assert_eq!(res.theirs_commit.as_ref().map(|s| s.len()), Some(6));
        let conflict_seg = res.segments.iter().find(|s| matches!(s, Segment::Conflict { .. })).unwrap();
        match conflict_seg {
            Segment::Conflict { base, .. } => assert_eq!(base.as_deref(), Some(["  \"version\": \"2.31.1\"".to_string()].as_slice())),
            Segment::Common { .. } => panic!("expected conflict segment"),
        }
    }
}
