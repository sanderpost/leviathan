use super::*;
use leviathan_core::{extras, forge, reflog};

mod editors;
use editors::{Merge, Plan};

pub(super) enum Menu {
    Pull,
    Help,
    Branch(refs::BranchInfo),
    Remote(refs::RemoteInfo),
    Tag(refs::TagInfo),
    Stash(refs::StashInfo),
    Tree(worktree::WorktreeInfo),
    Commit(String, Option<String>),
    Conflict(String),
    Settings,
}

pub(super) enum Screen {
    Main,
    Menu(Menu),
    Form(Form),
    Blame(String, insight::BlameResult),
    History(String, insight::HistoryResult),
    Reflog(String, reflog::ReflogResult),
    Restore(String, Vec<String>),
    Modules(extras::SubmoduleList),
    Lfs(extras::LfsInfo),
    Requests(forge::PullRequestList, String),
    Merge(Merge),
    Plan(Plan),
}

type Submit = Box<dyn Fn(&[String], usize) -> Git>;
pub(super) struct Form {
    title: String,
    fields: Vec<(&'static str, Entity<InputState>)>,
    choices: &'static [&'static str],
    submit: Option<Submit>,
}

pub(super) fn optional(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.into())
}

impl Repo {
    pub(super) fn menu(&mut self, menu: Menu, w: &mut Window) {
        self.cancel_read();
        self.screen = Screen::Menu(menu);
        self.focus.focus(w);
    }

    pub(super) fn form(&mut self, title: &str, fields: &[(&'static str, &str)], choices: &'static [&'static str],
        submit: impl Fn(&[String], usize) -> Git + 'static, w: &mut Window, cx: &mut Context<Self>) {
        self.cancel_read();
        let fields: Vec<_> = fields.iter().map(|&(hint, value)| {
            (hint, input(cx, w, hint, value, if hint.starts_with("Description") { 5 } else { 1 }))
        }).collect();
        fields[0].1.update(cx, |s, cx| s.focus(w, cx));
        self.screen = Screen::Form(Form { title: title.into(), fields, choices, submit: Some(Box::new(submit)) });
    }

    fn submit(&mut self, choice: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Screen::Form(form) = &self.screen else { return };
        let mut args = vec![];
        for (hint, field) in &form.fields {
            let value = field.read(cx).value().trim().to_owned();
            if value.is_empty() && !hint.contains("optional") {
                self.notice = Some((format!("Missing: {hint}"), AMBER()));
                return;
            }
            if value.starts_with('-') && !hint.starts_with("Description") && !hint.starts_with("Message") {
                self.notice = Some((format!("{hint} cannot start with a dash"), AMBER()));
                return;
            }
            args.push(value);
        }
        if let Some(submit) = &form.submit {
            if form.title == "Add worktree" && choice == 1 {
                self.open_worktree_after = Some(args[0].clone());
            }
            self.run(form.choices[choice], submit(&args, choice), w, cx);
        } else {
            self.compare(args[0].clone(), args[1].clone(), w, cx);
        }
    }

    pub(super) fn compare_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let from = self.selected_id.clone().unwrap_or_else(|| "HEAD~1".into());
        self.cancel_read();
        self.screen = Screen::Form(Form {
            title: "Compare two revisions".into(), choices: &["Compare"], submit: None,
            fields: vec![("From", input(cx, w, "From", &from, 1)), ("To", input(cx, w, "To", "HEAD", 1))],
        });
    }

    pub(super) fn edit_commit_message(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        self.read("Reading commit", w, cx, move |r| diff::commit_detail(r, &id), |s, detail, w, cx| {
            let body = detail.message.strip_prefix(&detail.summary).unwrap_or("").trim().to_string();
            s.form("Edit Commit Message", &[("Summary", &detail.summary), ("Description (optional)", &body)], &["Save Message"],
                |v, _| {
                    let message = if v[1].is_empty() { v[0].clone() } else { format!("{}\n\n{}", v[0], v[1]) };
                    Git::Commit { message, amend: true, no_verify: false, sign: None }
                }, w, cx);
        });
    }

    pub(super) fn new_branch(&mut self, start: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.form("Create branch", &[("Name", ""), ("Start revision", start)], &["Create & checkout", "Create"],
            |v, i| Git::BranchCreate { name: v[0].clone(), start: Some(v[1].clone()), checkout: i == 0 }, w, cx);
    }

    pub(super) fn new_tag(&mut self, target: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.new_tag_ex(target, false, w, cx);
    }

    pub(super) fn new_tag_ex(&mut self, target: &str, annotated: bool, w: &mut Window, cx: &mut Context<Self>) {
        if annotated {
            self.form("Create annotated tag", &[("Name", ""), ("Target", target), ("Message", "")], &["Create tag"],
                |v, _| Git::TagCreate { name: v[0].clone(), target: v[1].clone(), message: Some(v[2].clone()) }, w, cx);
        } else {
            self.form("Create tag", &[("Name", ""), ("Target", target), ("Message (optional, creates annotated tag)", "")], &["Create tag"],
                |v, _| Git::TagCreate { name: v[0].clone(), target: v[1].clone(), message: optional(&v[2]) }, w, cx);
        }
    }

    pub(super) fn apply_patch(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.form("Apply patch", &[("Patch path", "")], &["Apply patch"],
            |v, _| Git::PatchApply { file: v[0].clone() }, w, cx);
    }

    pub(super) fn open_requests(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.read("Loading requests", w, cx,
            |r| Ok((forge::list(r)?, forge::default_base(r)?.base)),
            |s, (requests, base), _, _| {
                s.requests = requests.prs.iter().filter(|p| p.cross != Some(true))
                    .map(|p| (p.head.clone(), p.number)).collect();
                s.screen = Screen::Requests(requests, base);
            });
    }

    pub(super) fn open_modules(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.read("Loading submodules", w, cx, extras::submodules,
            |s, modules, _, _| s.screen = Screen::Modules(modules));
    }

    pub(super) fn open_lfs(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.read("Loading LFS", w, cx, |r| extras::lfs_info(&ops::workdir(r)?),
            |s, info, _, _| s.screen = Screen::Lfs(info));
    }

    pub(super) fn create_pr_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.read("Loading request form", w, cx, |r| Ok(forge::default_base(r)?.base),
            |s, base, w, cx| {
                s.form("Push and open request",
                    &[("Title", ""), ("Target branch", &base), ("Description (optional)", "")],
                    &["Push & create", "Push & create draft"],
                    |v, i| Git::PrCreate { title: v[0].clone(), body: v[2].clone(), base: v[1].clone(), draft: i == 1 }, w, cx);
            });
    }

    pub(super) fn stash(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.form("Stash changes", &[("Message (optional)", "")], &["Stash tracked", "Include untracked"],
            |v, i| Git::StashSave { message: v[0].clone(), untracked: i == 1 }, w, cx);
    }

    pub(super) fn add_remote(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.form("Add remote", &[("Name", "origin"), ("URL", "")], &["Add remote"],
            |v, _| Git::RemoteAdd { name: v[0].clone(), url: v[1].clone() }, w, cx);
    }

    fn suggested_worktree_dest(&self, slug: &str) -> String {
        let main = self.data.as_ref()
            .and_then(|d| d.trees.iter().find(|t| t.is_main).map(|t| t.path.clone()))
            .unwrap_or_else(|| self.info.path.clone());
        let slug = slug.replace('/', "__").replace(' ', "-");
        let slug = if slug.is_empty() { "worktree".into() } else { slug };
        format!("{main}.worktrees/{slug}")
    }

    pub(super) fn add_tree_from(&mut self, start: &str, w: &mut Window, cx: &mut Context<Self>) {
        let dest = self.suggested_worktree_dest(start);
        self.form("Add worktree", &[("Destination", &dest), ("Start revision / existing branch", start), ("New branch (optional)", "")],
            &["Add worktree", "Add and open", "Detach HEAD", "Add without tracking"], |v, i| Git::WorktreeAdd {
                dest: v[0].clone(), target: optional(&v[1]), new_branch: if i == 2 { None } else { optional(&v[2]) },
                detach: i == 2, no_track: i == 3,
            }, w, cx);
    }

    pub(super) fn add_tree(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.add_tree_from("HEAD", w, cx);
    }

    fn branch_menu(&self, b: &refs::BranchInfo, cx: &Context<Self>) -> Div {
        let branch = b.clone();
        let id = b.target.clone();
        let mut panel = col().gap_2().child(plain(b.full_name.clone(), GREEN()).text_xl())
            .child(row().child(button(cx, if b.worktree_path.is_some() { "Open worktree" } else { "Checkout" },
                move |s, w, cx| s.checkout(&branch, w, cx)))
                .child(button(cx, "Create branch here", move |s, w, cx| s.new_branch(&id, w, cx))));
        let mut filters = row();
        for title in ["Solo", "Hide", "Pin"] {
            let name = b.full_name.clone();
            filters = filters.child(button(cx, title, move |s, w, cx| {
                match title {
                    "Solo" => { s.filter.exclude.clear(); s.filter.include = vec![name.clone()]; }
                    "Hide" => { s.filter.include.clear(); s.filter.exclude.push(name.clone()); }
                    _ => s.filter.pin = Some(name.clone()),
                }
                s.results = None;
                s.back(w);
                s.refresh(w, cx);
            }));
        }
        panel = panel.child(heading("GRAPH")).child(filters);
        if !b.is_head {
            let mut merge = row().flex_wrap();
            for (title, mode) in [("Merge", "default"), ("FF only", "ff-only"), ("No FF", "no-ff"), ("Squash", "squash")] {
                merge = merge.child(self.action(cx, title, Git::Merge { target: b.name.clone(), mode: mode.into(), delete_orig: crate::prefs::delete_orig() }));
            }
            panel = panel.child(heading("INTEGRATE INTO CURRENT BRANCH"))
                .child(merge.child(self.action(cx, "Rebase onto", Git::Rebase { onto: b.name.clone() })));
        }
        if b.remote.is_none() {
            let old = b.name.clone();
            let name = old.clone();
            let upstream = b.upstream.clone().unwrap_or_else(|| format!("origin/{name}"));
            let full = b.full_name.clone();
            panel = panel.child(heading("LOCAL BRANCH")).child(row()
                .child(button(cx, "Rename", move |s, w, cx| {
                    let old = old.clone();
                    s.form("Rename branch", &[("New name", &old.clone())], &["Rename"],
                        move |v, _| Git::BranchRename { old: old.clone(), new: v[0].clone() }, w, cx);
                }))
                .child(button(cx, "Upstream", move |s, w, cx| {
                    let name = name.clone();
                    s.form("Set upstream", &[("Remote branch", &upstream)], &["Set upstream"],
                        move |v, _| Git::BranchUpstream { name: name.clone(), upstream: v[0].clone() }, w, cx);
                }))
                .child(button(cx, "Reflog", move |s, w, cx| s.reflog(full.clone(), w, cx))));
        }
        if !b.is_head {
            let mut delete = row().child(self.action(cx, if b.remote.is_some() { "Delete remote branch" } else { "Delete branch" },
                Git::BranchDelete { name: b.name.clone(), remote: b.remote.clone(), force: false }).text_color(rgb(RED())));
            if b.remote.is_none() {
                delete = delete.child(self.action(cx, "Force delete", Git::BranchDelete { name: b.name.clone(), remote: None, force: true }).text_color(rgb(RED())));
                if let Some(upstream) = &b.upstream && let Some((remote, _)) = upstream.split_once('/') {
                    delete = delete.child(self.action(cx, "Delete local & upstream", Git::BranchDeleteBoth {
                        local: b.name.clone(), remote: remote.into(), remote_branch: upstream.clone(), force: false,
                    }).text_color(rgb(RED())));
                }
            }
            panel = panel.child(delete);
        }
        panel
    }

    fn menu_view(&self, menu: &Menu, cx: &Context<Self>) -> Div {
        let panel = col().gap_3();
        match menu {
            Menu::Pull => panel.child(heading("PULL FROM UPSTREAM")).child(row()
                .child(self.action(cx, "Merge", Git::Pull { mode: "merge".into() }))
                .child(self.action(cx, "Fast-forward only", Git::Pull { mode: "ff-only".into() }))
                .child(self.action(cx, "Rebase", Git::Pull { mode: "rebase".into() }))),
            Menu::Help => panel.child(heading("KEYBOARD"))
                .child(plain("Ctrl / ⌘  +  O  open    T  new tab    W  close tab    R  refresh    F  search", DIM()))
                .child(plain("Ctrl / ⌘  +  Enter  commit    Shift + Enter  commit & push    S  save & resolve", DIM()))
                .child(plain("Ctrl / ⌘  +  click to compare commits    ↑ ↓ navigate    Esc  back", DIM())),
            Menu::Branch(b) => self.branch_menu(b, cx),
            Menu::Remote(r) => {
                let remote = r.clone();
                panel.child(plain(r.name.clone(), BLUE())).child(plain(r.url.clone().unwrap_or_default(), TEXT()))
                    .child(row().child(self.action(cx, "Fetch & prune", Git::Fetch { remote: Some(r.name.clone()), prune: crate::prefs::prune() }))
                        .child(button(cx, "Edit URL", move |s, w, cx| {
                            let name = remote.name.clone();
                            s.form("Edit remote URL", &[("URL", remote.url.as_deref().unwrap_or(""))], &["Save"],
                                move |v, _| Git::RemoteSetUrl { name: name.clone(), url: v[0].clone() }, w, cx);
                        }))
                        .child(self.action(cx, "Remove remote", Git::RemoteRemove { name: r.name.clone() })))
            }
            Menu::Tag(tag) => {
                let id = tag.target.clone();
                let mut panel = panel.child(plain(tag.name.clone(), AMBER())).child(row()
                    .child(button(cx, "View commit", move |s, w, cx| s.inspect(id.clone(), false, w, cx)))
                    .child(self.action(cx, "Delete local tag", Git::TagDelete { name: tag.name.clone() })));
                for remote in self.data.iter().flat_map(|d| &d.refs.remotes) {
                    panel = panel.child(row().id(SharedString::from(remote.name.clone())).child(plain(remote.name.clone(), TEXT()))
                        .child(self.action(cx, "Push tag", Git::TagPush { name: tag.name.clone(), remote: remote.name.clone() }))
                        .child(self.action(cx, "Delete remote tag", Git::TagDeleteRemote { name: tag.name.clone(), remote: remote.name.clone() })));
                }
                panel
            }
            Menu::Stash(st) => {
                let index = st.index as u64;
                let id = st.target.clone();
                panel.child(plain(st.message.clone(), TEXT())).child(row()
                    .child(button(cx, "Inspect", move |s, w, cx| s.inspect(id.clone(), false, w, cx)))
                    .child(self.action(cx, "Apply", Git::StashApply { index }))
                    .child(self.action(cx, "Pop", Git::StashPop { index }))
                    .child(button(cx, "Create branch", move |s, w, cx| s.form("Branch from stash", &[("Branch name", "")], &["Create"],
                        move |v, _| Git::StashBranch { name: v[0].clone(), index }, w, cx)))
                    .child(self.action(cx, "Drop", Git::StashDrop { index })))
            }
            Menu::Tree(t) => {
                let path = t.path.clone();
                let target = path.clone();
                let mut panel = panel.child(plain(path.clone(), BLUE()))
                    .child(plain(t.lock_reason.clone().or(t.prunable_reason.clone()).unwrap_or_default(), AMBER()))
                    .child(button(cx, "Open in tab", move |s, w, cx| { s.back(w); cx.emit(OpenTab(path.clone())); }));
                if !t.is_main {
                    panel = panel.child(if t.locked { self.action(cx, "Unlock", Git::WorktreeUnlock { target }) }
                        else { button(cx, "Lock…", move |s, w, cx| {
                            let target = target.clone();
                            s.form("Lock worktree", &[("Reason (optional)", "")], &["Lock"],
                                move |v, _| Git::WorktreeLock { target: target.clone(), reason: optional(&v[0]) }, w, cx);
                        }) });
                    if !t.is_current {
                        let mut actions = row().flex_wrap();
                        for (name, force, delete_branch) in [("Remove", false, false), ("Remove & delete branch", false, true),
                            ("Force remove", true, false), ("Force remove & delete branch", true, true)] {
                            actions = actions.child(self.action(cx, name, Git::WorktreeRemove { target: t.path.clone(), force, delete_branch }).text_color(rgb(RED())));
                        }
                        panel = panel.child(actions);
                    }
                }
                panel
            }
            Menu::Commit(id, base) => {
                let branch = id.clone();
                let tag = id.clone();
                let patch = id.clone();
                let base = base.clone();
                let mut reset = row();
                for mode in ["soft", "mixed", "hard"] {
                    reset = reset.child(self.action(cx, mode, Git::Reset { target: id.clone(), mode: mode.into() }));
                }
                panel.child(plain(id.clone(), BLUE()))
                    .child(row().child(self.action(cx, "Checkout detached", Git::Checkout { target: id.clone(), remote: false, auto_stash: true }))
                        .child(button(cx, "Branch", move |s, w, cx| s.new_branch(&branch, w, cx)))
                        .child(button(cx, "Tag", move |s, w, cx| s.new_tag(&tag, w, cx)))
                        .child(button(cx, "Export patch", move |s, w, cx| {
                            let id = patch.clone();
                            s.form("Export commit patch", &[("Destination", "")], &["Export"],
                                move |v, _| Git::PatchCreate { id: id.clone(), dest: v[0].clone() }, w, cx);
                        })))
                    .child(row().flex_wrap()
                        .child(self.action(cx, "Cherry-pick", Git::CherryPick { id: id.clone(), no_commit: false }))
                        .child(self.action(cx, "Cherry-pick without commit", Git::CherryPick { id: id.clone(), no_commit: true }))
                        .child(self.action(cx, "Revert", Git::Revert { id: id.clone(), no_commit: false }))
                        .child(self.action(cx, "Revert without commit", Git::Revert { id: id.clone(), no_commit: true })))
                    .child(heading("REWRITE HISTORY"))
                    .child(row().child(button(cx, "Interactive rebase from here", move |s, w, cx| s.plan(base.clone(), w, cx)))
                        .child(self.action(cx, "Drop commit", Git::CommitDrop { id: id.clone() }).text_color(rgb(RED()))))
                    .child(heading("RESET TO COMMIT")).child(reset)
            }
            Menu::Settings => panel.child(heading("APPEARANCE"))
                .child(row()
                    .child(button(cx, if self.compact { "Compact graph: on" } else { "Compact graph: off" },
                        |s, _, _| s.compact = !s.compact))
                    .child(button(cx, if self.highlight { "Syntax highlighting: on" } else { "Syntax highlighting: off" },
                        |s, _, _| s.highlight = !s.highlight))
                    .child(button(cx, if self.tree { "File view: tree" } else { "File view: path" },
                        |s, _, _| s.tree = !s.tree)))
                .child(plain("These options apply to this window only.", DIM())),
            Menu::Conflict(file) => {
                let edit = file.clone();
                panel.child(plain(file.clone(), TEXT())).child(row()
                    .child(button(cx, "Merge editor", move |s, w, cx| s.merge_editor(edit.clone(), w, cx)))
                    .child(self.action(cx, "Ours", Git::ConflictTake { file: file.clone(), side: "ours".into(), delete_orig: crate::prefs::delete_orig() }))
                    .child(self.action(cx, "Theirs", Git::ConflictTake { file: file.clone(), side: "theirs".into(), delete_orig: crate::prefs::delete_orig() }))
                    .child(self.action(cx, "Mark resolved", Git::Stage { files: vec![file.clone()] })))
            }
        }
    }

    pub(super) fn blame(&mut self, file: String, w: &Window, cx: &mut Context<Self>) {
        let path = file.clone();
        let highlight = self.highlight;
        self.read("Loading blame", w, cx, move |r| insight::blame(r, &path, highlight),
            move |s, data, _, _| s.screen = Screen::Blame(file, data));
    }

    pub(super) fn file_history(&mut self, file: String, w: &Window, cx: &mut Context<Self>) {
        let path = file.clone();
        self.read("Loading history", w, cx, move |r| insight::file_history(&ops::workdir(r)?, &path, 500),
            move |s, data, _, _| s.screen = Screen::History(file, data));
    }

    pub(super) fn reflog(&mut self, name: String, w: &Window, cx: &mut Context<Self>) {
        let target = name.clone();
        let limit = self.reflog_limit;
        self.read("Loading reflog", w, cx, move |r| reflog::entries(r, &target, limit),
            move |s, data, _, _| s.screen = Screen::Reflog(name, data));
    }

    pub(super) fn sheet_overlay(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut card = col().w(px(520.)).max_h(px(560.)).p_5().gap_3().rounded_lg()
            .bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg();
        match &self.screen {
            Screen::Form(form) => {
                card = card.child(plain(form.title.clone(), TEXT()).text_xl().font_weight(FontWeight::SEMIBOLD));
                for (hint, field) in &form.fields {
                    card = card.child(heading(*hint)).child(Input::new(field));
                }
                let mut choices = row().mt_2().gap_2();
                choices = choices.child(button(cx, "Cancel", |s, w, _| s.back(w)));
                for (i, title) in form.choices.iter().enumerate() {
                    choices = choices.child(button(cx, *title, move |s, w, cx| s.submit(i, w, cx)).text_color(rgb(GREEN())));
                }
                card = card.child(choices);
            }
            Screen::Menu(menu) => {
                card = card.child(self.menu_view(menu, cx));
                card = card.child(row().child(button(cx, "Close", |s, w, _| s.back(w))));
            }
            _ => {}
        }
        div().id("sheet-overlay").absolute().inset_0().flex().items_center().justify_center()
            .occlude()
            .bg(gpui::rgba(0x00000088))
            .child(card)
    }

    pub(super) fn tool_view(&self, cx: &Context<Self>) -> Div {
        let mut root = col().flex_1().child(bar().child(button(cx, "‹ Back", |s, w, _| s.back(w)))
            .child(label(self.info.name.clone(), DIM())));
        let mut body = col().gap_2().p_6();
        match &self.screen {
            Screen::Main => unreachable!(),
            Screen::Menu(menu) => body = body.child(self.menu_view(menu, cx)),
            Screen::Form(form) => {
                body = body.child(plain(form.title.clone(), TEXT()).text_xl());
                for (hint, field) in &form.fields {
                    body = body.child(heading(*hint)).child(Input::new(field));
                }
                let mut choices = row().mt_3();
                for (i, title) in form.choices.iter().enumerate() {
                    choices = choices.child(button(cx, *title, move |s, w, cx| s.submit(i, w, cx)).text_color(rgb(GREEN())));
                }
                body = body.child(choices);
            }
            Screen::Merge(editor) => return root.child(self.editor_view(editor, cx)),
            Screen::Plan(plan) => return root.child(self.plan_view(plan, cx)),
            Screen::Blame(file, blame) => {
                let diff_file = file.clone();
                let hist_file = file.clone();
                root = root.child(bar().child(label(format!("Blame · HEAD · {file}"), BLUE()).flex_1())
                    .child(button(cx, "Blame", |_, _, _| {}).bg(rgb(ACTIVE())).text_color(rgb(ACCENT())))
                    .child(button(cx, "Diff View", move |s, w, cx| s.show_patch(Source::Commit(s.data.as_ref().and_then(|d| d.status.head_id.clone()).unwrap_or_else(|| "HEAD".into())), diff_file.clone(), w, cx)))
                    .child(button(cx, "History", move |s, w, cx| s.file_history(hist_file.clone(), w, cx)))
                    .child(label(format!("{} lines · {} hunks", blame.lines.len(), blame.hunks.len()), DIM()).text_xs()));
                return root.child(uniform_list("blame", blame.lines.len(), cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                    let Screen::Blame(_, data) = &s.screen else { return vec![] };
                    range.map(|i| {
                        let index = data.hunks.partition_point(|h| h.start_line <= i + 1).saturating_sub(1);
                        let mut line = row().id(i).h(px(22.)).px_2();
                        if let Some(h) = data.hunks.get(index) {
                            let id = h.id.clone();
                            let days = ((chrono::Utc::now().timestamp() - h.time) / 86400).max(0) as f32;
                            let heat = (1. - (days / 365.).min(1.)) * 0.28;
                            let first = h.start_line == i + 1;
                            line = line.cursor_pointer().bg(rgb(mix(SURFACE(), lane(index), heat)))
                                .hover(|s| s.bg(rgb(HOVER())))
                                .on_click(cx.listener(move |s, _, w, cx| s.inspect(id.clone(), false, w, cx)))
                                .child(div().w(px(3.)).h_full().flex_none().bg(rgb(lane(index))))
                                .child(label(if first { h.short_id.clone() } else { String::new() }, ACCENT()).w(px(62.)).flex_none().font_family(mono_font()).text_xs())
                                .child(label(if first { h.author.clone() } else { String::new() }, TEXT()).w(px(110.)).flex_none().text_xs())
                                .child(label(if first { ago(h.time) } else { String::new() }, DIM()).w(px(64.)).flex_none().text_xs())
                                .child(label(if first { h.summary.clone() } else { String::new() }, DIM()).w(px(220.)).flex_none().text_xs());
                        }
                        line.child(label(format!("{}", i+1), MUTED()).w(px(44.)).flex_none().text_xs())
                            .child(changes::code(&data.lines[i], data.spans.as_ref().and_then(|v| v.get(i)).map(Vec::as_slice)))
                    }).collect::<Vec<_>>()
                })).with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained).flex_1());
            }
            Screen::History(file, data) => {
                let blame_file = file.clone();
                let diff_file = file.clone();
                body = body.child(row().gap_1()
                    .child(button(cx, "Blame", move |s, w, cx| s.blame(blame_file.clone(), w, cx)))
                    .child(button(cx, "Diff View", move |s, w, cx| s.show_patch(Source::Commit(s.selected_id.clone().unwrap_or_else(|| "HEAD".into())), diff_file.clone(), w, cx)))
                    .child(button(cx, "History", |_, _, _| {}).bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))));
                body = body.child(heading(format!("File history · {file} · {} revisions", data.entries.len())));
                for (i, entry) in data.entries.iter().enumerate() {
                    let id = entry.id.clone();
                    let file = file.clone();
                    let jump = entry.id.clone();
                    let copy = entry.id.clone();
                    let hist = row().id(("hist", i)).flex_none().h(px(36.)).px_2().gap_2().rounded_md()
                        .cursor_pointer().hover(|s| s.bg(rgb(HOVER())))
                        .child(div().size(px(22.)).rounded_full().bg(rgb(lane(entry.author.len()))).flex().items_center().justify_center()
                            .child(label(initials(&entry.author), NODE_INK()).text_xs().font_weight(FontWeight::BOLD)))
                        .child(col().flex_1()
                            .child(label(entry.summary.clone(), TEXT()).text_sm())
                            .child(label(format!("{} · {} · {}", entry.author, ago(entry.time), entry.short_id), DIM()).text_xs()))
                        .child(button(cx, "Show in Graph", move |s, w, cx| s.inspect(jump.clone(), false, w, cx)))
                        .child(button(cx, "Copy SHA", move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            let (id, file) = (id.clone(), file.clone());
                            s.read("Reading revision", w, cx, move |r| diff::commit_detail(r, &id), move |s, detail, w, cx| {
                                let path = detail.files.iter().find(|f| f.path == file || f.old_path.as_ref() == Some(&file))
                                    .or_else(|| (detail.files.len() == 1).then(|| &detail.files[0]))
                                    .map(|f| f.path.clone());
                                s.changes(w);
                                let id = detail.id.clone();
                                s.selected_id = Some(id.clone());
                                s.selection = Selection::Commit(detail);
                                if let Some(path) = path { s.show_patch(Source::Commit(id), path, w, cx); }
                            });
                        }));
                    body = body.child(hist);
                }
            }
            Screen::Reflog(name, log) => {
                let current = name.clone();
                body = body.child(heading(format!("Reflog · {name} · {} entries", log.total)));
                let mut refs = row().gap_1().flex_wrap();
                refs = refs.child(button(cx, "HEAD", |s, w, cx| { s.reflog_limit = 500; s.reflog("HEAD".into(), w, cx); })
                    .when(current == "HEAD", |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))));
                if let Some(data) = &self.data {
                    for branch in &data.refs.local {
                        let full = branch.full_name.clone();
                        let on = current == full;
                        refs = refs.child(button(cx, branch.name.clone(), move |s, w, cx| {
                            s.reflog_limit = 500;
                            s.reflog(full.clone(), w, cx);
                        }).when(on, |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))));
                    }
                }
                body = body.child(refs);
                for entry in &log.entries {
                    let id = entry.target.clone();
                    let restore = id.clone();
                    let branch = id.clone();
                    let tag = id.clone();
                    let checkout = id.clone();
                    let cherry = id.clone();
                    let reset_soft = id.clone();
                    let reset_mixed = id.clone();
                    let reset_hard = id.clone();
                    let compare_head = id.clone();
                    let compare_prev = entry.previous.clone();
                    let copy_sha = id.clone();
                    let copy_ref = format!("{name}@{{{}}}", entry.index);
                    let recovery = entry.previous.clone().and_then(|prev| {
                        if entry.message.starts_with("reset:") { Some(("Recover Pre-Reset State…", prev)) }
                        else if entry.message.starts_with("commit (amend):") { Some(("Recover Original Commit…", prev)) }
                        else if entry.message.starts_with("rebase (start):") || entry.message.starts_with("rebase (finish): refs/heads/") {
                            Some(("Recover Pre-Rebase Tip…", prev))
                        } else { None }
                    });
                    let switch_back = entry.message.strip_prefix("checkout: moving from ").and_then(|rest| {
                        rest.split_once(" to ").map(|(from, _)| from.to_string())
                    }).filter(|from| self.data.as_ref().is_some_and(|d| d.refs.local.iter().any(|b| !b.is_head && b.name == *from)));
                    let mut line = row().id(entry.index).flex_none().flex_wrap().gap_1()
                        .child(label(format!("{}  {}  {}  {}", &id[..id.len().min(7)], date(entry.timestamp), entry.actor, entry.message),
                            if entry.unreachable { AMBER() } else { TEXT() }).flex_1())
                        .when(self.data.as_ref().and_then(|d| d.status.head_id.as_deref()) == Some(entry.target.as_str()), |s| s.child(label("HEAD", ACCENT()).text_xs()))
                        .when(entry.message.starts_with("commit (amend):") || entry.message.starts_with("rebase (finish):"), |s| s.child(label("Rewritten", MODIFIED()).text_xs()))
                        .when(!entry.available, |s| s.child(label("Unavailable", DIM()).text_xs()))
                        .when(entry.unreachable, |s| s.child(label("Unreachable", AMBER()).text_xs()));
                    if entry.available {
                        let view_id = id.clone();
                        line = line
                            .child(button(cx, "View", move |s, w, cx| s.inspect(view_id.clone(), false, w, cx)))
                            .child(button(cx, "Branch", move |s, w, cx| s.new_branch(&branch, w, cx)))
                            .child(button(cx, "Tag", move |s, w, cx| s.new_tag(&tag, w, cx)))
                            .child(button(cx, "Checkout", move |s, w, cx| s.run("Checkout", Git::Checkout { target: checkout.clone(), remote: false, auto_stash: true }, w, cx)))
                            .child(button(cx, "Cherry-pick", move |s, w, cx| s.run("Cherry-pick", Git::CherryPick { id: cherry.clone(), no_commit: false }, w, cx)))
                            .child(button(cx, "Compare HEAD", move |s, w, cx| s.compare(compare_head.clone(), "HEAD".into(), w, cx)))
                            .child(button(cx, "Soft", move |s, w, cx| s.run("Reset", Git::Reset { target: reset_soft.clone(), mode: "soft".into() }, w, cx)))
                            .child(button(cx, "Mixed", move |s, w, cx| s.run("Reset", Git::Reset { target: reset_mixed.clone(), mode: "mixed".into() }, w, cx)))
                            .child(button(cx, "Hard", move |s, w, cx| s.run("Reset", Git::Reset { target: reset_hard.clone(), mode: "hard".into() }, w, cx)))
                            .child(button(cx, "Restore files", move |s, w, cx| {
                                let (id, target) = (restore.clone(), restore.clone());
                                s.read("Listing files", w, cx, move |r| reflog::files(r, &target),
                                    move |s, files, _, _| s.screen = Screen::Restore(id, files));
                            }));
                    }
                    if let Some(prev) = compare_prev {
                        line = line.child(button(cx, "Compare previous", move |s, w, cx| s.compare(prev.clone(), id.clone(), w, cx)));
                    }
                    if let Some((title, prev)) = recovery {
                        line = line.child(button(cx, title, move |s, w, cx| s.new_branch(&prev, w, cx)));
                    }
                    if let Some(from) = switch_back {
                        line = line.child(button(cx, format!("Switch Back to {from}"), move |s, w, cx| {
                            s.run("Checkout", Git::Checkout { target: from.clone(), remote: false, auto_stash: true }, w, cx);
                        }));
                    }
                    line = line
                        .child(button(cx, "Copy SHA", move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy_sha.clone()))))
                        .child(button(cx, "Copy ref", move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy_ref.clone()))));
                    body = body.child(line);
                }
                if log.total > log.entries.len() {
                    let name = name.clone();
                    body = body.child(button(cx, "Load More", move |s, w, cx| {
                        s.reflog_limit += 500;
                        s.reflog(name.clone(), w, cx);
                    }));
                }
            }
            Screen::Restore(id, files) => {
                body = body.child(heading(format!("Restore from {} · {} differing files", &id[..id.len().min(7)], files.len())));
                body = body.child(plain("Only the working tree changes. Files with local changes cannot be restored.", DIM()).text_xs());
                let all = files.clone();
                let restore_id = id.clone();
                body = body.child(button(cx, "Restore all listed files", move |s, w, cx| {
                    s.run("Restore files", Git::ReflogRestore { id: restore_id.clone(), files: all.clone() }, w, cx);
                }));
                for (i, path) in files.iter().enumerate() {
                    body = body.child(row().id(i).child(label(path.clone(), TEXT()).flex_1())
                        .child(self.action(cx, "Restore", Git::ReflogRestore { id: id.clone(), files: vec![path.clone()] })));
                }
            }
            Screen::Modules(data) => {
                body = body.child(heading("SUBMODULES")).child(row()
                    .child(self.action(cx, "Initialize / update all", Git::SubmoduleUpdate { sub: None }))
                    .child(self.action(cx, "Sync", Git::SubmoduleSync))
                    .child(button(cx, "Add", |s, w, cx| s.form("Add submodule", &[("URL", ""), ("Path", "")], &["Add"],
                        |v, _| Git::SubmoduleAdd { url: v[0].clone(), sub: v[1].clone() }, w, cx))));
                for (i, module) in data.submodules.iter().enumerate() {
                    let path = FsPath::new(&self.info.path).join(&module.path).to_string_lossy().into_owned();
                    body = body.child(row().id(i).child(label(format!("{} · {}", module.path, module.state), TEXT()).flex_1())
                        .child(self.action(cx, "Update", Git::SubmoduleUpdate { sub: Some(module.path.clone()) }))
                        .child(button(cx, "Open", move |_, _, cx| cx.emit(OpenTab(path.clone())))));
                }
            }
            Screen::Lfs(data) => {
                body = body.child(heading("GIT LFS"));
                if !data.installed { body = body.child(plain("Install git-lfs and ensure it is available on PATH.", AMBER())); }
                else {
                    body = body.child(row().child(self.action(cx, "Install locally", Git::LfsInstall))
                        .child(self.action(cx, "Pull", Git::LfsPull)).child(self.action(cx, "Fetch", Git::LfsFetch))
                        .child(self.action(cx, "Prune", Git::LfsPrune))
                        .child(button(cx, "Track", |s, w, cx| s.form("Track pattern", &[("Pattern", "")], &["Track"],
                            |v, _| Git::LfsTrack { pattern: v[0].clone() }, w, cx))));
                    for (i, pattern) in data.patterns.iter().enumerate() {
                        body = body.child(row().id(i).child(plain(pattern.clone(), BLUE()))
                            .child(self.action(cx, "Untrack", Git::LfsUntrack { pattern: pattern.clone() })));
                    }
                    for file in &data.files {
                        body = body.child(plain(file.path.clone(), if file.downloaded { GREEN() } else { DIM() }).flex_none());
                    }
                }
            }
            Screen::Requests(data, base) => {
                let base = base.clone();
                body = body.child(heading(format!("{} · {} open requests", data.provider, data.prs.len())))
                    .child(button(cx, "New request", move |s, w, cx| s.form("Push and open request",
                        &[("Title", ""), ("Target branch", &base), ("Description (optional)", "")], &["Push & create", "Push & create draft"],
                        |v, i| Git::PrCreate { title: v[0].clone(), body: v[2].clone(), base: v[1].clone(), draft: i == 1 }, w, cx)));
                for pr in &data.prs {
                    let url = pr.url.clone();
                    body = body.child(row().id(pr.number).flex_none()
                        .child(label(format!("#{}  {}  {} → {}  {}", pr.number, pr.title, pr.head, pr.base, pr.review.as_deref().unwrap_or("")),
                            if pr.draft { DIM() } else { TEXT() }).flex_1())
                        .when(url.starts_with("https://") || url.starts_with("http://"), |r| r.child(
                            button(cx, "Browser", move |_, _, cx| cx.open_url(&url))))
                        .child(self.action(cx, "Checkout", Git::PrCheckout { number: pr.number as u64 })));
                }
            }
        }
        root.child(div().id("tool").flex_1().overflow_y_scroll().child(body))
    }
}
