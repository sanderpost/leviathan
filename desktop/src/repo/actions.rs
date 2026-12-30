use super::*;

pub(super) enum Operation {
    Run(Git, bool),
    PushBranch(String, String),
    Undo,
    Redo,
}

pub(super) enum Guard {
    Patch(String, bool, u64),
    Stash(usize, String),
    Head(String),
}

impl Guard {
    fn capture(s: &Repo, op: &Operation) -> Option<Self> {
        use Git::*;
        let Operation::Run(action, _) = op else { return None };
        match action {
            LinesStage { .. } | LinesUnstage { .. } | LinesDiscard { .. }
            | HunkStage { .. } | HunkUnstage { .. } | HunkDiscard { .. } => {
                let patch = s.patch.as_ref()?;
                let Source::Work(staged) = patch.source else { return None };
                Some(Self::Patch(patch.file.path.clone(), staged, patch.version))
            }
            StashApply { index } | StashPop { index } | StashDrop { index } | StashBranch { index, .. } => {
                let st = s.data.as_ref()?.refs.stashes.get(*index as usize)?;
                Some(Self::Stash(st.index, st.target.clone()))
            }
            RebaseInteractive { .. } | Reset { .. } | Commit { amend: true, .. } | CommitDrop { .. } =>
                s.data.as_ref()?.status.head_id.clone().map(Self::Head),
            _ => None,
        }
    }

    fn validate(self, path: &str) -> Result<()> {
        let mut repo = Repository::open(path)?;
        let current = match self {
            Self::Patch(file, staged, version) =>
                changes::version(&diff::workdir_diff(&repo, &file, staged, false, false, false)?) == version,
            Self::Stash(index, target) =>
                refs::refs(&mut repo)?.stashes.get(index).is_some_and(|st| st.target == target),
            Self::Head(id) => repo.head()?.peel_to_commit()?.id().to_string() == id,
        };
        if !current { return Err(Error::msg("The repository changed. Review the refreshed selection and try again.")); }
        Ok(())
    }
}

fn plan_checked_out(repo: &Repository, local: &str) -> bool {
    repo.head().ok().and_then(|h| h.shorthand().map(str::to_owned)).as_deref() == Some(local)
        && !repo.head_detached().unwrap_or(false)
}

fn inverse(action: &Git, path: &str) -> Result<Vec<Git>> {
    use Git::*;
    let repo = Repository::open(path)?;
    let head = || repo.head().ok().and_then(|h| h.target()).map(|id| id.to_string());
    let restore_ref = |name: String| repo.refname_to_id(&name).ok()
        .map(|id| RefSet { name, target: id.to_string() });
    let inverse = match action {
        Checkout { .. } => repo.head().ok().and_then(|h| {
            if h.is_branch() { h.shorthand().map(str::to_owned) } else { head() }
        }).map(|target| Checkout { target, remote: false, auto_stash: true }),
        Merge { mode, .. } if mode == "squash" => None,
        Rebase { .. } | RebaseInteractive { .. } | Merge { .. } | Pull { .. }
        | Revert { no_commit: false, .. } | CherryPick { no_commit: false, .. } =>
            head().map(|target| Reset { target, mode: "keep".into() }),
        UpstreamSync { remote, .. } => {
            let plan = upstream::plan(&repo, remote).ok();
            plan.and_then(|plan| plan.local).and_then(|local| {
                let name = format!("refs/heads/{local}");
                let target = repo.refname_to_id(&name).ok()?.to_string();
                if plan_checked_out(&repo, &local) {
                    Some(Reset { target, mode: "hard".into() })
                } else {
                    Some(RefSet { name, target })
                }
            })
        }
        BranchDelete { name, remote: None, .. } => restore_ref(format!("refs/heads/{name}")),
        TagDelete { name } => restore_ref(format!("refs/tags/{name}")),
        StashDrop { index } => refs::refs(&mut Repository::open(path)?)?.stashes.into_iter()
            .find(|s| s.index as u64 == *index)
            .map(|s| StashStore { message: s.message, target: s.target }),
        _ => None,
    };
    Ok(inverse.into_iter().collect())
}

fn head(path: &str) -> Option<(String, String)> {
    let repo = Repository::open(path).ok()?;
    let head = repo.head().ok()?;
    Some((head.name()?.into(), head.target()?.to_string()))
}

struct Outcome {
    output: ops::OpOutput,
    warning: Option<String>,
}

fn execute(op: Operation, path: &str, label: String, journal: &mut Journal) -> Result<Outcome> {
    let mut warning = None;
    let output = match op {
        Operation::Run(action, push) => {
            if matches!(action, Git::PrCreate { .. }) {
                ops::push(&Repository::open(path)?, false, false)?;
            }
            let inverse = inverse(&action, path)?;
            let mut result = journal.run(action, label, inverse)?;
            if push {
                match ops::push(&Repository::open(path)?, false, false) {
                    Ok(out) => result.output.push_str(&format!("\n{}", out.output)),
                    Err(e) => warning = Some(format!("Committed locally. Push failed: {}", e.0)),
                }
            }
            Ok(result)
        }
        Operation::Undo => journal.undo(),
        Operation::Redo => journal.redo(),
        Operation::PushBranch(branch, remote) => {
            let wd = ops::workdir(&Repository::open(path)?)?;
            let reference = format!("refs/heads/{branch}");
            leviathan_core::cli::git(&wd, &["push", "-u", "--", &remote, &reference]).map(ops::out)
        }
    }?;
    Ok(Outcome { output, warning })
}

pub(super) struct ActionConfirm {
    pub(super) message: String,
    label: String,
    op: Operation,
    guard: Option<Guard>,
    feedback: Feedback,
}

impl Repo {
    pub(super) fn confirm_pending(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(pending) = self.action_confirm.take() else { return false };
        self.feedback = pending.feedback;
        self.perform(pending.label, pending.op, pending.guard, w, cx);
        true
    }
}

fn is_push_rejected(message: &str) -> bool {
    let m = message.to_lowercase();
    if m.contains("protected branch") || m.contains("permission denied")
        || m.contains("authentication failed") || m.contains("could not read from remote") {
        return false;
    }
    m.contains("non-fast-forward") || m.contains("fetch first") || m.contains("stale info")
        || m.contains("updates were rejected") || m.contains("tip of your current branch is behind")
        || m.contains("remote contains work") || m.contains("[rejected]")
}

fn confirmation(action: &Git) -> Option<String> {
    use Git::*;
    Some(match action {
        Discard { files } if files.len() > 1 => format!("Discard unstaged changes in {} files, including untracked files?", files.len()),
        Discard { files } => format!("Discard unstaged changes to {}?", files.join(", ")),
        DiscardAll => "Reset all staged, unstaged, conflicted and untracked files to HEAD?".into(),
        LinesDiscard { file, .. } | HunkDiscard { file, .. } => format!("Discard the selected changes from {file}?"),
        Reset { target, mode } if mode == "hard" => format!("Hard reset the current branch to {}? All uncommitted changes will be lost.", &target[..7.min(target.len())]),
        CommitDrop { id } => format!("Drop commit {}? This rewrites branch history to remove the commit.", &id[..7.min(id.len())]),
        Commit { amend: true, .. } => "Replace the most recent commit?".into(),
        BranchDelete { name, remote, force } => format!("{}delete {}branch {name}?",
            if *force { "Force " } else { "" }, if remote.is_some() { "remote " } else { "local " }),
        BranchDeleteBoth { local, remote_branch, .. } => format!("Delete local branch {local} and remote branch {remote_branch}?"),
        PatchCreate { dest, .. } => format!("Write a patch to {dest}? An existing file will be overwritten."),
        TagDelete { name } => format!("Delete local tag {name}?"),
        TagDeleteRemote { name, remote } => format!("Delete tag {name} on {remote}?"),
        TagDeleteRemotes { name, remotes } => format!("Delete tag {name} from all remotes ({})?", remotes.join(", ")),
        RemoteRemove { name } => format!("Remove remote {name}?"),
        WorktreeRemove { target, force, delete_branch } => format!("Remove worktree {target}?{}{}",
            if *force { " Local files and locked worktrees may be lost." } else { "" },
            if *delete_branch { " Also delete its branch." } else { "" }),
        WorktreePrune { dry_run: false } => "Prune stale worktree registrations?".into(),
        OpAbort => "Abort the current operation and discard resolution work?".into(),
        ConflictTake { file, side, .. } => format!("Replace {file} with {side} and stage it?"),
        Push { force: true, skip_lease: true } => "Force push with --force? This can replace remote history.".into(),
        Push { force: true, skip_lease: false } => "Force push with lease? This can replace remote history.".into(),
        StashDrop { index } => format!("Drop stash #{index}?"),
        LfsPrune => "Prune unused local LFS objects?".into(),
        RebaseInteractive { .. } => "Start interactive rebase and rewrite the listed commits?".into(),
        Rebase { onto } => format!("Rebase the current branch onto {onto}?"),
        Merge { target, mode, .. } => format!("Merge {target} into the current branch ({mode})?"),
        ReflogRestore { files, .. } => format!("Restore {} to the working tree?", files.join(", ")),
        _ => return None,
    })
}

impl Repo {
    pub(super) fn push_branch(&mut self, branch: String, remote: String, w: &mut Window, cx: &mut Context<Self>) {
        let question = format!("Push {branch} to {remote} and set its upstream?");
        self.feedback = Feedback::User;
        self.start("Push branch".into(), Operation::PushBranch(branch, remote), Some(question), w, cx);
    }

    pub(super) fn action(&self, cx: &Context<Self>, title: &'static str, action: Git) -> Stateful<Div> {
        button(cx, title, move |this, w, cx| this.run(title, action.clone(), w, cx))
    }

    pub(super) fn reset_worktree(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let count = self.data.as_ref().map(|d| {
            let mut files = HashSet::new();
            for f in d.status.staged.iter().chain(&d.status.unstaged).chain(&d.status.conflicted) {
                files.insert(f.path.clone());
            }
            files.len()
        }).unwrap_or(0);
        if count == 0 { return; }
        self.reset_confirm = Some(count);
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let _ = view.update_in(cx, |this, w, _| {
                if this.reset_confirm.is_some() { this.reset_focus.focus(w); }
            });
        }).detach();
    }

    pub(super) fn reset_confirm_overlay(&self, count: usize, cx: &Context<Self>) -> impl IntoElement {
        let noun = if count == 1 { "file" } else { "files" };
        let message = format!("{count} {noun} will be discarded.");
        div().id("reset-confirm").absolute().inset_0().flex().items_center().justify_center()
            .occlude()
            .track_focus(&self.reset_focus)
            .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if s.reset_confirm.is_some() && matches!(e.keystroke.key.as_str(), "escape" | "enter") {
                    s.reset_confirm = None;
                    s.focus.focus(w);
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .bg(gpui::rgba(0x00000088))
            .child(col().w(px(420.)).p_5().gap_3().rounded_lg()
                .bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
                .child(plain("Reset the working tree?", TEXT()).text_lg().font_weight(FontWeight::SEMIBOLD))
                .child(div().text_sm().text_color(rgb(DIM())).child(message))
                .child(div().text_sm().text_color(rgb(DIM())).child("This includes staged, unstaged, and untracked changes."))
                .child(row().mt_2().gap_2().justify_end()
                    .child(button(cx, "Cancel", |s, _, cx| {
                        s.reset_confirm = None;
                        cx.notify();
                    }).bg(rgb(ACTIVE())).border_1().border_color(rgb(ACCENT())))
                    .child(button(cx, "Reset", |s, w, cx| {
                        s.reset_confirm = None;
                        s.feedback = Feedback::User;
                        s.start("Discard all".into(), Operation::Run(Git::DiscardAll, false), None, w, cx);
                    }).text_color(rgb(REMOVED())))))
    }

    pub(super) fn run(&mut self, title: &str, action: Git, w: &mut Window, cx: &mut Context<Self>) {
        let question = confirmation(&action);
        self.feedback = Feedback::User;
        self.start(title.into(), Operation::Run(action, false), question, w, cx);
    }

    pub(super) fn run_silent(&mut self, title: &str, action: Git, w: &mut Window, cx: &mut Context<Self>) {
        self.feedback = Feedback::Silent;
        self.start(title.into(), Operation::Run(action, false), None, w, cx);
    }

    pub(super) fn delete_tag_from_remotes(&mut self, name: String, remotes: Vec<String>, w: &mut Window, cx: &mut Context<Self>) {
        if remotes.is_empty() { return; }
        if remotes.len() == 1 {
            self.run("Delete remote tag", Git::TagDeleteRemote { name, remote: remotes[0].clone() }, w, cx);
            return;
        }
        self.run("Delete remote tag", Git::TagDeleteRemotes { name, remotes }, w, cx);
    }

    pub(super) fn undo(&mut self, redo: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(j) = self.journal.as_ref() else { return };
        let name = if redo { j.redo_label() } else { j.undo_label() };
        let Some(name) = name else { return };
        let title = format!("{} {name}", if redo { "Redo" } else { "Undo" });
        let question = format!("{title}? This will change the current repository state.");
        self.feedback = Feedback::User;
        self.start(title, if redo { Operation::Redo } else { Operation::Undo }, Some(question), w, cx);
    }

    pub(super) fn start(&mut self, label: String, op: Operation, question: Option<String>, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.action_confirm.is_some() { return; }
        let guard = Guard::capture(self, &op);
        if let Some(text) = question {
            self.action_confirm = Some(ActionConfirm { message: text, label, op, guard, feedback: self.feedback });
            self.confirm_focus.focus(w);
            cx.notify();
            return;
        }
        self.perform(label, op, guard, w, cx);
    }

    pub(super) fn action_confirm_overlay(&self, cx: &Context<Self>) -> impl IntoElement {
        let message = self.action_confirm.as_ref().map(|c| c.message.clone()).unwrap_or_default();
        div().id("action-confirm").absolute().inset_0().flex().items_center().justify_center()
            .occlude()
            .track_focus(&self.confirm_focus)
            .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if s.action_confirm.is_some() && matches!(e.keystroke.key.as_str(), "escape" | "enter") {
                    s.action_confirm = None;
                    s.focus.focus(w);
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .bg(gpui::rgba(0x00000088))
            .child(col().w(px(420.)).p_5().gap_3().rounded_lg()
                .bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
                .child(plain("Confirm", TEXT()).text_lg().font_weight(FontWeight::SEMIBOLD))
                .child(div().text_sm().text_color(rgb(DIM())).child(message))
                .child(row().mt_2().gap_2().justify_end()
                    .child(button(cx, "Cancel", |s, _, cx| {
                        s.action_confirm = None;
                        cx.notify();
                    }).bg(rgb(ACTIVE())).border_1().border_color(rgb(ACCENT())))
                    .child(button(cx, "Proceed", |s, w, cx| {
                        let Some(pending) = s.action_confirm.take() else { return };
                        s.perform(pending.label, pending.op, pending.guard, w, cx);
                    }).text_color(rgb(REMOVED())))))
    }

    pub(super) fn perform(&mut self, label: String, op: Operation, guard: Option<Guard>, w: &Window, cx: &mut Context<Self>) {
        let Some(mut journal) = self.journal.take() else { return };
        self.cancel_read();
        self.refresh_id += 1;
        self.loading = false;
        self.busy = Some(label.clone());
        self.toast = None;
        let path = self.info.path.clone();
        let committed = matches!(op, Operation::Run(Git::Commit { .. }, _));
        let undo = matches!(op, Operation::Undo);
        let redo = matches!(op, Operation::Redo);
        let fetching = matches!(&op, Operation::Run(Git::Fetch { .. }, _)) || is_fetch_label(&label);
        let push_force = match &op {
            Operation::Run(Git::Push { force, .. }, _) => Some(*force),
            Operation::PushBranch(_, _) => Some(false),
            _ => None,
        };
        let checkout_target = match &op {
            Operation::Run(Git::Checkout { target, .. }, _) => Some(target.clone()),
            _ => None,
        };
        let branch = self.data.as_ref().and_then(|d| d.status.branch.clone()).unwrap_or_default();
        let feedback = self.feedback;
        let pushing = match &op {
            Operation::Run(Git::Push { force, skip_lease }, _) => Some((*force, *skip_lease)),
            _ => None,
        };
        let updates_submodules = matches!(&op, Operation::Run(action, _) if matches!(action,
            Git::Checkout { .. } | Git::Pull { .. } | Git::Merge { .. } | Git::Rebase { .. }
            | Git::RebaseInteractive { .. } | Git::Reset { .. } | Git::OpContinue { .. }
            | Git::OpAbort | Git::CherryPick { .. } | Git::Revert { .. }
            | Git::StashPop { .. } | Git::StashApply { .. }
        ));
        let draft = self.message(cx);
        let expected = self.journal_head.take();
        let job = cx.background_executor().spawn(async move {
            let before = head(&path);
            if before != expected { journal = Journal::new(path.clone()); }
            // Never replay a previous branch's soft reset after a non-journaled HEAD change.
            let reset_history = matches!(op, Operation::Run(
                Git::Reset { .. } | Git::BranchCreate { checkout: true, .. } | Git::PrCheckout { .. }
                | Git::CommitDrop { .. } | Git::StashBranch { .. } | Git::OpContinue { .. }
                | Git::OpAbort | Git::BranchRename { .. }, _));
            let result = guard.map_or(Ok(()), |g| g.validate(&path))
                .and_then(|_| execute(op, &path, label, &mut journal));
            let after = head(&path);
            if after != before && (reset_history || result.is_err()) {
                journal = Journal::new(path);
            }
            (journal, after, result)
        });
        cx.spawn_in(w, async move |view, cx| {
            let (journal, head, result) = job.await;
            let _ = view.update_in(cx, |this, w, cx| {
                this.journal = Some(journal);
                this.journal_head = head;
                let label = this.busy.take().unwrap_or_default();
                match result {
                    Ok(Outcome { output: out, warning }) => {
                        if committed && this.message(cx) == draft {
                            this.set_message("", w, cx);
                            this.amend = false;
                            this.no_verify = false;
                            this.sign = None;
                        }
                        let had_warning = warning.is_some();
                        if let Some(error) = warning {
                            if is_push_rejected(&error) {
                                this.push_stale_lease = error.to_lowercase().contains("stale info");
                                this.push_rejected = Some(error);
                                this.show_toast(if this.push_stale_lease {
                                    "Force push lease stale — fetch or click Force Push (--force)"
                                } else {
                                    "Push rejected — click Force Push in the toolbar to override"
                                }, w, cx);
                            } else if matches!(feedback, Feedback::User) {
                                this.show_error(error, w, cx);
                            } else {
                                eprintln!("{error}");
                            }
                        } else if matches!(feedback, Feedback::User) {
                            if let Some(target) = checkout_target.as_deref() && out.stashed == Some(true) {
                                this.show_toast(checkout_stash_toast(target, out.reapplied == Some(true)), w, cx);
                            } else if let Some(error) = out.stash_error {
                                this.show_toast(error, w, cx);
                            } else if undo || redo {
                                this.show_toast(undo_toast(redo, &label), w, cx);
                            } else if let Some(force) = push_force {
                                this.show_toast(push_toast(force, &branch), w, cx);
                            } else if !fetching {
                                if let Some(text) = success_toast_text(&label, &out.output) {
                                    this.show_toast(text, w, cx);
                                }
                            }
                        }
                        if let Some(url) = out.url.filter(|url| url.starts_with("https://") || url.starts_with("http://")) {
                            cx.open_url(&url);
                        }
                        if this.focus.contains_focused(w, cx) { this.focus.focus(w); }
                        this.jump_head_pending = committed;
                        if !had_warning {
                            this.push_rejected = None;
                            this.push_stale_lease = false;
                        }
                    }
                    Err(e) => {
                        if let Some((force, skip_lease)) = pushing && is_push_rejected(&e.0) {
                            this.push_stale_lease = force && !skip_lease && e.0.to_lowercase().contains("stale info");
                            this.push_rejected = Some(e.0.clone());
                            this.show_toast(if this.push_stale_lease {
                                "Force push lease stale — fetch or click Force Push (--force)"
                            } else {
                                "Push rejected — click Force Push in the toolbar to override"
                            }, w, cx);
                        } else if matches!(feedback, Feedback::User) {
                            this.show_error(e.0, w, cx);
                        } else {
                            eprintln!("{e}", e = e.0);
                        }
                    }
                }
                        this.refresh(w, cx);
                        if let Some(path) = this.open_worktree_after.take() {
                            cx.emit(OpenTab(path));
                        }
                        if updates_submodules { this.maybe_update_submodules(w, cx); }
            });
        }).detach();
        cx.notify();
    }

    fn maybe_update_submodules(&mut self, w: &Window, cx: &mut Context<Self>) {
        if !crate::prefs::get().auto_update_submodules { return; }
        let path = self.info.path.clone();
        cx.spawn_in(w, async move |view, cx| {
            let has = cx.background_executor().spawn(async move {
                Repository::open(path).ok().and_then(|repo| leviathan_core::extras::submodules(&repo).ok())
                    .is_some_and(|list| !list.submodules.is_empty())
            }).await;
            if !has { return; }
            let _ = view.update_in(cx, |this, w, cx| {
                if this.busy.is_none() {
                    this.run_silent("Update submodules", Git::SubmoduleUpdate { sub: None }, w, cx);
                }
            });
        }).detach();
    }

    pub(super) fn message(&self, cx: &App) -> String {
        format!("{}\n\n{}", self.summary.read(cx).value(), self.description.read(cx).value()).trim().into()
    }

    pub(super) fn set_message(&mut self, message: &str, w: &mut Window, cx: &mut Context<Self>) {
        let (subject, body) = message.split_once('\n').unwrap_or((message, ""));
        self.summary.update(cx, |s, cx| s.set_value(subject.to_owned(), w, cx));
        self.description.update(cx, |s, cx| s.set_value(body.trim().to_owned(), w, cx));
    }

    pub(super) fn commit(&mut self, push: bool, w: &mut Window, cx: &mut Context<Self>) {
        let action = Git::Commit {
            message: self.message(cx), amend: self.amend, no_verify: self.no_verify, sign: self.sign,
        };
        let question = confirmation(&action);
        self.feedback = Feedback::User;
        self.start(if push { "Commit & push" } else { "Commit" }.into(), Operation::Run(action, push), question, w, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{changes, diff, execute, ops, snapshot, Filter, Git, Guard, Journal, Operation, Repository};
    use std::{fs, process::Command};

    #[test]
    fn clone_stage_commit_undo_redo_push() {
        let temp = tempfile::tempdir().unwrap();
        let remote = temp.path().join("remote.git");
        let clone = temp.path().join("clone");
        let bare = Repository::init_bare(&remote).unwrap();
        let info = crate::workspace::Open::Clone(remote.to_str().unwrap().into(), clone.to_str().unwrap().into()).run().unwrap();
        let mut journal = Journal::new(info.path.clone());
        for (key, value) in [("user.name", "Tester"), ("user.email", "test@example.org"), ("commit.gpgsign", "false")] {
            assert!(Command::new("git").current_dir(&clone).args(["config", key, value]).status().unwrap().success());
        }
        for message in ["first", "second"] {
            fs::write(clone.join("note.txt"), message).unwrap();
            execute(Operation::Run(Git::StageAll, false), &info.path, "Stage".into(), &mut journal).unwrap();
            let commit = Git::Commit { message: message.into(), amend: false, no_verify: false, sign: None };
            execute(Operation::Run(commit, false), &info.path, "Commit".into(), &mut journal).unwrap();
        }
        execute(Operation::Undo, &info.path, String::new(), &mut journal).unwrap();
        assert_eq!(snapshot(&info.path, 50, &Filter::default()).unwrap().status.staged.len(), 1);
        execute(Operation::Redo, &info.path, String::new(), &mut journal).unwrap();
        execute(Operation::Run(Git::Push { force: false, skip_lease: false }, false), &info.path, "Push".into(), &mut journal).unwrap();
        let data = snapshot(&info.path, 50, &Filter::default()).unwrap();
        assert_eq!(data.graph.rows.len(), 2);
        let branch = data.status.branch.unwrap();
        assert_eq!(bare.refname_to_id(&format!("refs/heads/{branch}")).unwrap().to_string(), data.graph.rows[0].id);

        let linked = temp.path().join("other worktree");
        Git::WorktreeAdd {
            dest: linked.to_string_lossy().into(), target: Some("HEAD".into()), new_branch: Some("topic".into()),
            detach: false, no_track: false,
        }.run(&info.path).unwrap();
        let other = ops::open_repo(linked.to_str().unwrap()).unwrap();
        assert_eq!(info.common_git_dir, other.common_git_dir);
        let snapshot = snapshot(&other.path, 50, &Filter::default()).unwrap();
        assert_eq!(snapshot.trees.len(), 2);
        assert_eq!(snapshot.status.branch.as_deref(), Some("topic"));
    }

    #[test]
    fn stale_patch_cannot_apply_to_a_different_change() {
        let temp = tempfile::tempdir().unwrap();
        let repo = Repository::init(temp.path()).unwrap();
        let path = temp.path().to_str().unwrap();
        let file = temp.path().join("new.txt");
        fs::write(&file, "first change\n").unwrap();
        let patch = diff::workdir_diff(&repo, "new.txt", false, true, false, false).unwrap();
        let guard = || Guard::Patch("new.txt".into(), false, changes::version(&patch));
        guard().validate(path).unwrap();
        fs::write(&file, "different change\n").unwrap();
        assert!(guard().validate(path).is_err());
    }
}
