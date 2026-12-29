use git2::Repository;
use leviathan_core::{action::Action, conflict, diff, extras, forge, insight, ops, rebase::{self, Step}, reflog, refs, status};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

struct Repo {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

impl Repo {
    fn new() -> Repo {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("r");
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "T"), ("user.email", "t@example.com"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] {
            git(&dir, &["config", k, v]);
        }
        Repo { _tmp: tmp, dir }
    }
    fn open(&self) -> Repository {
        Repository::open(&self.dir).unwrap()
    }
    fn path(&self) -> &str {
        self.dir.to_str().unwrap()
    }
    fn commit(&self, file: &str, content: &str, msg: &str) -> String {
        fs::write(self.dir.join(file), content).unwrap();
        git(&self.dir, &["add", "-A"]);
        git(&self.dir, &["commit", "-qm", msg]);
        git(&self.dir, &["rev-parse", "HEAD"])
    }
    fn log(&self) -> Vec<String> {
        git(&self.dir, &["log", "--format=%s"]).lines().map(String::from).collect()
    }
}

#[test]
fn reflog_empty_and_amended() {
    let r = Repo::new();
    assert_eq!(reflog::entries(&r.open(), "HEAD", 500).unwrap().total, 0);
    let before = r.commit("a", "original", "before");
    git(&r.dir, &["commit", "--amend", "-qm", "after"]);
    let log = reflog::entries(&r.open(), "HEAD", 500).unwrap();
    assert_eq!(log.entries[0].previous, Some(before));
    assert_eq!(log.entries[0].message, "commit (amend): after");
    assert!(log.entries[1].unreachable);
    assert!(log.entries[1].previous.is_none());
}

#[test]
fn reflog_recovers_reset_without_moving_head() {
    let r = Repo::new();
    let base = r.commit("a", "base", "base");
    let lost = r.commit("a", "lost", "change");
    git(&r.dir, &["reset", "--hard", &base]);
    let log = reflog::entries(&r.open(), "HEAD", 2).unwrap();
    assert_eq!(log.entries[0].previous.as_deref(), Some(lost.as_str()));
    assert_eq!(log.entries[1].target, lost);
    assert!(log.entries[1].unreachable);
    assert_eq!(log.entries.len(), 2);
    let files = reflog::files(&r.open(), &lost).unwrap();
    assert_eq!(files, ["a"]);
    reflog::restore(&r.open(), &lost, &files).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("a")).unwrap(), "lost");
    assert!(reflog::restore(&r.open(), &lost, &files).is_err());
    assert!(reflog::restore(&r.open(), &lost, &[".".into()]).is_err());
    assert!(git(&r.dir, &["diff", "--cached", "--name-only"]).is_empty());
    ops::branch_create(&r.dir, "saved", Some(&lost), false).unwrap();
    assert_eq!(git(&r.dir, &["rev-parse", "HEAD"]), base);
    let branch = reflog::entries(&r.open(), "refs/heads/main", 500).unwrap();
    assert_eq!(branch.entries[1].target, lost);
    assert!(!branch.entries[1].unreachable);
}

#[test]
fn interactive_rebase_reword_squash_drop_reorder() {
    let r = Repo::new();
    let base = r.commit("a", "1", "base");
    let c1 = r.commit("b", "1", "one");
    let c2 = r.commit("c", "1", "two");
    let c3 = r.commit("d", "1", "three");
    let c4 = r.commit("e", "1", "four");

    let plan = rebase::plan(&r.open(), Some(&base)).unwrap();
    let ids: Vec<&str> = plan.commits.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, vec![c1.as_str(), c2.as_str(), c3.as_str(), c4.as_str()]);

    // reorder four before three, reword one, squash two into one with a new message, drop three
    rebase::run(&r.open(), Some(&base), &[
        Step { action: "reword".into(), id: c1, message: Some("one (reworded)".into()) },
        Step { action: "squash".into(), id: c2, message: Some("one + two".into()) },
        Step { action: "pick".into(), id: c4.clone(), message: None },
        Step { action: "drop".into(), id: c3, message: None },
    ]).unwrap();
    assert_eq!(r.log(), vec!["four", "one + two", "base"]);
    assert!(!r.dir.join("d").exists());
    assert_eq!(status::status(&r.open()).unwrap().state, "clean");

    // squashing the oldest commit is rejected up front
    let step = Step { action: "squash".into(), id: c4, message: None };
    let err = rebase::run(&r.open(), Some(&base), &[step]).unwrap_err();
    assert!(err.0.contains("oldest"));
}

#[test]
fn discard_is_undoable_through_backups() {
    let r = Repo::new();
    std::env::set_var("LEVIATHAN_BACKUP_DIR", r.dir.join(".git/backups"));
    r.commit("f.txt", "original\n", "init");
    fs::write(r.dir.join("f.txt"), "precious edit\n").unwrap();
    fs::write(r.dir.join("new.txt"), "untracked\n").unwrap();
    let out = Action::Discard { files: vec!["f.txt".into(), "new.txt".into()] }.run(r.path()).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("f.txt")).unwrap(), "original\n");
    assert!(!r.dir.join("new.txt").exists());
    Action::BackupRestore { backup: out.backup.unwrap() }.run(r.path()).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("f.txt")).unwrap(), "precious edit\n");
    assert_eq!(fs::read_to_string(r.dir.join("new.txt")).unwrap(), "untracked\n");

    // hunk discard also returns a backup
    let out = Action::HunkDiscard { file: "f.txt".into(), hunk: 0 }.run(r.path()).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("f.txt")).unwrap(), "original\n");
    Action::BackupRestore { backup: out.backup.unwrap() }.run(r.path()).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("f.txt")).unwrap(), "precious edit\n");
}

#[test]
fn merge_conflict_editor_flow_and_undo_primitives() {
    let r = Repo::new();
    let base = r.commit("f.txt", "top\nmiddle\nbottom\n", "base");
    git(&r.dir, &["checkout", "-qb", "other"]);
    r.commit("f.txt", "top\ntheirs\nbottom\n", "theirs");
    git(&r.dir, &["checkout", "-q", "main"]);
    let ours = r.commit("f.txt", "top\nours\nbottom\n", "ours");

    assert!(ops::merge(&r.dir, "other", "default").is_err());
    let st = status::status(&r.open()).unwrap();
    assert_eq!(st.state, "merge");
    assert_eq!(st.conflicted[0].path, "f.txt");

    let c = conflict::get(&r.open(), "f.txt").unwrap();
    assert_eq!(c.conflicts, 1);
    let conflict::Segment::Conflict { ours: left, theirs: right, .. } = &c.segments[1] else {
        panic!("expected conflict segment");
    };
    assert_eq!(left, &["ours"]);
    assert_eq!(right, &["theirs"]);

    conflict::save(&r.open(), "f.txt", "top\nours\ntheirs\nbottom\n", true).unwrap();
    let st = status::status(&r.open()).unwrap();
    assert!(st.conflicted.is_empty());
    ops::continue_or_abort(&r.open(), false).unwrap();
    assert_eq!(status::status(&r.open()).unwrap().state, "clean");
    assert_eq!(fs::read_to_string(r.dir.join("f.txt")).unwrap(), "top\nours\ntheirs\nbottom\n");

    // undoing the merge commit: soft reset + resume the merge, then committing again recreates it
    let merge_commit = git(&r.dir, &["rev-parse", "HEAD"]);
    let theirs = git(&r.dir, &["rev-parse", "other"]);
    ops::reset(&r.dir, &ours, "soft").unwrap();
    ops::merge_resume(&r.open(), &theirs, Some("Merge other")).unwrap();
    assert_eq!(status::status(&r.open()).unwrap().state, "merge");
    let redo = ops::commit(&r.dir, "Merge other", false, false, None).unwrap();
    assert_eq!(redo.parents.unwrap(), [ours.as_str(), theirs.as_str()]);
    assert_ne!(git(&r.dir, &["rev-parse", "HEAD"]), merge_commit);

    // undo of a merge = reset --keep to the previous head
    ops::reset(&r.dir, &ours, "keep").unwrap();
    assert_eq!(git(&r.dir, &["rev-parse", "HEAD"]), ours);

    // undo of a branch delete = ref.set back to the old tip
    ops::branch_delete(&r.dir, "other", true, None).unwrap();
    Action::RefSet { name: "refs/heads/other".into(), target: base.clone() }.run(r.path()).unwrap();
    assert_eq!(git(&r.dir, &["rev-parse", "other"]), base);

    // undo of a stash drop = stash.store
    fs::write(r.dir.join("f.txt"), "dirty\n").unwrap();
    ops::stash_save(&r.dir, "keep me", false).unwrap();
    let stash = refs::refs(&mut r.open()).unwrap().stashes.remove(0);
    Action::StashDrop { index: 0 }.run(r.path()).unwrap();
    Action::StashStore { target: stash.target.clone(), message: stash.message }.run(r.path()).unwrap();
    assert_eq!(refs::refs(&mut r.open()).unwrap().stashes[0].target, stash.target);
}

#[test]
fn lfs_patterns_submodules_and_forge_detection() {
    let r = Repo::new();
    fs::write(r.dir.join(".gitattributes"), "*.psd filter=lfs diff=lfs merge=lfs -text\n# *.zip filter=lfs\n*.txt text\n").unwrap();
    r.commit("x", "1", "init");
    let info = extras::lfs_info(&r.dir).unwrap();
    assert_eq!(info.patterns, ["*.psd"]);
    assert!(extras::submodules(&r.open()).unwrap().submodules.is_empty());
    assert!(forge::status(&r.open()).unwrap().provider.is_none());
    git(&r.dir, &["remote", "add", "origin", "git@github.com:example/demo.git"]);
    assert_eq!(forge::status(&r.open()).unwrap().provider.as_deref(), Some("github"));
    assert_eq!(forge::default_base(&r.open()).unwrap().base, "main");
}

#[test]
fn full_file_diff_preserves_context_across_staging_and_commits() {
    let r = Repo::new();
    let text: String = (1..=40).map(|i| format!("line {i}\n")).collect();
    let base = r.commit("a", &text, "base");
    let edited = text.replace("line 10\n", "first\n").replace("line 30\n", "second\n");
    fs::write(r.dir.join("a"), &edited).unwrap();
    let compact = diff::workdir_diff(&r.open(), "a", false, true, false, false).unwrap();
    assert_eq!(compact.hunks.len(), 2);
    let full = diff::workdir_diff(&r.open(), "a", false, true, false, true).unwrap();
    let lines = &full.hunks[0].lines;
    assert_eq!(lines.len(), 42);
    assert_eq!(lines[0].old_no, Some(1));
    assert_eq!(lines.last().unwrap().new_no, Some(40));
    git(&r.dir, &["add", "a"]);
    let staged = diff::workdir_diff(&r.open(), "a", true, true, false, true).unwrap();
    let id = r.commit("a", &edited, "edit");
    let committed = diff::commit_file_diff(&r.open(), &id, "a", true, false, true).unwrap();
    let compared = diff::compare_file_diff(&r.open(), &base, &id, "a", true, false, true).unwrap();
    assert_eq!(full.hunks.len(), 1);
    for view in [staged, committed, compared] {
        assert_eq!(view.path, full.path);
        assert_eq!(view.old_path, full.old_path);
        assert_eq!(view.status, full.status);
        assert_eq!(view.binary, full.binary);
        assert_eq!(view.additions, full.additions);
        assert_eq!(view.deletions, full.deletions);
        assert_eq!(view.truncated, full.truncated);
        assert_eq!(view.hunks.len(), 1);
        assert_eq!(view.hunks[0].header, full.hunks[0].header);
        assert_eq!(view.hunks[0].lines.len(), lines.len());
        for (actual, expected) in view.hunks[0].lines.iter().zip(lines) {
            assert_eq!(actual.origin, expected.origin);
            assert_eq!(actual.old_no, expected.old_no);
            assert_eq!(actual.new_no, expected.new_no);
            assert_eq!(actual.content, expected.content);
            assert_eq!(actual.spans, expected.spans);
        }
    }
}

#[test]
fn highlighted_diff_and_blame() {
    let r = Repo::new();
    r.commit("lib.rs", "fn a() {}\n", "init");
    fs::write(r.dir.join("lib.rs"), "fn a() {}\n// note\n").unwrap();
    let d = diff::workdir_diff(&r.open(), "lib.rs", false, true, false, false).unwrap();
    let added = &d.hunks[0].lines[1];
    assert_eq!(added.origin, "+");
    assert_eq!(added.spans.as_ref().unwrap()[0].cat, 1, "comment category");
    let plain = diff::workdir_diff(&r.open(), "lib.rs", false, false, false, false).unwrap();
    assert!(plain.hunks[0].lines[1].spans.is_none());
    let b = insight::blame(&r.open(), "lib.rs", true).unwrap();
    let span = &b.spans.unwrap()[0][0];
    assert_eq!((span.cat, span.text.as_str()), (5, "fn"));
}
