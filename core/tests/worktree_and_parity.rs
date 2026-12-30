use git2::Repository;
use leviathan_core::{action::Action, diff::{self, HunkAction}, graph, ops, refs, status, worktree};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

// Discard and restore must see the same process-wide backup directory.
static BACKUP_DIR: Mutex<()> = Mutex::new(());

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

struct Repo {
    tmp: tempfile::TempDir,
    dir: PathBuf,
}

impl Repo {
    fn new() -> Repo {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("repo");
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "T"), ("user.email", "t@example.com"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] {
            git(&dir, &["config", k, v]);
        }
        Repo { tmp, dir }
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
}

#[test]
fn worktree_full_lifecycle_lock_prune_remove_and_checked_out_branch() {
    let r = Repo::new();
    let c1 = r.commit("a.txt", "hello\n", "initial");
    git(&r.dir, &["branch", "existing-br"]);

    // 1. Fresh repo lists only the main worktree.
    let mut repo = r.open();
    let list0 = worktree::list(&repo).unwrap();
    assert!(!list0.is_linked);
    let wts0 = &list0.worktrees;
    assert_eq!(wts0.len(), 1);
    assert!(wts0[0].is_main);
    assert!(wts0[0].is_current);
    assert_eq!(wts0[0].branch_short.as_deref(), Some("main"));

    // 2. Create worktree for a new branch.
    let wt_new = r.tmp.path().join("repo.worktrees/feat-new");
    let new_path = wt_new.to_str().unwrap();
    let added = worktree::add(&repo, new_path, Some("main"), Some("feat-new"), false, false).unwrap();
    assert!(Path::new(&added.path.unwrap()).is_dir());

    // 3. Create worktree for an existing branch.
    let wt_exist = r.tmp.path().join("repo.worktrees/existing-br");
    let existing_path = wt_exist.to_str().unwrap();
    worktree::add(&repo, existing_path, Some("existing-br"), None, false, false).unwrap();

    // 4. Attempting to create another worktree for a branch already checked out elsewhere fails cleanly.
    let wt_dup = r.tmp.path().join("repo.worktrees/dup");
    let err = worktree::add(&repo, wt_dup.to_str().unwrap(), Some("existing-br"), None, false, false).unwrap_err().0;
    assert!(err.contains("already checked out"), "unexpected error: {err}");

    // 5. Detached worktree from commit SHA.
    let wt_det = r.tmp.path().join("repo.worktrees/detached");
    worktree::add(&repo, wt_det.to_str().unwrap(), Some(&c1), None, true, false).unwrap();

    // 6. Refs & graph from main report worktree_path for branches checked out in linked worktrees.
    let local = refs::refs(&mut repo).unwrap().local;
    let feat_ref = local.iter().find(|b| b.name == "feat-new").unwrap();
    assert!(Path::new(feat_ref.worktree_path.as_ref().unwrap()).ends_with("feat-new"));
    let main_ref = local.iter().find(|b| b.name == "main").unwrap();
    assert!(main_ref.worktree_path.is_none());

    let graph = graph::graph(&mut repo, 50, &[], &[], None).unwrap();
    let first_refs = &graph.rows[0].refs;
    let graph_feat = first_refs.iter().find(|x| x.name == "feat-new").unwrap();
    assert!(Path::new(graph_feat.worktree_path.as_ref().unwrap()).ends_with("feat-new"));

    // 7. Opening the linked worktree reports is_worktree=true and common_git_dir pointing to main .git.
    let open_wt = ops::open_repo(new_path).unwrap();
    assert_eq!(open_wt.is_worktree, Some(true));
    assert!(Path::new(&open_wt.common_git_dir.unwrap()).ends_with(".git"));

    // From linked worktree's perspective, `main` is checked out in the main worktree.
    let refs_from_wt = refs::refs(&mut Repository::open(&wt_new).unwrap()).unwrap();
    let main_from_wt = refs_from_wt.local.iter().find(|b| b.name == "main").unwrap();
    assert!(Path::new(main_from_wt.worktree_path.as_ref().unwrap()).ends_with("repo"));

    // 8. Lock & unlock (refuses locking main).
    let main_path = &wts0[0].path;
    assert!(worktree::lock(&repo, main_path, None).is_err());
    worktree::lock(&repo, new_path, Some("WIP review")).unwrap();
    let list_locked = worktree::list(&repo).unwrap();
    let locked_entry = list_locked.worktrees.iter()
        .find(|w| w.branch_short.as_deref() == Some("feat-new")).unwrap();
    assert!(locked_entry.locked);
    assert_eq!(locked_entry.lock_reason.as_deref(), Some("WIP review"));

    // Normal remove fails while locked; force remove (double --force) removes locked worktree AND deletes branch!
    assert!(worktree::remove(&repo, new_path, false, false).is_err());
    worktree::remove(&repo, new_path, true, true).unwrap();
    assert!(!wt_new.exists());
    let refs_after = refs::refs(&mut repo).unwrap();
    assert!(refs_after.local.iter().all(|b| b.name != "feat-new"));

    // Lock then unlock, then normal remove succeeds without force.
    worktree::lock(&repo, existing_path, None).unwrap();
    worktree::unlock(&repo, existing_path).unwrap();
    worktree::remove(&repo, existing_path, false, false).unwrap();
    assert!(!wt_exist.exists());

    // Remove a clean linked worktree and delete its branch in one step.
    git(&r.dir, &["branch", "remove-and-delete"]);
    let wt_del = r.tmp.path().join("repo.worktrees/remove-and-delete");
    let del_path = wt_del.to_str().unwrap();
    worktree::add(&repo, del_path, Some("remove-and-delete"), None, false, false).unwrap();
    worktree::remove(&repo, del_path, false, true).unwrap();
    assert!(!wt_del.exists());
    let refs_deleted = refs::refs(&mut repo).unwrap();
    assert!(refs_deleted.local.iter().all(|b| b.name != "remove-and-delete"));
    assert!(refs_deleted.local.iter().any(|b| b.name == "existing-br"));

    // Refuses removing main worktree.
    assert!(worktree::remove(&repo, main_path, false, false).is_err());

    // 9. Prune stale worktree whose directory was manually deleted.
    fs::remove_dir_all(&wt_det).unwrap();
    let list_stale = worktree::list(&repo).unwrap();
    let stale_entry = list_stale.worktrees.iter().find(|w| w.detached).unwrap();
    assert!(stale_entry.prunable);
    worktree::prune(&repo, false).unwrap();
    let list_final = worktree::list(&repo).unwrap();
    assert_eq!(list_final.worktrees.len(), 1);
}

#[test]
fn line_level_staging_unstaging_discarding_and_undo() {
    let r = Repo::new();
    r.commit("f.txt", "one\ntwo\nthree\nfour\n", "base");

    // Modify working tree: remove "two" and add "TWO_A", "TWO_B"
    fs::write(r.dir.join("f.txt"), "one\nTWO_A\nTWO_B\nthree\nfour\n").unwrap();
    let diff = diff::workdir_diff(&r.open(), "f.txt", false, false, false, false).unwrap();
    let lines = &diff.hunks[0].lines;
    let idx_del = lines.iter().position(|l| l.origin == "-" && l.content == "two").unwrap();
    let idx_add_a = lines.iter().position(|l| l.origin == "+" && l.content == "TWO_A").unwrap();

    // Stage only the deletion of "two" and addition of "TWO_A" (leaving "TWO_B" unstaged).
    diff::apply_lines(&r.open(), "f.txt", 0, &[idx_del, idx_add_a], HunkAction::Stage).unwrap();
    let staged_content = git(&r.dir, &["show", ":f.txt"]);
    assert_eq!(staged_content, "one\nTWO_A\nthree\nfour");
    // Working tree still has TWO_B.
    assert!(fs::read_to_string(r.dir.join("f.txt")).unwrap().contains("TWO_B"));

    // Unstage only the addition of "TWO_A".
    let staged_diff = diff::workdir_diff(&r.open(), "f.txt", true, false, false, false).unwrap();
    let slines = &staged_diff.hunks[0].lines;
    let s_idx_a = slines.iter().position(|l| l.origin == "+" && l.content == "TWO_A").unwrap();
    diff::apply_lines(&r.open(), "f.txt", 0, &[s_idx_a], HunkAction::Unstage).unwrap();
    assert_eq!(git(&r.dir, &["show", ":f.txt"]), "one\nthree\nfour");

    // Discard only the unstaged "TWO_B" line, then undo via backup.restore.
    let unstaged_diff = diff::workdir_diff(&r.open(), "f.txt", false, false, false, false).unwrap();
    let ulines = &unstaged_diff.hunks[0].lines;
    let u_idx_b = ulines.iter().position(|l| l.origin == "+" && l.content == "TWO_B").unwrap();
    let _guard = BACKUP_DIR.lock().unwrap();
    std::env::set_var("LEVIATHAN_BACKUP_DIR", r.tmp.path().join("backups"));
    let disc = Action::LinesDiscard { file: "f.txt".into(), hunk: 0, lines: vec![u_idx_b as u64] }.run(r.path()).unwrap();
    let backup = disc.backup.unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("f.txt")).unwrap(), "one\nTWO_A\nthree\nfour\n");

    Action::BackupRestore { backup }.run(r.path()).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("f.txt")).unwrap(), "one\nTWO_A\nTWO_B\nthree\nfour\n");
}

#[test]
fn compare_revisions_ignore_whitespace_and_graph_filtering() {
    let r = Repo::new();
    let c1 = r.commit("code.txt", "fn main() {\n    println!(\"hi\");\n}\n", "init");

    // Create side branch with a unique commit.
    git(&r.dir, &["checkout", "-qb", "side"]);
    let c_side = r.commit("side.txt", "side\n", "side commit");

    // Back to main: whitespace-only change + new file.
    git(&r.dir, &["checkout", "-q", "main"]);
    let c2 = r.commit("code.txt", "fn main() {\n        println!(\"hi\");\n}\n", "indent change");

    // Compare c1..c2 without vs with ignore_whitespace.
    let cmp_norm = diff::compare_file_diff(&r.open(), &c1, &c2, "code.txt", false, false, false).unwrap();
    assert!(!cmp_norm.hunks.is_empty());
    let cmp_ws = diff::compare_file_diff(&r.open(), &c1, &c2, "code.txt", false, true, false).unwrap();
    assert!(cmp_ws.hunks.is_empty());

    let summary = diff::compare(&r.open(), &c1, &c_side, false).unwrap();
    let files = &summary.files;
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "side.txt");

    // Graph Solo & Hide filtering.
    let solo_main = graph::graph(&mut r.open(), 50, &["refs/heads/main".into()], &[], None).unwrap();
    let ids_solo: Vec<&str> = solo_main.rows.iter().map(|x| x.id.as_str()).collect();
    assert!(ids_solo.contains(&c2.as_str()));
    assert!(!ids_solo.contains(&c_side.as_str()));

    let hide_side = graph::graph(&mut r.open(), 50, &[], &["refs/heads/side".into()], None).unwrap();
    let ids_hide: Vec<&str> = hide_side.rows.iter().map(|x| x.id.as_str()).collect();
    assert!(ids_hide.contains(&c2.as_str()));
    assert!(!ids_hide.contains(&c_side.as_str()));
}

#[test]
fn commit_no_verify_merge_modes_no_commit_stash_branch_and_remote_url() {
    let r = Repo::new();
    r.commit("a.txt", "1\n", "init");

    // Pre-commit hook that rejects commits unless --no-verify is passed.
    git(&r.dir, &["config", "core.hooksPath", ".git/hooks"]);
    fs::create_dir_all(r.dir.join(".git/hooks")).unwrap();
    let hook = r.dir.join(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::write(r.dir.join("a.txt"), "2\n").unwrap();
    status::stage(&r.open(), &["a.txt".into()]).unwrap();
    assert!(ops::commit(&r.dir, "blocked", false, false, None).is_err());
    ops::commit(&r.dir, "bypassed", false, true, None).unwrap();
    fs::remove_file(&hook).unwrap();

    // Merge --no-ff forces a 2-parent merge commit even when fast-forwardable.
    git(&r.dir, &["checkout", "-qb", "feat"]);
    let feat_c = r.commit("feat.txt", "f\n", "feat commit");
    git(&r.dir, &["checkout", "-q", "main"]);
    ops::merge(&r.dir, "feat", "no-ff").unwrap();
    let detail = diff::commit_detail(&r.open(), &git(&r.dir, &["rev-parse", "HEAD"])).unwrap();
    assert_eq!(detail.parents.len(), 2);

    // Cherry-pick --no-commit stages without creating a commit.
    git(&r.dir, &["checkout", "-qb", "other", "HEAD~1"]);
    let head_before = git(&r.dir, &["rev-parse", "HEAD"]);
    ops::cherry_pick(&r.dir, &feat_c, true).unwrap();
    assert_eq!(git(&r.dir, &["rev-parse", "HEAD"]), head_before);
    let st = status::status(&r.open()).unwrap();
    assert_eq!(st.staged[0].path, "feat.txt");

    // Stash and create branch from stash.
    ops::stash_save(&r.dir, "my-stash", true).unwrap();
    ops::stash_branch(&r.dir, "from-stash", 0).unwrap();
    assert_eq!(git(&r.dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "from-stash");

    // Remote add & set_url.
    Action::RemoteAdd { name: "origin".into(), url: "https://example.com/a.git".into() }.run(r.path()).unwrap();
    ops::remote_set_url(&r.dir, "origin", "https://example.com/b.git").unwrap();
    let refs = refs::refs(&mut r.open()).unwrap();
    assert_eq!(refs.remotes[0].url.as_deref(), Some("https://example.com/b.git"));
}

#[test]
fn checkout_auto_stash_unstash_and_delete_both_and_patch_and_drop_and_pin() {
    let r = Repo::new();
    r.commit("shared.txt", "line1\na\nb\nc\nd\nline2\ne\nf\ng\nh\nline3\n", "base");

    // Branch A modifies line3; main modifies line1.
    git(&r.dir, &["checkout", "-qb", "branch-a"]);
    let ca = r.commit("shared.txt", "line1\na\nb\nc\nd\nline2\ne\nf\ng\nh\nline3-branch-a\n", "branch-a change");
    git(&r.dir, &["checkout", "-q", "main"]);
    r.commit("shared.txt", "line1-main\na\nb\nc\nd\nline2\ne\nf\ng\nh\nline3\n", "main change");

    // Dirty edit on line2 in shared.txt blocks plain checkout (file differs between branches),
    // but merges cleanly when auto-stashed and popped!
    fs::write(r.dir.join("shared.txt"), "line1-main\na\nb\nc\nd\nline2-dirty\ne\nf\ng\nh\nline3\n").unwrap();
    let co = ops::checkout(&r.open(), "branch-a", false, true).unwrap();
    assert_eq!(co.stashed, Some(true));
    assert_eq!(co.reapplied, Some(true));
    assert_eq!(git(&r.dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "branch-a");
    let content = fs::read_to_string(r.dir.join("shared.txt")).unwrap();
    assert!(content.contains("line2-dirty"));
    assert!(content.contains("line3-branch-a"));

    // Clean up dirty edit before testing conflict-on-reapply.
    git(&r.dir, &["checkout", "--", "shared.txt"]);
    // Conflicting edit on line1 vs main's line1-main: checkout succeeds and keeps stash safe!
    fs::write(r.dir.join("shared.txt"), "line1-CONFLICT\na\nb\nc\nd\nline2\ne\nf\ng\nh\nline3-branch-a\n").unwrap();
    let co2 = ops::checkout(&r.open(), "main", false, true).unwrap();
    assert_eq!(co2.stashed, Some(true));
    assert_eq!(co2.reapplied, Some(false));
    assert_eq!(git(&r.dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    // Reset workdir + clear kept stash.
    git(&r.dir, &["reset", "--hard", "HEAD"]);
    git(&r.dir, &["stash", "clear"]);

    // Pin branch-a to lane 0 in graph even while HEAD is main (keeping chronological date-order).
    let pinned = graph::graph(&mut r.open(), 50, &[], &[], Some("refs/heads/branch-a")).unwrap();
    let pinned_row = pinned.rows.iter().find(|row| row.id == ca).unwrap();
    assert_eq!(pinned_row.column, 0);

    // Patch create & apply.
    let patch_file = r.tmp.path().join("test.patch");
    git(&r.dir, &["checkout", "-qb", "patch-src"]);
    let cp = r.commit("patched.txt", "patched content\n", "add patched");
    ops::create_patch(&r.dir, &cp, patch_file.to_str().unwrap()).unwrap();
    assert!(patch_file.exists());
    git(&r.dir, &["checkout", "-q", "main"]);
    ops::apply_patch(&r.dir, patch_file.to_str().unwrap()).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("patched.txt")).unwrap(), "patched content\n");
    fs::remove_file(r.dir.join("patched.txt")).unwrap();

    // Drop commit on linear branch history.
    let c_drop = r.commit("dropme.txt", "bye\n", "to drop");
    r.commit("keepme.txt", "hi\n", "to keep");
    ops::drop_commit(&r.open(), &c_drop).unwrap();
    assert!(!r.dir.join("dropme.txt").exists());
    assert!(r.dir.join("keepme.txt").exists());

    // Delete both local and remote branch against a local bare remote.
    let bare = r.tmp.path().join("remote.git");
    git(r.tmp.path(), &["init", "-q", "--bare", bare.to_str().unwrap()]);
    Action::RemoteAdd { name: "origin".into(), url: bare.to_str().unwrap().into() }.run(r.path()).unwrap();
    git(&r.dir, &["push", "-q", "-u", "origin", "branch-a"]);
    ops::branch_delete_both(&r.dir, "branch-a", "origin", "origin/branch-a", true).unwrap();
    let refs = refs::refs(&mut r.open()).unwrap();
    assert!(refs.local.iter().all(|b| b.name != "branch-a"));
    assert!(refs.remote.iter().all(|b| b.name != "origin/branch-a"));
}

#[test]
fn push_rejected_and_force_push_modes() {
    let r = Repo::new();
    let bare = r.tmp.path().join("origin.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    Action::RemoteAdd { name: "origin".into(), url: bare.to_str().unwrap().into() }.run(r.path()).unwrap();

    r.commit("a.txt", "v1\n", "c1");
    ops::push(&r.open(), false, false).unwrap();

    // Amend locally so local and remote diverge (non-fast-forward).
    fs::write(r.dir.join("a.txt"), "v1-amended\n").unwrap();
    git(&r.dir, &["add", "-A"]);
    git(&r.dir, &["commit", "-q", "--amend", "-m", "c1 amended"]);

    let err = ops::push(&r.open(), false, false).unwrap_err().0.to_lowercase();
    assert!(
        err.contains("non-fast-forward") || err.contains("rejected"),
        "expected rejected push error, got: {err}"
    );

    // Force push with lease succeeds when remote hasn't moved since fetch.
    ops::push(&r.open(), true, false).unwrap();

    // Simulate another clone pushing to remote so --force-with-lease is stale.
    let other = r.tmp.path().join("other");
    let cloned = ops::clone(bare.to_str().unwrap(), other.to_str().unwrap()).unwrap();
    assert!(Path::new(&cloned.path).ends_with("other"));
    for (k, v) in [("user.name", "O"), ("user.email", "o@example.com"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] {
        git(&other, &["config", k, v]);
    }
    fs::write(other.join("b.txt"), "from other\n").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-qm", "other commit"]);
    git(&other, &["push", "-q", "origin", "main"]);

    r.commit("c.txt", "local diverge\n", "local diverge");
    let stale_err = ops::push(&r.open(), true, false).unwrap_err().0.to_lowercase();
    assert!(
        stale_err.contains("stale info") || stale_err.contains("rejected"),
        "expected stale lease error, got: {stale_err}"
    );

    // Unconditional force push (skip_lease) succeeds.
    ops::push(&r.open(), true, true).unwrap();
}

#[test]
fn graph_ranks_worktree_branches_ahead_of_plain_local_branches() {
    let r = Repo::new();
    let c1 = r.commit("a.txt", "base\n", "base");
    git(&r.dir, &["branch", "aaa-plain"]);
    git(&r.dir, &["branch", "zzz-in-wt"]);
    let wt = r.tmp.path().join("wt-zzz");
    worktree::add(&r.open(), wt.to_str().unwrap(), Some("zzz-in-wt"), None, false, false).unwrap();
    // Move main forward so aaa-plain and zzz-in-wt share c1 without main being HEAD there.
    r.commit("b.txt", "next\n", "next");

    let graph = graph::graph(&mut r.open(), 20, &[], &[], None).unwrap();
    let c1_row = graph.rows.iter().find(|row| row.id == c1).unwrap();
    let refs = &c1_row.refs;
    assert_eq!(refs[0].name, "zzz-in-wt");
    assert!(refs[0].worktree_path.is_some());
    assert_eq!(refs[1].name, "aaa-plain");
}

#[test]
fn graph_places_stashes_in_chronological_order_with_dashed_edges() {
    let r = Repo::new();
    let c1 = r.commit("a.txt", "base\n", "base commit");
    // Create a stash on main (c1) with untracked file too so W has 3 git parents.
    fs::write(r.dir.join("a.txt"), "wip edit\n").unwrap();
    fs::write(r.dir.join("untracked.txt"), "new\n").unwrap();
    ops::stash_save(&r.dir, "WIP on main", true).unwrap();

    let graph = graph::graph(&mut r.open(), 50, &[], &[], None).unwrap();
    let rows = &graph.rows;
    // Only the stash row + base commit (no internal index/untracked helper commits!).
    assert_eq!(rows.len(), 2, "expected 2 rows (stash + base), got: {}", rows.len());
    assert_eq!(rows[0].stash_index, Some(0));
    assert_eq!(rows[0].column, 0);
    assert_eq!(rows[0].color, rows[1].color);
    assert_eq!(rows[0].parents.len(), 1);
    assert_eq!(rows[0].parents[0], c1);
    assert!(rows[0].bottom[0].dashed);
    assert_eq!(rows[1].id, c1);
    assert!(rows[1].top[0].dashed);
}

#[test]
fn discard_all_resets_staged_unstaged_and_untracked_with_backup() {
    let r = Repo::new();
    r.commit("tracked.txt", "original\n", "init");

    // Mix of staged edit, staged new file, unstaged edit, and untracked file.
    fs::write(r.dir.join("tracked.txt"), "staged edit\n").unwrap();
    fs::write(r.dir.join("staged_new.txt"), "brand new\n").unwrap();
    git(&r.dir, &["add", "tracked.txt", "staged_new.txt"]);
    fs::write(r.dir.join("tracked.txt"), "unstaged edit on top\n").unwrap();
    fs::write(r.dir.join("untracked.txt"), "temp\n").unwrap();

    let _guard = BACKUP_DIR.lock().unwrap();
    std::env::set_var("LEVIATHAN_BACKUP_DIR", r.tmp.path().join("backups"));
    let res = Action::DiscardAll.run(r.path()).unwrap();
    let backup = res.backup.unwrap();

    let st = status::status(&r.open()).unwrap();
    assert!(st.staged.is_empty());
    assert!(st.unstaged.is_empty());
    assert_eq!(fs::read_to_string(r.dir.join("tracked.txt")).unwrap(), "original\n");
    assert!(!r.dir.join("staged_new.txt").exists());
    assert!(!r.dir.join("untracked.txt").exists());

    // Undo restores the backed-up working-tree files.
    Action::BackupRestore { backup }.run(r.path()).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("tracked.txt")).unwrap(), "unstaged edit on top\n");
    assert!(r.dir.join("staged_new.txt").exists());
    assert!(r.dir.join("untracked.txt").exists());
}

#[test]
fn tag_sorting_and_remote_tag_detection_and_deletion() {
    let r = Repo::new();
    let bare = r.tmp.path().join("origin.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    Action::RemoteAdd { name: "origin".into(), url: bare.to_str().unwrap().into() }.run(r.path()).unwrap();

    let c1 = r.commit("a.txt", "v1\n", "c1");
    for name in ["2.8.0", "sonarqube", "2.29.0", "klaas", "2.32.0-alpha.1", "2.32.0-alpha.7", "2.9.0", "nats"] {
        ops::tag_create(&r.dir, name, &c1, None).unwrap();
    }
    let refs = refs::refs(&mut r.open()).unwrap();
    let names: Vec<&str> = refs.tags.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["klaas", "nats", "sonarqube", "2.32.0-alpha.7", "2.32.0-alpha.1", "2.29.0", "2.9.0", "2.8.0"]
    );

    // Local-only tag is not on origin.
    let none = ops::tag_remotes(&r.open(), "2.29.0").unwrap();
    assert!(none.remotes.is_empty());

    // Push tag to origin, detect it via tag.remotes, then delete only from remote (local remains!).
    Action::TagPush { name: "2.29.0".into(), remote: "origin".into() }.run(r.path()).unwrap();
    let found = ops::tag_remotes(&r.open(), "2.29.0").unwrap();
    assert_eq!(found.remotes, ["origin"]);

    ops::tag_delete_remote(&r.dir, "2.29.0", "origin").unwrap();
    let after_remote = ops::tag_remotes(&r.open(), "2.29.0").unwrap();
    assert!(after_remote.remotes.is_empty());
    let refs_after = refs::refs(&mut r.open()).unwrap();
    assert!(refs_after.tags.iter().any(|t| t.name == "2.29.0"));
}

#[test]
fn tag_delete_from_two_remotes_leaves_the_local_tag() {
    let r = Repo::new();
    let origin = r.tmp.path().join("origin.git");
    let backup = r.tmp.path().join("backup.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", origin.to_str().unwrap()]);
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", backup.to_str().unwrap()]);
    Action::RemoteAdd { name: "origin".into(), url: origin.to_str().unwrap().into() }.run(r.path()).unwrap();
    Action::RemoteAdd { name: "backup".into(), url: backup.to_str().unwrap().into() }.run(r.path()).unwrap();
    let c1 = r.commit("a.txt", "v1\n", "c1");
    ops::tag_create(&r.dir, "v1", &c1, None).unwrap();
    Action::TagPush { name: "v1".into(), remote: "origin".into() }.run(r.path()).unwrap();
    Action::TagPush { name: "v1".into(), remote: "backup".into() }.run(r.path()).unwrap();
    let found = ops::tag_remotes(&r.open(), "v1").unwrap();
    assert_eq!(found.remotes, ["backup", "origin"]);

    Action::TagDeleteRemote { name: "v1".into(), remote: "origin".into() }.run(r.path()).unwrap();
    Action::TagDeleteRemote { name: "v1".into(), remote: "backup".into() }.run(r.path()).unwrap();
    let after = ops::tag_remotes(&r.open(), "v1").unwrap();
    assert!(after.remotes.is_empty());
    let refs_after = refs::refs(&mut r.open()).unwrap();
    assert!(refs_after.tags.iter().any(|t| t.name == "v1"));
}

#[test]
fn tag_delete_from_all_remotes_keeps_the_local_tag() {
    let r = Repo::new();
    let origin = r.tmp.path().join("origin.git");
    let backup = r.tmp.path().join("backup.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", origin.to_str().unwrap()]);
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", backup.to_str().unwrap()]);
    Action::RemoteAdd { name: "origin".into(), url: origin.to_str().unwrap().into() }.run(r.path()).unwrap();
    Action::RemoteAdd { name: "backup".into(), url: backup.to_str().unwrap().into() }.run(r.path()).unwrap();

    let c1 = r.commit("a.txt", "v1\n", "c1");
    ops::tag_create(&r.dir, "v1.0.0", &c1, None).unwrap();
    Action::TagPush { name: "v1.0.0".into(), remote: "origin".into() }.run(r.path()).unwrap();
    Action::TagPush { name: "v1.0.0".into(), remote: "backup".into() }.run(r.path()).unwrap();
    let mut found = ops::tag_remotes(&r.open(), "v1.0.0").unwrap().remotes;
    found.sort();
    assert_eq!(found, ["backup", "origin"]);

    assert!(Action::TagDeleteRemotes { name: "v1.0.0".into(), remotes: vec![] }.run(r.path()).is_err());

    Action::TagDeleteRemotes {
        name: "v1.0.0".into(),
        remotes: vec!["origin".into(), "backup".into()],
    }.run(r.path()).unwrap();
    let after = ops::tag_remotes(&r.open(), "v1.0.0").unwrap();
    assert!(after.remotes.is_empty());
    let refs_after = refs::refs(&mut r.open()).unwrap();
    assert!(refs_after.tags.iter().any(|t| t.name == "v1.0.0"));
}

#[test]
fn settings_init_branch_fetch_prune_graph_show_all_and_delete_orig() {
    let tmp = tempfile::tempdir().unwrap();
    let custom_repo = tmp.path().join("custom");
    ops::init_repo(custom_repo.to_str().unwrap(), Some("trunk")).unwrap();
    let head_ref = git(&custom_repo, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!(head_ref, "trunk");

    // Test graph limit=0 (Show All Commits) vs limited.
    let r = Repo::new();
    for i in 0..4 {
        r.commit("f.txt", &format!("v{i}\n"), &format!("c{i}"));
    }
    let limited = graph::graph(&mut r.open(), 2, &[], &[], None).unwrap();
    assert_eq!(limited.rows.len(), 2);
    assert!(limited.has_more);
    let all = graph::graph(&mut r.open(), 0, &[], &[], None).unwrap();
    assert_eq!(all.rows.len(), 4);
    assert!(!all.has_more);

    // Test fetch with prune=false keeps deleted remote branch, prune=true removes it.
    let bare = r.tmp.path().join("origin.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    Action::RemoteAdd { name: "origin".into(), url: bare.to_str().unwrap().into() }.run(r.path()).unwrap();
    git(&r.dir, &["push", "-q", "origin", "main"]);
    git(&r.dir, &["branch", "temp-br"]);
    git(&r.dir, &["push", "-q", "origin", "temp-br"]);
    git(&r.dir, &["fetch", "-q", "origin"]);
    // Delete temp-br directly on the bare remote.
    git(&bare, &["branch", "-D", "temp-br"]);
    ops::fetch(&r.dir, None, false).unwrap();
    let refs_no_prune = refs::refs(&mut r.open()).unwrap();
    assert!(refs_no_prune.remote.iter().any(|b| b.name == "origin/temp-br"));
    ops::fetch(&r.dir, None, true).unwrap();
    let refs_pruned = refs::refs(&mut r.open()).unwrap();
    assert!(refs_pruned.remote.iter().all(|b| b.name != "origin/temp-br"));

    // Test delete_orig cleans up untracked .orig files after merge.
    git(&r.dir, &["checkout", "-qb", "side"]);
    r.commit("side.txt", "side\n", "side commit");
    git(&r.dir, &["checkout", "-q", "main"]);
    fs::write(r.dir.join("side.txt.orig"), "backup\n").unwrap();
    Action::Merge { target: "side".into(), mode: "no-ff".into(), delete_orig: true }.run(r.path()).unwrap();
    assert!(!r.dir.join("side.txt.orig").exists());
}

#[test]
fn set_upstream_and_reset_modes() {
    let r = Repo::new();
    let first = r.commit("note.txt", "one\n", "first");
    r.commit("note.txt", "two\n", "second");
    let bare = r.tmp.path().join("origin.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    Action::RemoteAdd { name: "origin".into(), url: bare.to_str().unwrap().into() }.run(r.path()).unwrap();
    git(&r.dir, &["push", "-q", "origin", "main"]);
    Action::BranchUpstream { name: "main".into(), upstream: "origin/main".into() }.run(r.path()).unwrap();
    assert_eq!(git(&r.dir, &["rev-parse", "--abbrev-ref", "main@{upstream}"]), "origin/main");

    fs::write(r.dir.join("note.txt"), "dirty\n").unwrap();
    git(&r.dir, &["add", "note.txt"]);
    Action::Reset { target: first.clone(), mode: "soft".into() }.run(r.path()).unwrap();
    assert_eq!(git(&r.dir, &["rev-parse", "HEAD"]), first);
    assert_eq!(git(&r.dir, &["diff", "--cached", "--name-only"]), "note.txt");

    Action::Reset { target: first.clone(), mode: "mixed".into() }.run(r.path()).unwrap();
    assert_eq!(git(&r.dir, &["diff", "--cached", "--name-only"]), "");
    assert_eq!(fs::read_to_string(r.dir.join("note.txt")).unwrap(), "dirty\n");

    Action::Reset { target: first.clone(), mode: "hard".into() }.run(r.path()).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("note.txt")).unwrap(), "one\n");
    assert_eq!(git(&r.dir, &["status", "--porcelain"]), "");
}
