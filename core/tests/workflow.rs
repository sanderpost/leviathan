use git2::Repository;
use leviathan_core::{action::Action, diff::{self, HunkAction}, graph, insight, ops, rebase::Step, refs, status};
use std::fs;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").current_dir(dir).args(args).status().unwrap().success();
    assert!(ok, "git {args:?}");
}

#[test]
fn full_workflow() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("repo");
    std::env::set_var("LEVIATHAN_BACKUP_DIR", tmp.path().join("backups"));
    let info = ops::init_repo(dir.to_str().unwrap(), None).unwrap();
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    let mut repo = Repository::open(&info.path).unwrap();

    // first commit
    let body: String = (1..=30).map(|i| format!("line {i}\n")).collect();
    fs::write(dir.join("a.txt"), &body).unwrap();
    let st = status::status(&repo).unwrap();
    assert_eq!(st.unstaged[0].status, "untracked");
    status::stage_all(&repo).unwrap();
    ops::commit(&dir, "initial", false, false, None).unwrap();

    // two separate hunks; stage only the second one
    let edited = body.replace("line 2\n", "line two\n").replace("line 28\n", "line twenty-eight\n");
    fs::write(dir.join("a.txt"), &edited).unwrap();
    let d = diff::workdir_diff(&repo, "a.txt", false, true, false, false).unwrap();
    assert_eq!(d.hunks.len(), 2);
    diff::apply_hunk(&repo, "a.txt", 1, HunkAction::Stage).unwrap();
    let staged = diff::workdir_diff(&repo, "a.txt", true, true, false, false).unwrap();
    assert_eq!(staged.hunks.len(), 1);
    assert!(staged.hunks[0].header.contains("@@ -25"));
    let unstaged = diff::workdir_diff(&repo, "a.txt", false, true, false, false).unwrap();
    assert_eq!(unstaged.hunks.len(), 1);

    // unstage it again, then discard the first hunk from the working tree
    diff::apply_hunk(&repo, "a.txt", 0, HunkAction::Unstage).unwrap();
    assert!(status::status(&repo).unwrap().staged.is_empty());
    diff::apply_hunk(&repo, "a.txt", 0, HunkAction::Discard).unwrap();
    let now = fs::read_to_string(dir.join("a.txt")).unwrap();
    assert!(now.contains("line 2\n") && now.contains("line twenty-eight"));

    status::stage(&repo, &["a.txt".into()]).unwrap();
    ops::commit(&dir, "edit\n\nbody text", false, false, None).unwrap();

    // branch, commit, merge -> graph should show a merge with two lanes
    ops::branch_create(&dir, "feature", None, true).unwrap();
    fs::write(dir.join("b.txt"), "feature\n").unwrap();
    status::stage_all(&repo).unwrap();
    ops::commit(&dir, "feature work", false, false, None).unwrap();
    let head = status::status(&repo).unwrap().branch;
    assert_eq!(head.as_deref(), Some("feature"));
    let main = refs::refs(&mut repo).unwrap().local
        .into_iter()
        .find(|b| b.name != "feature")
        .unwrap();
    ops::checkout(&repo, &main.name, false, true).unwrap();
    fs::write(dir.join("c.txt"), "main\n").unwrap();
    status::stage_all(&repo).unwrap();
    ops::commit(&dir, "main work", false, false, None).unwrap();
    ops::merge(&dir, "feature", "default").unwrap();

    let g = graph::graph(&mut repo, 100, &[], &[], None).unwrap();
    let rows = &g.rows;
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].parents.len(), 2);
    assert_eq!(g.max_width, 2);
    assert!(rows[0].refs.iter().any(|r| r.is_current));

    // commit details + per-file diff
    let detail = diff::commit_detail(&repo, &rows[0].id).unwrap();
    assert_eq!(detail.parents.len(), 2);
    let edit = rows.iter().find(|r| r.summary == "edit").unwrap();
    let cd = diff::commit_file_diff(&repo, &edit.id, "a.txt", true, false, false).unwrap();
    assert_eq!(cd.additions, 1);

    // blame, history, search
    let blame = insight::blame(&repo, "a.txt", true).unwrap();
    assert_eq!(blame.lines.len(), 30);
    let hist = insight::file_history(&dir, "a.txt", 500).unwrap();
    assert_eq!(hist.entries.len(), 2);
    let found = insight::search(&repo, "feature", 50_000).unwrap();
    assert_eq!(found.ids.len(), 2, "feature work + merge commit");

    // stash round trip and tags
    fs::write(dir.join("c.txt"), "changed\n").unwrap();
    ops::stash_save(&dir, "wip", true).unwrap();
    assert_eq!(refs::refs(&mut repo).unwrap().stashes.len(), 1);
    Action::StashPop { index: 0 }.run(&info.path).unwrap();
    assert_eq!(fs::read_to_string(dir.join("c.txt")).unwrap(), "changed\n");
    ops::tag_create(&dir, "v1.0", "HEAD", Some("release")).unwrap();
    assert_eq!(refs::refs(&mut repo).unwrap().tags[0].name, "v1.0");

    // errors come back as messages, not panics
    assert!(!ops::checkout(&repo, "does-not-exist", false, true).unwrap_err().0.is_empty());
    let invalid = Step { action: "nope".into(), id: edit.id.clone(), message: None };
    let err = Action::RebaseInteractive { base: None, steps: vec![invalid] }.run(&info.path).unwrap_err();
    assert!(err.0.contains("unknown rebase action 'nope'"));
}
