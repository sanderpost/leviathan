use leviathan_core::dispatch;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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
        for (k, v) in [("user.name", "T"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
            git(&dir, &["config", k, v]);
        }
        std::env::set_var("LEVIATHAN_BACKUP_DIR", tmp.path().join("backups"));
        Repo { tmp, dir }
    }
    fn call(&self, method: &str, mut p: Value) -> Value {
        p["path"] = json!(self.dir.to_str().unwrap());
        dispatch(method, &p).unwrap_or_else(|e| panic!("{method}: {}", e.0))
    }
    fn call_at(&self, dir: &Path, method: &str, mut p: Value) -> Value {
        p["path"] = json!(dir.to_str().unwrap());
        dispatch(method, &p).unwrap_or_else(|e| panic!("{method}: {}", e.0))
    }
    fn try_call(&self, method: &str, mut p: Value) -> Result<Value, String> {
        p["path"] = json!(self.dir.to_str().unwrap());
        dispatch(method, &p).map_err(|e| e.0)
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
    let list0 = r.call("worktree.list", json!({}));
    assert_eq!(list0["is_linked"], false);
    let wts0 = list0["worktrees"].as_array().unwrap();
    assert_eq!(wts0.len(), 1);
    assert_eq!(wts0[0]["is_main"], true);
    assert_eq!(wts0[0]["is_current"], true);
    assert_eq!(wts0[0]["branch_short"], "main");

    // 2. Create worktree for a new branch.
    let wt_new = r.tmp.path().join("repo.worktrees/feat-new");
    let added = r.call("worktree.add", json!({
        "dest": wt_new.to_str().unwrap(),
        "new_branch": "feat-new",
        "target": "main",
    }));
    assert!(Path::new(added["path"].as_str().unwrap()).is_dir());

    // 3. Create worktree for an existing branch.
    let wt_exist = r.tmp.path().join("repo.worktrees/existing-br");
    r.call("worktree.add", json!({
        "dest": wt_exist.to_str().unwrap(),
        "target": "existing-br",
    }));

    // 4. Attempting to create another worktree for a branch already checked out elsewhere fails cleanly.
    let wt_dup = r.tmp.path().join("repo.worktrees/dup");
    let err = r.try_call("worktree.add", json!({
        "dest": wt_dup.to_str().unwrap(),
        "target": "existing-br",
    })).unwrap_err();
    assert!(err.contains("already checked out"), "unexpected error: {err}");

    // 5. Detached worktree from commit SHA.
    let wt_det = r.tmp.path().join("repo.worktrees/detached");
    r.call("worktree.add", json!({
        "dest": wt_det.to_str().unwrap(),
        "target": c1,
        "detach": true,
    }));

    // 6. Refs & graph from main report worktree_path for branches checked out in linked worktrees.
    let refs = r.call("refs", json!({}));
    let local = refs["local"].as_array().unwrap();
    let feat_ref = local.iter().find(|b| b["name"] == "feat-new").unwrap();
    assert!(feat_ref["worktree_path"].as_str().unwrap().ends_with("feat-new"));
    let main_ref = local.iter().find(|b| b["name"] == "main").unwrap();
    assert!(main_ref["worktree_path"].is_null());

    let graph = r.call("graph", json!({ "limit": 50 }));
    let first_refs = graph["rows"][0]["refs"].as_array().unwrap();
    let graph_feat = first_refs.iter().find(|x| x["name"] == "feat-new").unwrap();
    assert!(graph_feat["worktree_path"].as_str().unwrap().ends_with("feat-new"));

    // 7. Opening the linked worktree reports is_worktree=true and common_git_dir pointing to main .git.
    let open_wt = dispatch("repo.open", &json!({ "path": wt_new.to_str().unwrap() })).unwrap();
    assert_eq!(open_wt["is_worktree"], true);
    assert!(open_wt["common_git_dir"].as_str().unwrap().ends_with("/.git"));

    // From linked worktree's perspective, `main` is checked out in the main worktree.
    let refs_from_wt = r.call_at(&wt_new, "refs", json!({}));
    let main_from_wt = refs_from_wt["local"].as_array().unwrap().iter().find(|b| b["name"] == "main").unwrap();
    assert!(main_from_wt["worktree_path"].as_str().unwrap().ends_with("/repo"));

    // 8. Lock & unlock (refuses locking main).
    let main_path = wts0[0]["path"].as_str().unwrap();
    assert!(r.try_call("worktree.lock", json!({ "target": main_path })).is_err());
    r.call("worktree.lock", json!({ "target": wt_new.to_str().unwrap(), "reason": "WIP review" }));
    let list_locked = r.call("worktree.list", json!({}));
    let locked_entry = list_locked["worktrees"].as_array().unwrap().iter()
        .find(|w| w["branch_short"] == "feat-new").unwrap();
    assert_eq!(locked_entry["locked"], true);
    assert_eq!(locked_entry["lock_reason"], "WIP review");

    // Normal remove fails while locked; force remove (double --force) removes locked worktree AND deletes branch!
    assert!(r.try_call("worktree.remove", json!({ "target": wt_new.to_str().unwrap() })).is_err());
    r.call("worktree.remove", json!({
        "target": wt_new.to_str().unwrap(),
        "force": true,
        "delete_branch": true,
    }));
    assert!(!wt_new.exists());
    let refs_after = r.call("refs", json!({}));
    assert!(refs_after["local"].as_array().unwrap().iter().all(|b| b["name"] != "feat-new"));

    // Lock then unlock, then normal remove succeeds without force.
    r.call("worktree.lock", json!({ "target": wt_exist.to_str().unwrap() }));
    r.call("worktree.unlock", json!({ "target": wt_exist.to_str().unwrap() }));
    r.call("worktree.remove", json!({ "target": wt_exist.to_str().unwrap() }));
    assert!(!wt_exist.exists());

    // Refuses removing main worktree.
    assert!(r.try_call("worktree.remove", json!({ "target": main_path })).is_err());

    // 9. Prune stale worktree whose directory was manually deleted.
    fs::remove_dir_all(&wt_det).unwrap();
    let list_stale = r.call("worktree.list", json!({}));
    let stale_entry = list_stale["worktrees"].as_array().unwrap().iter()
        .find(|w| w["detached"] == true).unwrap();
    assert_eq!(stale_entry["prunable"], true);
    r.call("worktree.prune", json!({}));
    let list_final = r.call("worktree.list", json!({}));
    assert_eq!(list_final["worktrees"].as_array().unwrap().len(), 1);
}

#[test]
fn line_level_staging_unstaging_discarding_and_undo() {
    let r = Repo::new();
    r.commit("f.txt", "one\ntwo\nthree\nfour\n", "base");

    // Modify working tree: remove "two" and add "TWO_A", "TWO_B"
    fs::write(r.dir.join("f.txt"), "one\nTWO_A\nTWO_B\nthree\nfour\n").unwrap();
    let diff = r.call("diff.workdir", json!({ "file": "f.txt", "staged": false, "highlight": false }));
    let lines = diff["hunks"][0]["lines"].as_array().unwrap();
    let idx_del = lines.iter().position(|l| l["origin"] == "-" && l["content"] == "two").unwrap();
    let idx_add_a = lines.iter().position(|l| l["origin"] == "+" && l["content"] == "TWO_A").unwrap();

    // Stage only the deletion of "two" and addition of "TWO_A" (leaving "TWO_B" unstaged).
    r.call("lines.stage", json!({ "file": "f.txt", "hunk": 0, "lines": [idx_del, idx_add_a] }));
    let staged_content = git(&r.dir, &["show", ":f.txt"]);
    assert_eq!(staged_content, "one\nTWO_A\nthree\nfour");
    // Working tree still has TWO_B.
    assert!(fs::read_to_string(r.dir.join("f.txt")).unwrap().contains("TWO_B"));

    // Unstage only the addition of "TWO_A".
    let staged_diff = r.call("diff.workdir", json!({ "file": "f.txt", "staged": true, "highlight": false }));
    let slines = staged_diff["hunks"][0]["lines"].as_array().unwrap();
    let s_idx_a = slines.iter().position(|l| l["origin"] == "+" && l["content"] == "TWO_A").unwrap();
    r.call("lines.unstage", json!({ "file": "f.txt", "hunk": 0, "lines": [s_idx_a] }));
    assert_eq!(git(&r.dir, &["show", ":f.txt"]), "one\nthree\nfour");

    // Discard only the unstaged "TWO_B" line, then undo via backup.restore.
    let unstaged_diff = r.call("diff.workdir", json!({ "file": "f.txt", "staged": false, "highlight": false }));
    let ulines = unstaged_diff["hunks"][0]["lines"].as_array().unwrap();
    let u_idx_b = ulines.iter().position(|l| l["origin"] == "+" && l["content"] == "TWO_B").unwrap();
    let disc = r.call("lines.discard", json!({ "file": "f.txt", "hunk": 0, "lines": [u_idx_b] }));
    let backup = disc["backup"].as_str().unwrap();
    assert_eq!(fs::read_to_string(r.dir.join("f.txt")).unwrap(), "one\nTWO_A\nthree\nfour\n");

    r.call("backup.restore", json!({ "backup": backup }));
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
    let cmp_norm = r.call("diff.compare", json!({ "from": c1, "to": c2, "file": "code.txt", "highlight": false, "ignore_whitespace": false }));
    assert!(!cmp_norm["hunks"].as_array().unwrap().is_empty());
    let cmp_ws = r.call("diff.compare", json!({ "from": c1, "to": c2, "file": "code.txt", "highlight": false, "ignore_whitespace": true }));
    assert!(cmp_ws["hunks"].as_array().unwrap().is_empty());

    let summary = r.call("compare", json!({ "from": c1, "to": c_side }));
    let files = summary["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0]["path"], "side.txt");

    // Graph Solo & Hide filtering.
    let solo_main = r.call("graph", json!({ "limit": 50, "include_refs": ["refs/heads/main"] }));
    let ids_solo: Vec<&str> = solo_main["rows"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert!(ids_solo.contains(&c2.as_str()));
    assert!(!ids_solo.contains(&c_side.as_str()));

    let hide_side = r.call("graph", json!({ "limit": 50, "exclude_refs": ["refs/heads/side"] }));
    let ids_hide: Vec<&str> = hide_side["rows"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert!(ids_hide.contains(&c2.as_str()));
    assert!(!ids_hide.contains(&c_side.as_str()));
}

#[test]
fn commit_no_verify_merge_modes_no_commit_stash_branch_and_remote_url() {
    let r = Repo::new();
    r.commit("a.txt", "1\n", "init");

    // Pre-commit hook that rejects commits unless --no-verify is passed.
    let hook = r.dir.join(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::write(r.dir.join("a.txt"), "2\n").unwrap();
    r.call("stage", json!({ "files": ["a.txt"] }));
    assert!(r.try_call("commit", json!({ "message": "blocked" })).is_err());
    r.call("commit", json!({ "message": "bypassed", "no_verify": true }));
    fs::remove_file(&hook).unwrap();

    // Merge --no-ff forces a 2-parent merge commit even when fast-forwardable.
    git(&r.dir, &["checkout", "-qb", "feat"]);
    let feat_c = r.commit("feat.txt", "f\n", "feat commit");
    git(&r.dir, &["checkout", "-q", "main"]);
    r.call("merge", json!({ "target": "feat", "mode": "no-ff" }));
    let detail = r.call("commit.detail", json!({ "id": git(&r.dir, &["rev-parse", "HEAD"]) }));
    assert_eq!(detail["parents"].as_array().unwrap().len(), 2);

    // Cherry-pick --no-commit stages without creating a commit.
    git(&r.dir, &["checkout", "-qb", "other", "HEAD~1"]);
    let head_before = git(&r.dir, &["rev-parse", "HEAD"]);
    r.call("cherry_pick", json!({ "id": feat_c, "no_commit": true }));
    assert_eq!(git(&r.dir, &["rev-parse", "HEAD"]), head_before);
    let st = r.call("status", json!({}));
    assert_eq!(st["staged"].as_array().unwrap()[0]["path"], "feat.txt");

    // Stash and create branch from stash.
    r.call("stash.save", json!({ "message": "my-stash", "untracked": true }));
    r.call("stash.branch", json!({ "name": "from-stash", "index": 0 }));
    assert_eq!(git(&r.dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "from-stash");

    // Remote add & set_url.
    r.call("remote.add", json!({ "name": "origin", "url": "https://example.com/a.git" }));
    r.call("remote.set_url", json!({ "name": "origin", "url": "https://example.com/b.git" }));
    let refs = r.call("refs", json!({}));
    assert_eq!(refs["remotes"][0]["url"], "https://example.com/b.git");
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
    let co = r.call("checkout", json!({ "target": "branch-a", "remote": false }));
    assert_eq!(co["stashed"], true);
    assert_eq!(co["reapplied"], true);
    assert_eq!(git(&r.dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "branch-a");
    let content = fs::read_to_string(r.dir.join("shared.txt")).unwrap();
    assert!(content.contains("line2-dirty"));
    assert!(content.contains("line3-branch-a"));

    // Clean up dirty edit before testing conflict-on-reapply.
    git(&r.dir, &["checkout", "--", "shared.txt"]);
    // Conflicting edit on line1 vs main's line1-main: checkout succeeds and keeps stash safe!
    fs::write(r.dir.join("shared.txt"), "line1-CONFLICT\na\nb\nc\nd\nline2\ne\nf\ng\nh\nline3-branch-a\n").unwrap();
    let co2 = r.call("checkout", json!({ "target": "main", "remote": false }));
    assert_eq!(co2["stashed"], true);
    assert_eq!(co2["reapplied"], false);
    assert_eq!(git(&r.dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    // Reset workdir + clear kept stash.
    git(&r.dir, &["reset", "--hard", "HEAD"]);
    git(&r.dir, &["stash", "clear"]);

    // Pin branch-a to lane 0 in graph even while HEAD is main (keeping chronological date-order).
    let pinned = r.call("graph", json!({ "limit": 50, "pin_ref": "refs/heads/branch-a" }));
    let pinned_row = pinned["rows"].as_array().unwrap().iter().find(|row| row["id"] == ca).unwrap();
    assert_eq!(pinned_row["column"], 0);

    // Patch create & apply.
    let patch_file = r.tmp.path().join("test.patch");
    git(&r.dir, &["checkout", "-qb", "patch-src"]);
    let cp = r.commit("patched.txt", "patched content\n", "add patched");
    r.call("patch.create", json!({ "id": cp, "dest": patch_file.to_str().unwrap() }));
    assert!(patch_file.exists());
    git(&r.dir, &["checkout", "-q", "main"]);
    r.call("patch.apply", json!({ "file": patch_file.to_str().unwrap() }));
    assert_eq!(fs::read_to_string(r.dir.join("patched.txt")).unwrap(), "patched content\n");
    fs::remove_file(r.dir.join("patched.txt")).unwrap();

    // Drop commit on linear branch history.
    let c_drop = r.commit("dropme.txt", "bye\n", "to drop");
    r.commit("keepme.txt", "hi\n", "to keep");
    r.call("commit.drop", json!({ "id": c_drop }));
    assert!(!r.dir.join("dropme.txt").exists());
    assert!(r.dir.join("keepme.txt").exists());

    // Delete both local and remote branch against a local bare remote.
    let bare = r.tmp.path().join("remote.git");
    git(r.tmp.path(), &["init", "-q", "--bare", bare.to_str().unwrap()]);
    r.call("remote.add", json!({ "name": "origin", "url": bare.to_str().unwrap() }));
    git(&r.dir, &["push", "-q", "-u", "origin", "branch-a"]);
    r.call("branch.delete_both", json!({
        "local": "branch-a",
        "remote": "origin",
        "remote_branch": "origin/branch-a",
        "force": true,
    }));
    let refs = r.call("refs", json!({}));
    assert!(refs["local"].as_array().unwrap().iter().all(|b| b["name"] != "branch-a"));
    assert!(refs["remote"].as_array().unwrap().iter().all(|b| b["name"] != "origin/branch-a"));
}

#[test]
fn push_rejected_and_force_push_modes() {
    let r = Repo::new();
    let bare = r.tmp.path().join("origin.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    r.call("remote.add", json!({ "name": "origin", "url": bare.to_str().unwrap() }));

    r.commit("a.txt", "v1\n", "c1");
    r.call("push", json!({}));

    // Amend locally so local and remote diverge (non-fast-forward).
    fs::write(r.dir.join("a.txt"), "v1-amended\n").unwrap();
    git(&r.dir, &["add", "-A"]);
    git(&r.dir, &["commit", "-q", "--amend", "-m", "c1 amended"]);

    let err = r.try_call("push", json!({})).unwrap_err().to_lowercase();
    assert!(
        err.contains("non-fast-forward") || err.contains("rejected"),
        "expected rejected push error, got: {err}"
    );

    // Force push with lease succeeds when remote hasn't moved since fetch.
    r.call("push", json!({ "force": true }));

    // Simulate another clone pushing to remote so --force-with-lease is stale.
    let other = r.tmp.path().join("other");
    git(r.tmp.path(), &["clone", "-q", bare.to_str().unwrap(), other.to_str().unwrap()]);
    for (k, v) in [("user.name", "O"), ("user.email", "o@example.com"), ("commit.gpgsign", "false")] {
        git(&other, &["config", k, v]);
    }
    fs::write(other.join("b.txt"), "from other\n").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-qm", "other commit"]);
    git(&other, &["push", "-q", "origin", "main"]);

    r.commit("c.txt", "local diverge\n", "local diverge");
    let stale_err = r.try_call("push", json!({ "force": true })).unwrap_err().to_lowercase();
    assert!(
        stale_err.contains("stale info") || stale_err.contains("rejected"),
        "expected stale lease error, got: {stale_err}"
    );

    // Unconditional force push (skip_lease) succeeds.
    r.call("push", json!({ "force": true, "skip_lease": true }));
}

#[test]
fn graph_ranks_worktree_branches_ahead_of_plain_local_branches() {
    let r = Repo::new();
    let c1 = r.commit("a.txt", "base\n", "base");
    git(&r.dir, &["branch", "aaa-plain"]);
    git(&r.dir, &["branch", "zzz-in-wt"]);
    let wt = r.tmp.path().join("wt-zzz");
    r.call("worktree.add", json!({ "dest": wt.to_str().unwrap(), "target": "zzz-in-wt" }));
    // Move main forward so aaa-plain and zzz-in-wt share c1 without main being HEAD there.
    r.commit("b.txt", "next\n", "next");

    let graph = r.call("graph", json!({ "limit": 20 }));
    let c1_row = graph["rows"].as_array().unwrap().iter().find(|row| row["id"] == c1).unwrap();
    let refs = c1_row["refs"].as_array().unwrap();
    assert_eq!(refs[0]["name"], "zzz-in-wt");
    assert!(refs[0]["worktree_path"].as_str().is_some());
    assert_eq!(refs[1]["name"], "aaa-plain");
}

#[test]
fn graph_places_stashes_in_chronological_order_with_dashed_edges() {
    let r = Repo::new();
    let c1 = r.commit("a.txt", "base\n", "base commit");
    // Create a stash on main (c1) with untracked file too so W has 3 git parents.
    fs::write(r.dir.join("a.txt"), "wip edit\n").unwrap();
    fs::write(r.dir.join("untracked.txt"), "new\n").unwrap();
    r.call("stash.save", json!({ "message": "WIP on main", "untracked": true }));

    let graph = r.call("graph", json!({ "limit": 50 }));
    let rows = graph["rows"].as_array().unwrap();
    // Only the stash row + base commit (no internal index/untracked helper commits!).
    assert_eq!(rows.len(), 2, "expected 2 rows (stash + base), got: {}", rows.len());
    assert_eq!(rows[0]["stash_index"], 0);
    assert_eq!(rows[0]["column"], 0);
    assert_eq!(rows[0]["color"], rows[1]["color"]);
    assert_eq!(rows[0]["parents"].as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["parents"][0], c1);
    assert_eq!(rows[0]["bottom"][0]["dashed"], true);
    assert_eq!(rows[1]["id"], c1);
    assert_eq!(rows[1]["top"][0]["dashed"], true);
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

    let res = r.call("discard.all", json!({}));
    let backup = res["backup"].as_str().unwrap();

    let st = r.call("status", json!({}));
    assert!(st["staged"].as_array().unwrap().is_empty());
    assert!(st["unstaged"].as_array().unwrap().is_empty());
    assert_eq!(fs::read_to_string(r.dir.join("tracked.txt")).unwrap(), "original\n");
    assert!(!r.dir.join("staged_new.txt").exists());
    assert!(!r.dir.join("untracked.txt").exists());

    // Undo restores the backed-up working-tree files.
    r.call("backup.restore", json!({ "backup": backup }));
    assert_eq!(fs::read_to_string(r.dir.join("tracked.txt")).unwrap(), "unstaged edit on top\n");
    assert!(r.dir.join("staged_new.txt").exists());
    assert!(r.dir.join("untracked.txt").exists());
}

#[test]
fn tag_sorting_and_remote_tag_detection_and_deletion() {
    let r = Repo::new();
    let bare = r.tmp.path().join("origin.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    r.call("remote.add", json!({ "name": "origin", "url": bare.to_str().unwrap() }));

    let c1 = r.commit("a.txt", "v1\n", "c1");
    for name in ["2.8.0", "sonarqube", "2.29.0", "klaas", "2.32.0-alpha.1", "2.32.0-alpha.7", "2.9.0", "nats"] {
        r.call("tag.create", json!({ "name": name, "target": c1 }));
    }
    let refs = r.call("refs", json!({}));
    let names: Vec<&str> = refs["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec!["klaas", "nats", "sonarqube", "2.32.0-alpha.7", "2.32.0-alpha.1", "2.29.0", "2.9.0", "2.8.0"]
    );

    // Local-only tag is not on origin.
    let none = r.call("tag.remotes", json!({ "name": "2.29.0" }));
    assert!(none["remotes"].as_array().unwrap().is_empty());

    // Push tag to origin, detect it via tag.remotes, then delete only from remote (local remains!).
    r.call("tag.push", json!({ "name": "2.29.0" }));
    let found = r.call("tag.remotes", json!({ "name": "2.29.0" }));
    assert_eq!(found["remotes"], json!(["origin"]));

    r.call("tag.delete_remote", json!({ "name": "2.29.0", "remote": "origin" }));
    let after_remote = r.call("tag.remotes", json!({ "name": "2.29.0" }));
    assert!(after_remote["remotes"].as_array().unwrap().is_empty());
    let refs_after = r.call("refs", json!({}));
    assert!(refs_after["tags"].as_array().unwrap().iter().any(|t| t["name"] == "2.29.0"));
}

#[test]
fn settings_init_branch_fetch_prune_graph_show_all_and_delete_orig() {
    let tmp = tempfile::tempdir().unwrap();
    let custom_repo = tmp.path().join("custom");
    dispatch("repo.init", &json!({ "path": custom_repo.to_str().unwrap(), "default_branch": "trunk" })).unwrap();
    let head_ref = git(&custom_repo, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!(head_ref, "trunk");

    // Test graph limit=0 (Show All Commits) vs limited.
    let r = Repo::new();
    for i in 0..4 {
        r.commit("f.txt", &format!("v{i}\n"), &format!("c{i}"));
    }
    let limited = r.call("graph", json!({ "limit": 2 }));
    assert_eq!(limited["rows"].as_array().unwrap().len(), 2);
    assert_eq!(limited["has_more"], true);
    let all = r.call("graph", json!({ "limit": 0 }));
    assert_eq!(all["rows"].as_array().unwrap().len(), 4);
    assert_eq!(all["has_more"], false);

    // Test fetch with prune=false keeps deleted remote branch, prune=true removes it.
    let bare = r.tmp.path().join("origin.git");
    git(r.tmp.path(), &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    r.call("remote.add", json!({ "name": "origin", "url": bare.to_str().unwrap() }));
    git(&r.dir, &["push", "-q", "origin", "main"]);
    git(&r.dir, &["branch", "temp-br"]);
    git(&r.dir, &["push", "-q", "origin", "temp-br"]);
    git(&r.dir, &["fetch", "-q", "origin"]);
    // Delete temp-br directly on the bare remote.
    git(&bare, &["branch", "-D", "temp-br"]);
    r.call("fetch", json!({ "prune": false }));
    let refs_no_prune = r.call("refs", json!({}));
    assert!(refs_no_prune["remote"].as_array().unwrap().iter().any(|b| b["name"] == "origin/temp-br"));
    r.call("fetch", json!({ "prune": true }));
    let refs_pruned = r.call("refs", json!({}));
    assert!(refs_pruned["remote"].as_array().unwrap().iter().all(|b| b["name"] != "origin/temp-br"));

    // Test delete_orig cleans up untracked .orig files after merge.
    git(&r.dir, &["checkout", "-qb", "side"]);
    r.commit("side.txt", "side\n", "side commit");
    git(&r.dir, &["checkout", "-q", "main"]);
    fs::write(r.dir.join("side.txt.orig"), "backup\n").unwrap();
    r.call("merge", json!({ "target": "side", "mode": "no-ff", "delete_orig": true }));
    assert!(!r.dir.join("side.txt.orig").exists());
}
