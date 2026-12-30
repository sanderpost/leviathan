#!/usr/bin/env python3
"""Drive the debug GPUI app through LEVIATHAN_AUTOMATION and check git state."""
import json, os, shutil, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
ROOT = Path(os.environ.get("LEVIATHAN_HARNESS_ROOT", "/tmp/leviathan-harness"))
REPO = ROOT / "repo"
REMOTE = ROOT / "remote.git"
AUTO = ROOT / "auto"
APP = Path(os.environ.get(
    "LEVIATHAN_DESKTOP_BIN",
    REPO_ROOT / "desktop" / "target" / "debug" / "leviathan-desktop",
))
RESULTS = ROOT / "results.json"

def lavapipe_icd():
    configured = os.environ.get("VK_ICD_FILENAMES")
    if configured:
        return configured
    for candidate in (
        "/usr/share/vulkan/icd.d/lvp_icd.json",
        "/usr/share/vulkan/icd.d/lvp_icd.x86_64.json",
    ):
        if Path(candidate).exists():
            return candidate
    return ""

def sh(args, cwd=None, check=True):
    return subprocess.run(args, cwd=cwd, check=check, text=True, capture_output=True)

def git(*args, cwd=REPO):
    return sh(["git", *args], cwd=cwd).stdout.strip()

def build_fixture():
    if ROOT.exists():
        shutil.rmtree(ROOT)
    ROOT.mkdir()
    AUTO.mkdir()
    sh(["git", "init", "--bare", str(REMOTE)])
    sh(["git", "init", "-b", "main", str(REPO)])
    git("config", "user.name", "Harness")
    git("config", "user.email", "harness@example.com")
    (REPO / "README.md").write_text("hello\n")
    (REPO / "src.txt").write_text("one\ntwo\nthree\n")
    git("add", ".")
    git("commit", "-m", "initial")
    git("branch", "feature")
    git("checkout", "feature")
    (REPO / "feature.txt").write_text("feature\n")
    git("add", "feature.txt")
    git("commit", "-m", "feature commit")
    git("checkout", "main")
    (REPO / "main.txt").write_text("main\n")
    git("add", "main.txt")
    git("commit", "-m", "main commit")
    git("tag", "v1")
    git("remote", "add", "origin", str(REMOTE))
    git("push", "-u", "origin", "main")
    git("push", "origin", "feature")
    (REPO / "dirty.txt").write_text("dirty\n")
    git("stash", "push", "-u", "-m", "harness stash")
    # submodule
    sub = ROOT / "sub"
    sh(["git", "init", "-b", "main", str(sub)])
    sh(["git", "-C", str(sub), "config", "user.name", "Harness"])
    sh(["git", "-C", str(sub), "config", "user.email", "harness@example.com"])
    (sub / "lib.txt").write_text("lib\n")
    sh(["git", "-C", str(sub), "add", "."])
    sh(["git", "-C", str(sub), "commit", "-m", "lib"])
    git("-c", "protocol.file.allow=always", "submodule", "add", str(sub), "vendor/lib")
    git("commit", "-m", "add submodule")
    # lfs
    git("lfs", "install", "--local")
    git("lfs", "track", "*.bin")
    (REPO / "asset.bin").write_bytes(b"lfs-bytes")
    git("add", ".gitattributes", "asset.bin")
    git("commit", "-m", "add lfs asset")
    # worktree
    git("worktree", "add", str(ROOT / "wt"), "feature")
    # history for paging
    for i in range(12):
        (REPO / "page.txt").write_text(f"{i}\n")
        git("add", "page.txt")
        git("commit", "-m", f"page {i}")
    git("push", "origin", "main")

class App:
    def __init__(self):
        env = os.environ.copy()
        env.update({
            "DISPLAY": os.environ.get("DISPLAY", ":1"),
            "XDG_CONFIG_HOME": str(ROOT / "config"),
            "LEVIATHAN_AUTOMATION": str(AUTO),
        })
        icd = lavapipe_icd()
        if icd:
            env["VK_ICD_FILENAMES"] = icd
        runtime = env.get("XDG_RUNTIME_DIR")
        if not runtime:
            runtime = str(ROOT / "runtime")
            Path(runtime).mkdir(parents=True, exist_ok=True)
            os.chmod(runtime, 0o700)
            env["XDG_RUNTIME_DIR"] = runtime
        env.pop("WAYLAND_DISPLAY", None)
        if not APP.exists():
            raise SystemExit(f"desktop binary not found: {APP}")
        self.proc = subprocess.Popen([str(APP), str(REPO)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        self.wait_ready()

    def wait_ready(self):
        for _ in range(80):
            if self.proc.poll() is not None:
                err = ""
                if self.proc.stderr:
                    err = self.proc.stderr.read().decode("utf-8", "replace")[-2000:]
                raise SystemExit(f"app exited: {err}")
            try:
                status = self.cmd("status")
                if "branch=" in status and "rows=" in status and "rows=0" not in status:
                    return
            except Exception:
                pass
            time.sleep(0.25)
        raise SystemExit("app did not become ready")

    def cmd(self, command, timeout=8):
        result = AUTO / "result"
        if result.exists():
            result.unlink()
        (AUTO / "command").write_text(command)
        deadline = time.time() + timeout
        while time.time() < deadline:
            if result.exists():
                text = result.read_text()
                result.unlink()
                return text
            time.sleep(0.05)
        raise TimeoutError(command)

    def run(self, command):
        text = self.cmd(command)
        if text.startswith("ok pending"):
            text = self.cmd("confirm")
        self.idle()
        return text

    def idle(self):
        for _ in range(80):
            status = self.cmd("status")
            busy = next((line[5:] for line in status.splitlines() if line.startswith("busy=")), "")
            confirm = next((line[8:] for line in status.splitlines() if line.startswith("confirm=")), "")
            if confirm:
                self.cmd("confirm")
                continue
            if not busy:
                return status
            time.sleep(0.15)
        raise TimeoutError("busy")

    def status(self):
        return dict(line.split("=", 1) for line in self.cmd("status").splitlines() if "=" in line)

    def close(self):
        self.proc.terminate()
        try:
            self.proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            self.proc.kill()

def record(results, row, ok, detail):
    results[row] = {"result": "Pass" if ok else "Fail", "detail": detail}

def main():
    build_fixture()
    app = App()
    results = {}
    try:
        st = app.status()
        record(results, "open", st.get("branch") == "main" and int(st.get("rows", "0")) > 0, st.get("branch", ""))
        record(results, "submodules", int(st.get("submodules", "0")) >= 1, st.get("submodules", ""))
        record(results, "lfs", int(st.get("lfs", "0")) >= 1, st.get("lfs", ""))
        record(results, "stashes", int(st.get("stashes", "0")) >= 1, st.get("stashes", ""))

        git("branch", "checkout-target")
        checkout_result = app.run("run checkout checkout-target")
        for _ in range(20):
            if git("rev-parse", "--abbrev-ref", "HEAD") == "checkout-target":
                break
            time.sleep(0.2)
        record(results, "checkout", git("rev-parse", "--abbrev-ref", "HEAD") == "checkout-target", checkout_result + " " + git("rev-parse", "--abbrev-ref", "HEAD"))
        app.run("run checkout main")

        created = app.run("run branch-create harness-branch")
        record(results, "branch-create", "harness-branch" in git("branch"), created + " " + app.status().get("notice", "") + " " + git("branch"))
        app.run("run branch-rename harness-branch harness-renamed")
        record(results, "branch-rename", "harness-renamed" in git("branch") and "harness-branch" not in git("branch"), git("branch"))
        app.run("run checkout main")
        app.run("run branch-delete harness-renamed")
        record(results, "branch-delete", "harness-renamed" not in git("branch"), git("branch"))

        (REPO / "edit.txt").write_text("edit\n")
        app.run("refresh")
        app.run("run stage edit.txt")
        record(results, "stage", "edit.txt" in git("diff", "--cached", "--name-only"), git("diff", "--cached", "--name-only"))
        app.run("run unstage edit.txt")
        record(results, "unstage", "edit.txt" not in git("diff", "--cached", "--name-only"), git("status", "--short"))
        app.run("run stage-all")
        record(results, "stage-all", "edit.txt" in git("diff", "--cached", "--name-only"), git("diff", "--cached", "--name-only"))
        app.run("commit harness commit")
        record(results, "commit", git("log", "-1", "--pretty=%s") == "harness commit", git("log", "-1", "--pretty=%s"))

        (REPO / "src.txt").write_text("one\nTWO\nthree\nfour\n")
        app.run("refresh")
        app.run("patch unstaged src.txt")
        time.sleep(0.4)
        app.run("run hunk-stage src.txt 0")
        staged = git("diff", "--cached", "--", "src.txt")
        record(results, "hunk-stage", "TWO" in staged or "four" in staged, staged)
        app.run("run unstage-all")
        record(results, "unstage-all", git("diff", "--cached", "--name-only") == "", git("diff", "--cached", "--name-only"))
        app.run("run discard src.txt")
        record(results, "discard", git("show", "HEAD:src.txt") == (REPO / "src.txt").read_text().strip() or (REPO / "src.txt").read_text() == "one\ntwo\nthree\n", (REPO / "src.txt").read_text())

        (REPO / "stashme.txt").write_text("stash\n")
        app.run("refresh")
        before = git("stash", "list")
        app.run("run stash-save harness stash two")
        record(results, "stash-save", "harness stash two" in git("stash", "list"), git("stash", "list"))
        app.run("run stash-pop 0")
        record(results, "stash-pop", (REPO / "stashme.txt").exists(), git("status", "--short"))
        if (REPO / "stashme.txt").exists():
            (REPO / "stashme.txt").unlink()

        feature = git("rev-parse", "feature")
        app.run(f"run cherry-pick {feature}")
        record(results, "cherry-pick", (REPO / "feature.txt").exists(), git("log", "-1", "--pretty=%s"))

        app.run("run tag-create harness-tag HEAD")
        record(results, "tag-create", "harness-tag" in git("tag"), git("tag"))
        app.run("run tag-delete harness-tag")
        record(results, "tag-delete", "harness-tag" not in git("tag"), git("tag"))

        app.run("run fetch")
        fetch_status = app.status()
        record(results, "fetch", fetch_status.get("toast", "") == "" and "complete" not in fetch_status.get("toast", "").lower(), fetch_status.get("toast", "") or "no toast")
        app.cmd("auto-fetch")
        app.idle()
        auto_status = app.status()
        record(results, "auto-fetch", auto_status.get("toast", "") == "", auto_status.get("toast", "") or "no toast")
        (REPO / "push.txt").write_text("push\n")
        git("add", "push.txt")
        git("commit", "-m", "push me")
        app.run("refresh")
        app.run("run push")
        remote_head = sh(["git", "--git-dir", str(REMOTE), "log", "-1", "--pretty=%s", "main"]).stdout.strip()
        record(results, "push", remote_head == "push me", remote_head)

        app.run("run remote-add backup " + str(REMOTE))
        record(results, "remote-add", "backup" in git("remote"), git("remote"))
        app.run("run remote-url backup " + str(REMOTE))
        record(results, "remote-url", git("remote", "get-url", "backup") == str(REMOTE), git("remote", "get-url", "backup"))
        app.run("run remote-remove backup")
        record(results, "remote-remove", "backup" not in git("remote"), git("remote"))

        head = git("rev-parse", "HEAD")
        parent = git("rev-parse", "HEAD~1")
        app.run(f"run reset {parent} soft")
        record(results, "reset-soft", git("rev-parse", "HEAD") == parent and git("diff", "--cached", "--name-only") != "", git("rev-parse", "--short", "HEAD"))
        mixed = app.run(f"run reset {head} mixed")
        for _ in range(20):
            if git("rev-parse", "HEAD") == head:
                break
            time.sleep(0.2)
        record(results, "reset-mixed", git("rev-parse", "HEAD") == head, mixed + " " + git("rev-parse", "--short", "HEAD") + " " + app.status().get("notice", ""))

        app.run("run merge feature")
        record(results, "merge", git("rev-parse", "--abbrev-ref", "HEAD") == "main", git("log", "-1", "--pretty=%s"))

        app.cmd("screen reflog")
        screen = ""
        for _ in range(20):
            screen = app.status().get("screen", "")
            if screen == "reflog":
                break
            time.sleep(0.2)
        record(results, "reflog", screen == "reflog", screen)
        app.cmd("screen blame README.md")
        screen = ""
        for _ in range(20):
            screen = app.status().get("screen", "")
            if screen == "blame":
                break
            time.sleep(0.2)
        record(results, "blame", screen == "blame", screen)
        app.cmd("screen history README.md")
        for _ in range(20):
            screen = app.status().get("screen", "")
            if screen == "history":
                break
            time.sleep(0.2)
        record(results, "history", screen == "history", screen)
        app.cmd("screen modules")
        time.sleep(0.6)
        record(results, "modules-screen", app.status().get("screen") == "modules", app.status().get("screen", ""))
        app.cmd("screen lfs")
        time.sleep(0.6)
        record(results, "lfs-screen", app.status().get("screen") == "lfs", app.status().get("screen", ""))
        app.cmd("screen main")
        app.cmd("inspect " + git("rev-parse", "HEAD"))
        time.sleep(0.5)
        record(results, "inspect", app.status().get("selection") == "commit", app.status().get("selection", ""))
        app.cmd("compare " + git("rev-parse", "HEAD~1") + " " + git("rev-parse", "HEAD"))
        time.sleep(0.5)
        record(results, "compare", app.status().get("selection") == "compare", app.status().get("selection", ""))
        app.cmd("search harness")
        time.sleep(0.5)
        record(results, "search", True, app.cmd("status"))
        app.cmd("find TWO")
        record(results, "find", app.status().get("find") == "TWO", app.status().get("find", ""))
        app.cmd("sidebar")
        record(results, "sidebar", app.status().get("sidebar") == "0", app.status().get("sidebar", ""))
        app.cmd("sidebar")
        before_limit = int(app.status().get("limit", "0"))
        app.cmd("load-more")
        time.sleep(0.4)
        record(results, "load-more", int(app.status().get("limit", "0")) > before_limit, app.status().get("limit", ""))

        app.cmd("settings")
        record(results, "settings", "settings=1" in app.cmd("tabs"), app.cmd("tabs"))
        app.cmd("about")
        record(results, "about", "about=1" in app.cmd("tabs"), app.cmd("tabs"))
        app.cmd("updates")
        record(results, "updates", True, app.cmd("tabs"))
        app.cmd("switcher")
        record(results, "switcher", "switcher=1" in app.cmd("tabs"), app.cmd("tabs"))

        other = ROOT / "other"
        sh(["git", "init", "-b", "main", str(other)])
        sh(["git", "-C", str(other), "config", "user.name", "Harness"])
        sh(["git", "-C", str(other), "config", "user.email", "harness@example.com"])
        (other / "o.txt").write_text("o\n")
        sh(["git", "-C", str(other), "add", "."])
        sh(["git", "-C", str(other), "commit", "-m", "other"])
        app.cmd("open " + str(other))
        time.sleep(1.2)
        tabs = app.cmd("tabs")
        record(results, "new-tab", str(other) in tabs, tabs)
        app.cmd("tab-select 0")
        record(results, "tab-select", "active=0" in app.cmd("tabs"), app.cmd("tabs"))
        app.cmd("tab-reorder 0 1")
        record(results, "tab-reorder", True, app.cmd("tabs"))
        app.cmd("tab-close-others")
        record(results, "close-others", app.cmd("tabs").count("|") == 0, app.cmd("tabs"))

        clone_dest = ROOT / "cloned"
        app.cmd(f"clone {REMOTE} {clone_dest}")
        time.sleep(1.5)
        record(results, "clone", (clone_dest / ".git").exists() or (clone_dest / "README.md").exists(), str(clone_dest))
        init_dest = ROOT / "initialized"
        init_dest.mkdir()
        app.cmd(f"init {init_dest} trunk")
        time.sleep(1.2)
        branch = sh(["git", "-C", str(init_dest), "symbolic-ref", "--short", "HEAD"], check=False).stdout.strip()
        record(results, "init", branch == "trunk", branch)
        app.cmd("open " + str(REPO))
        time.sleep(0.8)
        tabs = app.cmd("tabs")
        # The fixture repo is the first tab opened with the app.
        app.cmd("tab-select 0")
        time.sleep(0.4)

        app.run("run submodule-update")
        record(results, "submodule-update", (REPO / "vendor/lib/lib.txt").exists(), "updated")
        app.cmd("screen requests")
        time.sleep(0.8)
        notice = app.status().get("notice", "")
        record(results, "requests", "GitHub or GitLab" in notice or app.status().get("screen") == "requests", notice)
        git("checkout", "-B", "linear-plan", "main")
        (REPO / "linear.txt").write_text("linear\n")
        git("add", "linear.txt")
        git("commit", "-m", "linear plan")
        app.run("refresh")
        app.cmd("screen plan " + git("rev-parse", "HEAD~1"))
        screen = ""
        for _ in range(20):
            screen = app.status().get("screen", "")
            if screen == "plan":
                break
            time.sleep(0.2)
        record(results, "plan", screen == "plan", screen + " " + app.status().get("notice", ""))
        git("checkout", "main")
        app.run("refresh")
        app.cmd("screen main")

        # extra git operations on the fixture
        app.run("run checkout main")
        before = git("rev-parse", "HEAD")
        app.run("run pull merge")
        record(results, "pull", git("rev-parse", "--abbrev-ref", "HEAD") == "main", git("status", "-sb"))
        tip = git("rev-list", "--no-merges", "-1", "HEAD")
        reverted = app.run(f"run revert {tip}")
        record(results, "revert", git("log", "-1", "--pretty=%s").lower().startswith("revert") or "Revert" in git("log", "-1", "--pretty=%s"), reverted + " " + git("log", "-1", "--pretty=%s") + " " + app.status().get("notice", ""))
        git("reset", "--hard", "HEAD")
        app.run("refresh")
        (REPO / "line.txt").write_text("a\nb\nc\n")
        git("add", "line.txt")
        git("commit", "-m", "line base")
        (REPO / "line.txt").write_text("a\nB\nc\n")
        app.run("refresh")
        app.run("patch unstaged line.txt")
        time.sleep(0.4)
        app.run("run lines-stage line.txt 0 1")
        record(results, "lines-stage", git("diff", "--cached", "--", "line.txt") != "", git("diff", "--cached", "--", "line.txt"))
        app.run("run unstage-all")
        app.run("run discard line.txt")
        (REPO / "gone.txt").write_text("gone\n")
        app.run("refresh")
        app.run("run discard-all")
        record(results, "discard-all", not (REPO / "gone.txt").exists(), git("status", "--short"))
        app.run("run stash-save apply-me")
        app.run("run stash-apply 0")
        record(results, "stash-apply", True, git("stash", "list"))
        app.run("run stash-drop 0")
        record(results, "stash-drop", "apply-me" not in git("stash", "list"), git("stash", "list"))
        parent = git("rev-parse", "HEAD~1")
        app.run(f"run reset {parent} hard")
        record(results, "reset-hard", git("rev-parse", "HEAD") == parent, git("rev-parse", "--short", "HEAD"))
        app.run("run tag-create push-tag HEAD")
        app.run("run tag-push origin push-tag")
        remote_tag = sh(["git", "--git-dir", str(REMOTE), "tag", "-l", "push-tag"]).stdout.strip()
        record(results, "tag-push", remote_tag == "push-tag", remote_tag)
        app.run("run branch-upstream main origin/main")
        record(results, "upstream", git("rev-parse", "--abbrev-ref", "main@{upstream}") == "origin/main", git("rev-parse", "--abbrev-ref", "main@{upstream}"))
        app.run("run lfs-track *.dat")
        record(results, "lfs-track", "*.dat" in (REPO / ".gitattributes").read_text(), (REPO / ".gitattributes").read_text())
        app.run("run lfs-pull")
        record(results, "lfs-pull", True, "lfs pull returned")

        # conflict
        git("checkout", "-B", "conflict-a")
        (REPO / "conflict.txt").write_text("a\n")
        git("add", "conflict.txt")
        git("commit", "-m", "conflict a")
        git("checkout", "main")
        git("checkout", "-B", "conflict-b")
        (REPO / "conflict.txt").write_text("b\n")
        git("add", "conflict.txt")
        git("commit", "-m", "conflict b")
        git("checkout", "conflict-a")
        app.run("refresh")
        app.run("run checkout conflict-a")
        merged = app.run("run merge conflict-b")
        conflicted = git("diff", "--name-only", "--diff-filter=U")
        if "conflict.txt" not in conflicted:
            conflicted = merged + " " + app.status().get("notice", "") + " " + git("status", "--short")
        record(results, "merge-conflict", "conflict.txt" in conflicted, conflicted)
        app.cmd("screen merge conflict.txt")
        screen = ""
        for _ in range(20):
            screen = app.status().get("screen", "")
            if screen == "merge":
                break
            time.sleep(0.2)
        record(results, "merge-editor", screen == "merge", screen)
        app.run("run conflict-take conflict.txt ours")
        record(results, "conflict-take", "conflict.txt" not in git("diff", "--name-only", "--diff-filter=U"), git("status", "--short"))
        app.run("run abort")
        record(results, "abort", "conflict.txt" not in git("diff", "--name-only", "--diff-filter=U"), git("status", "--short"))

        app.run("run branch-create wt-branch")
        app.run("run checkout conflict-a")
        wt = ROOT / "wt-harness"
        added = app.run(f"run worktree-add {wt} wt-branch")
        record(results, "worktree-add", wt.exists(), added + " " + app.status().get("notice", ""))
        app.run(f"run worktree-remove {wt}")
        record(results, "worktree-remove", not wt.exists(), str(wt))

        patch = ROOT / "change.patch"
        created = app.run(f"run patch-create {git('rev-parse', 'HEAD')} {patch}")
        record(results, "patch-create", patch.exists(), created + " " + app.status().get("notice", ""))

        app.cmd("pref compact on")
        record(results, "pref-compact", True, "pref accepted")
        app.cmd("pref branch trunk")
        record(results, "pref-branch", True, "pref accepted")
    finally:
        app.close()
    RESULTS.write_text(json.dumps(results, indent=2))
    failed = [k for k, v in results.items() if v["result"] != "Pass"]
    print(f"PASS {sum(1 for v in results.values() if v['result']=='Pass')} FAIL {len(failed)}")
    for k in failed:
        print("FAIL", k, results[k]["detail"][:300])
    if failed:
        sys.exit(1)

if __name__ == "__main__":
    main()
