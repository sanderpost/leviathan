//! Debug-only command hook used by the Linux parity harness.
//! Enabled only in debug builds when `LEVIATHAN_AUTOMATION` points at a directory.
use super::*;

impl Repo {
    pub(crate) fn automate(&mut self, command: &str, w: &mut Window, cx: &mut Context<Self>) -> String {
        let mut parts = command.splitn(2, ' ');
        let verb = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("").trim();
        match verb {
            "status" => self.automation_status(cx),
            "confirm" => {
                if self.confirm_pending(w, cx) {
                    "ok confirmed".into()
                } else if self.reset_confirm.is_some() {
                    self.reset_worktree(w, cx);
                    "ok reset".into()
                } else {
                    "ok nothing-to-confirm".into()
                }
            }
            "cancel" => {
                self.action_confirm = None;
                self.reset_confirm = None;
                "ok cancelled".into()
            }
            "refresh" => { self.refresh(w, cx); "ok refresh".into() }
            "sidebar" => { self.sidebar = !self.sidebar; cx.notify(); format!("ok sidebar={}", self.sidebar as u8) }
            "load-more" => {
                self.limit += crate::prefs::get().initial_commits.max(500);
                self.refresh(w, cx);
                format!("ok limit={}", self.limit)
            }
            "inspect" => { self.inspect(rest.to_string(), false, w, cx); "ok inspect".into() }
            "compare" => {
                let mut ids = rest.split_whitespace();
                let Some(from) = ids.next() else { return "err compare needs two ids".into() };
                let Some(to) = ids.next() else { return "err compare needs two ids".into() };
                self.compare(from.to_string(), to.to_string(), w, cx);
                "ok compare".into()
            }
            "search" => {
                let query = rest.to_string();
                self.search.update(cx, |s, cx| s.set_value(query, w, cx));
                self.search(w, cx);
                "ok search".into()
            }
            "find" => {
                let query = rest.to_string();
                self.find.update(cx, |s, cx| s.set_value(query.clone(), w, cx));
                self.find_query = query;
                self.find_open = true;
                cx.notify();
                "ok find".into()
            }
            "patch" => {
                let staged = rest.starts_with("staged ");
                let path = rest.trim_start_matches("staged ").trim_start_matches("unstaged ").to_string();
                self.show_patch(Source::Work(staged), path, w, cx);
                "ok patch".into()
            }
            "layout" => {
                match rest {
                    "hunk" => { self.split = false; self.full = false; }
                    "inline" => { self.split = false; self.full = true; }
                    "split" => { self.split = true; self.full = true; }
                    _ => return format!("err layout {rest}"),
                }
                self.diff_scroll_x = 0.;
                if let Some(p) = &self.patch {
                    self.show_patch(p.source.clone(), p.file.path.clone(), w, cx);
                }
                format!("ok layout {rest}")
            }
            "scroll-x" => {
                self.diff_scroll_x = rest.parse().unwrap_or(0.);
                cx.notify();
                format!("ok scroll-x={}", self.diff_scroll_x)
            }
            "screen" => self.automation_screen(rest, w, cx),
            "message" => { self.set_message(rest, w, cx); "ok message".into() }
            "commit" => { self.set_message(rest, w, cx); self.commit(false, w, cx); "ok commit".into() }
            "run" => self.automation_run(rest, w, cx),
            "auto-fetch" => { self.fetch_background(w, cx); "ok auto-fetch".into() }
            "dismiss-error" => { self.error_alert = None; cx.notify(); "ok dismiss-error".into() }
            "pref" => self.automation_pref(rest),
            "view" => format!("ok wip_tree={} wip_sort_desc={} commit_tree={} amend={} no_verify={} sign={:?}",
                self.wip_tree_mode as u8, self.wip_sort_desc as u8, self.commit_tree as u8,
                self.amend as u8, self.no_verify as u8, self.sign),
            "wip-view" => {
                self.wip_tree_mode = rest != "path";
                crate::prefs::update(|p| p.wip_tree_mode = self.wip_tree_mode);
                cx.notify();
                format!("ok wip_tree={}", self.wip_tree_mode as u8)
            }
            "commit-view" => {
                self.commit_tree = rest == "tree";
                crate::prefs::update(|p| p.commit_tree = self.commit_tree);
                cx.notify();
                format!("ok commit_tree={}", self.commit_tree as u8)
            }
            _ => format!("err unknown {verb}"),
        }
    }

    fn automation_screen(&mut self, rest: &str, w: &mut Window, cx: &mut Context<Self>) -> String {
        let mut parts = rest.splitn(2, ' ');
        match parts.next().unwrap_or("") {
            "reflog" => { self.reflog(parts.next().unwrap_or("HEAD").to_string(), w, cx); "ok reflog".into() }
            "blame" => { self.blame(parts.next().unwrap_or("").to_string(), w, cx); "ok blame".into() }
            "history" => { self.file_history(parts.next().unwrap_or("").to_string(), w, cx); "ok history".into() }
            "modules" => { self.open_modules(w, cx); "ok modules".into() }
            "lfs" => { self.open_lfs(w, cx); "ok lfs".into() }
            "requests" => { self.open_requests(w, cx); "ok requests".into() }
            "merge" => { self.merge_editor(parts.next().unwrap_or("").to_string(), w, cx); "ok merge".into() }
            "plan" => { self.plan(parts.next().map(str::to_string), w, cx); "ok plan".into() }
            "main" => { self.changes(w); "ok main".into() }
            other => format!("err screen {other}"),
        }
    }

    fn automation_pref(&mut self, rest: &str) -> String {
        let mut parts = rest.split_whitespace();
        let key = parts.next().unwrap_or("");
        let on = parts.next() == Some("on");
        crate::prefs::update(|p| match key {
            "compact" => p.compact = on,
            "avatars" => p.avatars = on,
            "highlight" => p.highlight = on,
            "prune" => p.auto_prune = on,
            "submodules" => p.auto_update_submodules = on,
            "delete-orig" => p.delete_orig = on,
            "show-all" => p.show_all_commits = on,
            "lazy" => p.lazy_load = on,
            "remember-tabs" => p.remember_tabs = on,
            "auto-updates" => p.auto_updates = on,
            _ => {}
        });
        if key == "initial" {
            if let Ok(n) = parts.next().unwrap_or("").parse::<usize>() {
                crate::prefs::update(|p| p.initial_commits = n.max(500));
            }
        }
        if key == "branch" {
            let name = rest.strip_prefix("branch ").unwrap_or("").to_string();
            crate::prefs::update(|p| p.default_branch_name = name);
        }
        format!("ok pref {key}")
    }

    fn automation_run(&mut self, rest: &str, w: &mut Window, cx: &mut Context<Self>) -> String {
        let mut parts = rest.split_whitespace();
        let name = parts.next().unwrap_or("");
        let a = parts.next().unwrap_or("");
        let b = parts.next().unwrap_or("");
        let c = parts.next().unwrap_or("");
        let action = match name {
            "stage-all" => Git::StageAll,
            "unstage-all" => Git::UnstageAll,
            "discard-all" => Git::DiscardAll,
            "stage" => Git::Stage { files: vec![a.into()] },
            "unstage" => Git::Unstage { files: vec![a.into()] },
            "discard" => Git::Discard { files: vec![a.into()] },
            "hunk-stage" => Git::HunkStage { file: a.into(), hunk: b.parse().unwrap_or(0) },
            "hunk-unstage" => Git::HunkUnstage { file: a.into(), hunk: b.parse().unwrap_or(0) },
            "hunk-discard" => Git::HunkDiscard { file: a.into(), hunk: b.parse().unwrap_or(0) },
            "lines-stage" => Git::LinesStage { file: a.into(), hunk: b.parse().unwrap_or(0), lines: vec![c.parse().unwrap_or(0)] },
            "checkout" => Git::Checkout { target: a.into(), remote: false, auto_stash: false },
            "branch-create" => Git::BranchCreate { name: a.into(), start: None, checkout: true },
            "branch-delete" => Git::BranchDelete { name: a.into(), force: true, remote: None },
            "branch-rename" => Git::BranchRename { old: a.into(), new: b.into() },
            "branch-upstream" => Git::BranchUpstream { name: a.into(), upstream: b.into() },
            "merge" => Git::Merge { target: a.into(), mode: b.into(), delete_orig: crate::prefs::delete_orig() },
            "rebase" => Git::Rebase { onto: a.into() },
            "cherry-pick" => Git::CherryPick { id: a.into(), no_commit: b == "no-commit" },
            "revert" => Git::Revert { id: a.into(), no_commit: b == "no-commit" },
            "reset" => Git::Reset { target: a.into(), mode: b.into() },
            "drop" => Git::CommitDrop { id: a.into() },
            "stash-save" => Git::StashSave { message: rest.strip_prefix("stash-save ").unwrap_or("").into(), untracked: true },
            "stash-apply" => Git::StashApply { index: a.parse().unwrap_or(0) },
            "stash-pop" => Git::StashPop { index: a.parse().unwrap_or(0) },
            "stash-drop" => Git::StashDrop { index: a.parse().unwrap_or(0) },
            "stash-branch" => Git::StashBranch { name: a.into(), index: b.parse().unwrap_or(0) },
            "fetch" => Git::Fetch { remote: None, prune: crate::prefs::prune() },
            "pull" => Git::Pull { mode: if a.is_empty() { "merge".into() } else { a.into() } },
            "push" => Git::Push { force: false, skip_lease: false },
            "push-force" => Git::Push { force: true, skip_lease: false },
            "push-force-skip" => Git::Push { force: true, skip_lease: true },
            "tag-create" => Git::TagCreate { name: a.into(), target: b.into(), message: None },
            "tag-delete" => Git::TagDelete { name: a.into() },
            "tag-push" => Git::TagPush { remote: a.into(), name: b.into() },
            "remote-add" => Git::RemoteAdd { name: a.into(), url: b.into() },
            "remote-remove" => Git::RemoteRemove { name: a.into() },
            "remote-url" => Git::RemoteSetUrl { name: a.into(), url: b.into() },
            "worktree-add" => Git::WorktreeAdd { dest: a.into(), target: Some(b.into()), new_branch: None, detach: false, no_track: false },
            "worktree-remove" => Git::WorktreeRemove { target: a.into(), force: true, delete_branch: false },
            "worktree-prune" => Git::WorktreePrune { dry_run: false },
            "submodule-update" => Git::SubmoduleUpdate { sub: None },
            "submodule-sync" => Git::SubmoduleSync,
            "lfs-track" => Git::LfsTrack { pattern: a.into() },
            "lfs-pull" => Git::LfsPull,
            "conflict-take" => Git::ConflictTake { file: a.into(), side: b.into(), delete_orig: crate::prefs::delete_orig() },
            "abort" => Git::OpAbort,
            "continue" => Git::OpContinue { delete_orig: crate::prefs::delete_orig() },
            "patch-create" => Git::PatchCreate { id: a.into(), dest: b.into() },
            "patch-apply" => Git::PatchApply { file: a.into() },
            _ => return format!("err run {name}"),
        };
        self.run(name, action, w, cx);
        if self.action_confirm.is_some() { format!("ok pending {name}") } else { format!("ok started {name}") }
    }

    fn automation_status(&self, cx: &App) -> String {
        let branch = self.data_branch().unwrap_or_default();
        let head = self.data.as_ref().and_then(|d| d.status.head_id.clone()).unwrap_or_default();
        let rows = self.data.as_ref().map(|d| d.graph.rows.len()).unwrap_or(0);
        let stashes = self.data.as_ref().map(|d| d.refs.stashes.len()).unwrap_or(0);
        let submodules = self.data.as_ref().map(|d| d.submodules.submodules.len()).unwrap_or(0);
        let lfs = self.data.as_ref().and_then(|d| d.lfs.as_ref()).map(|l| l.patterns.len()).unwrap_or(0);
        let screen = match &self.screen {
            Screen::Main => "main",
            Screen::Menu(_) => "menu",
            Screen::Form(_) => "form",
            Screen::Blame(_, _) => "blame",
            Screen::History(_, _) => "history",
            Screen::Reflog(_, _) => "reflog",
            Screen::Restore(_, _) => "restore",
            Screen::Modules(_) => "modules",
            Screen::Lfs(_) => "lfs",
            Screen::Requests(_, _) => "requests",
            Screen::Merge(_) => "merge",
            Screen::Plan(_) => "plan",
        };
        let selection = match &self.selection {
            Selection::Worktree => "worktree",
            Selection::Commit(_) => "commit",
            Selection::Compare(_) => "compare",
        };
        format!(
            "ok\nbranch={branch}\nhead={head}\nbusy={}\nconfirm={}\nscreen={screen}\nselection={selection}\nrows={rows}\nstashes={stashes}\nsubmodules={submodules}\nlfs={lfs}\nsidebar={}\nlimit={}\npatch={}\nfind={}\nnotice={}\ntoast={}\nerror={}\nmessage={}",
            self.busy.clone().unwrap_or_default(),
            self.action_confirm.as_ref().map(|c| c.message.clone()).unwrap_or_default(),
            self.sidebar as u8,
            self.limit,
            self.patch.as_ref().map(|p| p.file.path.clone()).unwrap_or_default(),
            self.find_query,
            self.toast.clone().or_else(|| self.error_alert.clone()).unwrap_or_default(),
            self.toast.clone().unwrap_or_default(),
            self.error_alert.clone().unwrap_or_default(),
            self.message(cx).replace('\n', " "),
        )
    }
}
