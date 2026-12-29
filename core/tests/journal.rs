use git2::Repository;
use leviathan_core::{action::Action, journal::Journal, ops, status};
use std::fs;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    assert!(Command::new("git").current_dir(dir).args(args).status().unwrap().success(), "git {args:?}");
}

fn repo() -> (tempfile::TempDir, String) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("repo");
    std::env::set_var("LEVIATHAN_BACKUP_DIR", tmp.path().join("backups"));
    let info = ops::init_repo(dir.to_str().unwrap(), None).unwrap();
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    fs::write(dir.join("a.txt"), "one\n").unwrap();
    let repo = Repository::open(&info.path).unwrap();
    status::stage_all(&repo).unwrap();
    ops::commit(repo.workdir().unwrap(), "initial", false, false, Some(false)).unwrap();
    (tmp, info.path)
}

#[test]
fn discard_undo_restores_backup_and_redo_rebuilds_it() {
    let (_tmp, path) = repo();
    let repo = Repository::open(&path).unwrap();
    fs::write(repo.workdir().unwrap().join("a.txt"), "two\n").unwrap();

    let mut journal = Journal::new(path.clone());
    let discarded = journal.run(Action::Discard { files: vec!["a.txt".into()] }, "Discard".into(), vec![]).unwrap();
    assert!(discarded.backup.is_some());
    assert_eq!(fs::read_to_string(repo.workdir().unwrap().join("a.txt")).unwrap(), "one\n");
    assert_eq!(journal.undo_label(), Some("Discard"));

    journal.undo().unwrap();
    assert_eq!(fs::read_to_string(repo.workdir().unwrap().join("a.txt")).unwrap(), "two\n");
    assert_eq!(journal.redo_label(), Some("Discard"));

    let redone = journal.redo().unwrap();
    assert_ne!(redone.backup, discarded.backup);
    assert_eq!(fs::read_to_string(repo.workdir().unwrap().join("a.txt")).unwrap(), "one\n");
}

#[test]
fn failed_action_does_not_enter_the_journal_and_new_work_clears_redo() {
    let (_tmp, path) = repo();
    let mut journal = Journal::new(path.clone());
    assert!(journal.run(Action::Commit { message: "empty".into(), amend: false, no_verify: false, sign: Some(false) }, "Commit".into(), vec![]).is_err());
    assert_eq!(journal.undo_label(), None);

    let repo = Repository::open(&path).unwrap();
    fs::write(repo.workdir().unwrap().join("a.txt"), "two\n").unwrap();
    status::stage_all(&repo).unwrap();
    journal.run(Action::Commit { message: "second".into(), amend: false, no_verify: false, sign: Some(false) }, "Commit".into(), vec![]).unwrap();
    journal.undo().unwrap();
    assert_eq!(journal.redo_label(), Some("Commit"));
    journal.run(Action::StageAll, "Stage".into(), vec![]).unwrap();
    journal.run(Action::UnstageAll, "Unstage".into(), vec![]).unwrap();
    assert_eq!(journal.redo_label(), Some("Commit"));
    fs::write(repo.workdir().unwrap().join("a.txt"), "three\n").unwrap();
    status::stage_all(&repo).unwrap();
    journal.run(Action::Commit { message: "third".into(), amend: false, no_verify: false, sign: Some(false) }, "Commit".into(), vec![]).unwrap();
    assert_eq!(journal.redo_label(), None);
}

#[test]
fn commit_undo_soft_resets_and_redo_creates_a_new_commit() {
    let (_tmp, path) = repo();
    let repo = Repository::open(&path).unwrap();
    fs::write(repo.workdir().unwrap().join("a.txt"), "two\n").unwrap();
    status::stage_all(&repo).unwrap();
    let mut journal = Journal::new(path.clone());
    journal.run(Action::Commit { message: "second".into(), amend: false, no_verify: false, sign: Some(false) }, "Commit".into(), vec![]).unwrap();
    journal.undo().unwrap();
    assert_eq!(status::status(&repo).unwrap().staged[0].path, "a.txt");
    assert_eq!(fs::read_to_string(repo.workdir().unwrap().join("a.txt")).unwrap(), "two\n");
    journal.redo().unwrap();
    let redone = status::status(&repo).unwrap();
    assert_eq!(repo.head().unwrap().peel_to_commit().unwrap().summary(), Some("second"));
    assert!(redone.head_id.is_some());
    assert!(redone.staged.is_empty());
}
