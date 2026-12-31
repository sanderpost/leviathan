use crate::ui::*;
use git2::Repository;
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputEvent, InputState};
use leviathan_core::{
    action::Action as Git, diff, error::{Error, Result}, extras, graph, insight, journal::Journal,
    ops, refs, status, upstream, worktree,
};
use std::collections::HashSet;
use notify::{RecursiveMode, Watcher};
use std::{path::Path as FsPath, time::Duration};

mod actions;
mod automation;
mod changes;
mod history;
pub(crate) mod menus;
mod notice;
mod reflog;
mod tools;
mod worktree_menus;
use notice::{
    checkout_stash_toast, copy_toast, is_fetch_label, push_toast, success_toast_text, undo_toast, Feedback,
};
pub fn menus_reveal(path: &str) { menus::reveal(path.to_string()); }

/// After a reload, keep a working-tree diff on the same side when that side still
/// has the file, otherwise follow the file if it moved between staged and unstaged.
pub(crate) fn kept_work_side(status: &status::StatusInfo, path: &str, staged: bool) -> Option<bool> {
    let in_staged = status.staged.iter().any(|f| f.path == path);
    let in_unstaged = status.unstaged.iter().any(|f| f.path == path);
    if staged && in_staged { Some(true) }
    else if !staged && in_unstaged { Some(false) }
    else if in_staged { Some(true) }
    else if in_unstaged { Some(false) }
    else { None }
}
use changes::{Patch, Source};
use tools::Screen;

pub struct OpenTab(pub String);
pub struct OpenSettings;
pub struct OpenAbout;
pub struct CheckForUpdates;
pub struct ShowRepositories;
impl EventEmitter<OpenTab> for Repo {}
impl EventEmitter<OpenSettings> for Repo {}
impl EventEmitter<OpenAbout> for Repo {}
impl EventEmitter<CheckForUpdates> for Repo {}
impl EventEmitter<ShowRepositories> for Repo {}

#[derive(Clone)]
struct Snapshot {
    status: status::StatusInfo,
    refs: refs::RefsInfo,
    graph: graph::GraphResult,
    trees: Vec<worktree::WorktreeInfo>,
    submodules: extras::SubmoduleList,
    lfs: Option<extras::LfsInfo>,
}

#[derive(Clone)]
pub(super) struct MenuModel {
    data: Option<Snapshot>,
    filter: Filter,
    forge: Option<leviathan_core::forge::ForgeStatus>,
    prs: Vec<leviathan_core::forge::PullRequest>,
    selected_id: Option<String>,
    results: Option<Vec<graph::GraphRow>>,
}

impl Repo {
    pub(super) fn menu_model(&self) -> MenuModel {
        MenuModel {
            data: self.data.clone(),
            filter: self.filter.clone(),
            forge: self.forge.clone(),
            prs: self.prs.clone(),
            selected_id: self.selected_id.clone(),
            results: self.results.clone(),
        }
    }
}

#[derive(Clone, Default)]
struct Filter {
    include: Vec<String>,
    exclude: Vec<String>,
    pin: Option<String>,
}

fn snapshot(path: &str, limit: usize, filter: &Filter) -> Result<Snapshot> {
    let mut repo = Repository::open(path)?;
    Ok(Snapshot {
        status: status::status(&repo)?,
        refs: refs::refs(&mut repo)?,
        graph: graph::graph(&mut repo, limit, &filter.include, &filter.exclude, filter.pin.as_deref())?,
        trees: worktree::list_entries(&ops::workdir(&repo)?)?,
        submodules: extras::submodules(&repo).unwrap_or(extras::SubmoduleList { submodules: vec![] }),
        lfs: extras::lfs_info(&ops::workdir(&repo)?).ok(),
    })
}

enum Selection {
    Worktree,
    Commit(diff::CommitDetail),
    Compare(diff::CompareResult),
}

pub struct Repo {
    pub info: ops::RepoInfo,
    pub focus: FocusHandle,
    pub busy: Option<String>,
    journal: Option<Journal>,
    journal_head: Option<(String, String)>,
    data: Option<Snapshot>,
    refresh_id: u64,
    loading: bool,
    refresh_pending: bool,
    request_id: u64,
    reading: Option<&'static str>,
    toast: Option<String>,
    toast_id: u64,
    error_alert: Option<String>,
    error_focus: FocusHandle,
    form_warning: Option<String>,
    feedback: Feedback,
    _watcher: Option<notify::RecommendedWatcher>,
    filter: Filter,
    limit: usize,
    sidebar: bool,
    pub compact: bool,
    tree: bool,
    sections: [bool; 9],
    find: Entity<InputState>,
    find_query: String,
    find_open: bool,
    open_worktree_after: Option<String>,
    merge_markers_confirm: bool,
    window_was_active: bool,
    search: Entity<InputState>,
    sidebar_filter: Entity<InputState>,
    results: Option<Vec<graph::GraphRow>>,
    requests: std::collections::HashMap<String, usize>,
    prs: Vec<leviathan_core::forge::PullRequest>,
    forge: Option<leviathan_core::forge::ForgeStatus>,
    pr_loading: bool,
    pr_error: Option<String>,
    pr_header_hover: bool,
    graph_scroll: UniformListScrollHandle,
    diff_scroll: ListState,
    diff_code_bounds: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<(usize, u8), Bounds<Pixels>>>>,
    selected_id: Option<String>,
    selection: Selection,
    screen: Screen,
    patch: Option<Patch>,
    split: bool,
    ignore: bool,
    full: bool,
    diff_scroll_x: f32,
    pub highlight: bool,
    wip_tree_mode: bool,
    wip_sort_desc: bool,
    unstaged_open: bool,
    staged_open: bool,
    collapsed_unstaged: Option<HashSet<String>>,
    collapsed_staged: Option<HashSet<String>>,
    commit_tree: bool,
    commit_expanded: HashSet<String>,
    commit_tree_for: String,
    hovered_refs: Option<String>,
    refs_hover_gen: u64,
    refs_origins: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Point<Pixels>>>>,
    history_origin: std::rc::Rc<std::cell::Cell<Point<Pixels>>>,
    history_width: std::rc::Rc<std::cell::Cell<f32>>,
    layout: crate::columns::GraphLayout,
    resize: Option<(crate::columns::GraphCol, f32, f32)>,
    message_width: std::rc::Rc<std::cell::Cell<f32>>,
    column_settings_open: bool,
    reset_confirm: Option<usize>,
    reset_focus: FocusHandle,
    action_confirm: Option<actions::ActionConfirm>,
    confirm_focus: FocusHandle,
    demo_applied: bool,
    jump_head_pending: bool,
    summary: Entity<InputState>,
    description: Entity<InputState>,
    amend: bool,
    no_verify: bool,
    sign: Option<bool>,
    push_rejected: Option<String>,
    push_stale_lease: bool,
    reflog_limit: usize,
    reflog_selection: Option<usize>,
    reflog_picker_open: bool,
}

impl Repo {
    pub fn new(info: ops::RepoInfo, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let summary = input(cx, w, "Summary", "", 1);
        cx.subscribe(&summary, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) { cx.notify(); }
        }).detach();
        let search = input(cx, w, "Search commits, authors, SHAs", "", 1);
        let sidebar_filter = input(cx, w, "Filter", "", 1);
        cx.subscribe(&sidebar_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) { cx.notify(); }
        }).detach();
        cx.subscribe_in(&search, w, |this, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) { this.search(w, cx); }
        }).detach();
        let find = input(cx, w, "Find in diff", "", 1);
        let mut this = Self {
            journal: Some(Journal::new(info.path.clone())), journal_head: None,
            info, focus: cx.focus_handle(), busy: None, toast: None, toast_id: 0, error_alert: None,
            error_focus: cx.focus_handle(), form_warning: None, feedback: Feedback::User, data: None,
            _watcher: None, refresh_id: 0, request_id: 0, loading: false, refresh_pending: false, reading: None,
            filter: Filter::default(), limit: crate::prefs::graph_limit(crate::prefs::get().initial_commits), sidebar: true, compact: false, tree: true,
            sections: [true, true, true, true, true, true, true, false, false],
            search, sidebar_filter, find, find_query: String::new(), find_open: false, open_worktree_after: None,
            merge_markers_confirm: false, window_was_active: true,
            results: None, requests: Default::default(), prs: vec![], forge: None,
            pr_loading: false, pr_error: None, pr_header_hover: false,
            graph_scroll: UniformListScrollHandle::new(), diff_scroll: ListState::new(0, ListAlignment::Top, px(200.)),
            diff_code_bounds: std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new())), selected_id: None,
            selection: Selection::Worktree, screen: Screen::Main, patch: None,
            split: false, ignore: false, full: false, diff_scroll_x: 0., highlight: true,
            wip_tree_mode: true, wip_sort_desc: false, unstaged_open: true, staged_open: true,
            collapsed_unstaged: None, collapsed_staged: None, commit_tree: false,
            commit_expanded: HashSet::new(), commit_tree_for: String::new(),
            hovered_refs: None, refs_hover_gen: 0, refs_origins: std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new())), history_origin: std::rc::Rc::new(std::cell::Cell::new(Point::default())), history_width: std::rc::Rc::new(std::cell::Cell::new(0.)), layout: crate::columns::load(), resize: None, message_width: std::rc::Rc::new(std::cell::Cell::new(320.)), column_settings_open: false,
            reset_confirm: None, reset_focus: cx.focus_handle(),
            action_confirm: None, confirm_focus: cx.focus_handle(),
            demo_applied: false, jump_head_pending: false,
            summary, description: input(cx, w, "Description", "", 3),
            amend: false, no_verify: false, sign: None,
            push_rejected: None, push_stale_lease: false, reflog_limit: 500, reflog_selection: None, reflog_picker_open: false,
        };
        cx.subscribe(&this.find, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.find_query = this.find.read(cx).value().to_string();
                cx.notify();
            }
        }).detach();
        this.watch_activation(w, cx);
        let prefs = crate::prefs::get();
        this.highlight = prefs.highlight;
        this.wip_tree_mode = prefs.wip_tree_mode;
        this.wip_sort_desc = prefs.wip_sort_desc;
        this.commit_tree = prefs.commit_tree;
        this.compact = if this.layout.compact { true } else { prefs.compact };
        this.layout.compact = this.compact;
        this.watch(w, cx);
        this.auto_fetch(w, cx);
        this.refresh(w, cx);
        let repo = cx.entity().downgrade();
        let handle = w.window_handle();
        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != handle { return; }
            let Some(repo) = repo.upgrade() else { return };
            repo.update(cx, |this, cx| {
                if this.reset_confirm.is_none() && this.action_confirm.is_none() && this.error_alert.is_none() { return; }
                if !matches!(event.keystroke.key.as_str(), "enter" | "escape") { return; }
                this.reset_confirm = None;
                this.action_confirm = None;
                this.error_alert = None;
                this.focus.focus(window);
                cx.notify();
                cx.stop_propagation();
            });
        }).detach();
        this
    }

    pub(super) fn fetch_background(&mut self, w: &Window, cx: &mut Context<Self>) {
        self.feedback = Feedback::Background;
        self.perform("Fetch".into(), actions::Operation::Run(Git::Fetch { remote: None, prune: crate::prefs::prune() }, false), None, w, cx);
    }

    fn auto_fetch(&mut self, w: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(w, async move |view, cx| {
            loop {
                let minutes = crate::prefs::get().auto_fetch_minutes;
                Timer::after(Duration::from_secs(if minutes == 0 { 30 } else { minutes as u64 * 60 })).await;
                if minutes == 0 { continue; }
                if view.update_in(cx, |this, w, cx| {
                    if this.busy.is_none() {
                        this.fetch_background(w, cx);
                    }
                }).is_err() { break; }
            }
        }).detach();
    }

    fn watch(&mut self, w: &Window, cx: &mut Context<Self>) {
        let path = self.info.path.clone();
        let common = self.info.common_git_dir.clone();
        let (tx, rx) = async_channel::bounded(1);
        let setup = cx.background_executor().spawn(async move {
            let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if !matches!(event, Ok(ref e) if matches!(e.kind, notify::EventKind::Access(_))
                    || (!e.paths.is_empty() && e.paths.iter().all(|p| p.ends_with(".git/index.lock")))) {
                    let _ = tx.try_send(());
                }
            })?;
            watcher.watch(FsPath::new(&path), RecursiveMode::Recursive)?;
            if let Some(common) = common.filter(|p| !FsPath::new(p).starts_with(&path)) {
                watcher.watch(FsPath::new(&common), RecursiveMode::Recursive)?;
            }
            Ok::<_, notify::Error>(watcher)
        });
        cx.spawn_in(w, async move |view, cx| {
            let watcher = setup.await;
            let _ = view.update_in(cx, |this, _, cx| {
                match watcher {
                    Ok(watcher) => this._watcher = Some(watcher),
                    Err(e) => eprintln!("Auto-refresh unavailable: {e}"),
                }
                cx.notify();
            });
            while rx.recv().await.is_ok() {
                Timer::after(Duration::from_millis(350)).await;
                let _ = rx.try_recv();
                if view.update_in(cx, |this, w, cx| {
                    if this.loading { this.refresh_pending = true; }
                    else { this.refresh(w, cx); }
                }).is_err() { break; }
            }
        }).detach();
    }

    fn watch_activation(&mut self, w: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(w, async move |view, cx| {
            loop {
                Timer::after(Duration::from_millis(400)).await;
                let stop = view.update_in(cx, |this, w, cx| {
                    let active = w.is_window_active();
                    if active && !this.window_was_active && this.busy.is_none() {
                        this.refresh(w, cx);
                    }
                    this.window_was_active = active;
                }).is_err();
                if stop { break; }
            }
        }).detach();
    }

    // Refreshing the graph must never replace an editor or invalidate a concurrent detail request.
    fn refresh(&mut self, w: &Window, cx: &mut Context<Self>) {
        if self.busy.is_some() { return; }
        self.refresh_id += 1;
        let id = self.refresh_id;
        self.loading = true;
        self.refresh_pending = false;
        let limit = crate::prefs::graph_limit(self.limit);
        self.limit = if limit == 0 { self.limit } else { limit };
        let (path, limit, filter) = (self.info.path.clone(), limit, self.filter.clone());
        let job = cx.background_executor().spawn(async move { snapshot(&path, limit, &filter) });
        cx.spawn_in(w, async move |view, cx| {
            let result = job.await;
            let _ = view.update_in(cx, |this, w, cx| {
                if this.refresh_id != id { return; }
                this.loading = false;
                match result {
                    Ok(data) => {
                        if let Some(message) = &data.status.prepared_message
                            && this.summary.read(cx).value().is_empty()
                            && this.description.read(cx).value().is_empty() {
                            this.set_message(message, w, cx);
                        }
                        this.data = Some(data);
                        this.load_prs(w, cx);
                        this.load_forge(w, cx);
                        if this.jump_head_pending {
                            this.jump_head_pending = false;
                            if this.patch.is_none() && matches!(this.screen, Screen::Main) {
                                this.jump_to_head(w, cx);
                            }
                        }
                        this.apply_demo_view(w, cx);
                        this.sync_open_view(w, cx);
                    }
                    Err(e) => this.show_error(e.0, w, cx),
                }
                if this.refresh_pending { this.refresh(w, cx); }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn load_forge(&mut self, w: &Window, cx: &mut Context<Self>) {
        let path = self.info.path.clone();
        let job = cx.background_executor().spawn(async move {
            leviathan_core::forge::status(&Repository::open(path)?)
        });
        cx.spawn_in(w, async move |view, cx| {
            if let Ok(status) = job.await {
                let _ = view.update_in(cx, |this, w, cx| {
                    this.forge = Some(status);
                    this.load_prs(w, cx);
                    cx.notify();
                });
            }
        }).detach();
    }

    fn load_prs(&mut self, w: &Window, cx: &mut Context<Self>) {
        if let Some(f) = &self.forge
            && (f.provider.is_none() || f.installed != Some(true) || f.authenticated != Some(true))
        {
            self.prs.clear();
            self.requests.clear();
            self.pr_loading = false;
            self.pr_error = None;
            return;
        }
        self.pr_loading = true;
        let path = self.info.path.clone();
        let job = cx.background_executor().spawn(async move {
            leviathan_core::forge::list(&Repository::open(path)?).map(|list| list.prs)
        });
        cx.spawn_in(w, async move |view, cx| {
            let result = job.await;
            let _ = view.update_in(cx, |this, _, cx| {
                this.pr_loading = false;
                match result {
                    Ok(prs) => {
                        this.requests = prs.iter().filter(|p| p.cross != Some(true))
                            .map(|p| (p.head.clone(), p.number)).collect();
                        this.prs = prs;
                        this.pr_error = None;
                    }
                    Err(e) => this.pr_error = Some(e.0),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn cancel_read(&mut self) {
        self.request_id += 1;
        self.reading = None;
    }

    fn read<T: Send + 'static>(
        &mut self, label: &'static str, w: &Window, cx: &mut Context<Self>,
        work: impl FnOnce(&Repository) -> Result<T> + Send + 'static,
        apply: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.busy.is_some() { return; }
        self.cancel_read();
        let id = self.request_id;
        self.reading = Some(label);
        let path = self.info.path.clone();
        let job = cx.background_executor().spawn(async move { work(&Repository::open(path)?) });
        cx.spawn_in(w, async move |view, cx| {
            let result = job.await;
            let _ = view.update_in(cx, |this, w, cx| {
                if this.request_id != id { return; }
                this.reading = None;
                match result {
                    Ok(value) => apply(this, value, w, cx),
                    Err(e) => this.show_error(e.0, w, cx),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    pub(super) fn show_toast(&mut self, text: impl Into<String>, w: &Window, cx: &mut Context<Self>) {
        let text = text.into();
        if text.trim().is_empty() { return; }
        self.toast = Some(text);
        self.toast_id = self.toast_id.wrapping_add(1);
        let id = self.toast_id;
        cx.spawn_in(w, async move |view, cx| {
            Timer::after(Duration::from_secs(4)).await;
            let _ = view.update(cx, |this, cx| {
                if this.toast_id == id {
                    this.toast = None;
                    cx.notify();
                }
            });
        }).detach();
        cx.notify();
    }

    pub(super) fn show_error(&mut self, text: impl Into<String>, _w: &Window, cx: &mut Context<Self>) {
        let text = text.into();
        if text.trim().is_empty() { return; }
        self.toast = None;
        self.error_alert = Some(text);
        cx.notify();
    }

    pub(super) fn copy_text(&mut self, text: String, w: &Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.show_toast(copy_toast(&text), w, cx);
    }

    fn toast_overlay(&self, message: String, cx: &Context<Self>) -> impl IntoElement {
        let id = self.toast_id;
        div().id("toast-layer").absolute().bottom(px(18.)).left_0().right_0().flex().justify_center()
            .child(row().id(("toast", id)).px(px(14.)).py(px(9.)).gap_2().rounded_full().shadow_lg()
                .bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).cursor_pointer()
                .on_click(cx.listener(|s, _, _, cx| {
                    s.toast = None;
                    s.toast_id = s.toast_id.wrapping_add(1);
                    cx.notify();
                }))
                .child(icon("icons/check.svg", 14., ADDED()))
                .child(plain(message, TEXT()).text_sm().line_clamp(3).max_w(px(420.)))
                .with_animation(("toast-in", id), Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()), |el, delta| {
                    el.opacity(delta).mb(px((1.0 - delta) * 10.))
                }))
    }

    fn error_alert_overlay(&self, cx: &Context<Self>) -> impl IntoElement {
        let message = self.error_alert.clone().unwrap_or_default();
        let copy = message.clone();
        div().id("git-error").absolute().inset_0().flex().items_center().justify_center()
            .occlude()
            .track_focus(&self.error_focus)
            .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if s.error_alert.is_some() && matches!(e.keystroke.key.as_str(), "escape" | "enter") {
                    s.error_alert = None;
                    s.focus.focus(w);
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .bg(gpui::rgba(0x00000088))
            .child(col().w(px(460.)).p_5().gap_3().rounded_lg()
                .bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
                .child(plain("Git reported a problem", TEXT()).text_lg().font_weight(FontWeight::SEMIBOLD))
                .child(div().id("git-error-message").overflow_y_scroll().max_h(px(240.))
                    .child(plain(message, DIM()).text_sm()))
                .child(row().mt_2().gap_2().justify_end()
                    .child(button(cx, "Copy Message", move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                    }))
                    .child(button(cx, "OK", |s, w, cx| {
                        s.error_alert = None;
                        s.focus.focus(w);
                        cx.notify();
                    }).bg(rgb(ACTIVE())).border_1().border_color(rgb(ACCENT())))))
    }

    fn back(&mut self, w: &mut Window) {
        self.cancel_read();
        self.form_warning = None;
        if !matches!(self.screen, Screen::Main) {
            self.screen = Screen::Main;
        } else if self.patch.take().is_none() {
            self.selection = Selection::Worktree;
            self.selected_id = None;
        }
        self.focus.focus(w);
    }

    pub(super) fn file_view_open(&self) -> bool {
        self.patch.is_some() || matches!(self.screen, Screen::Blame(..) | Screen::History(..) | Screen::Merge(..))
    }

    fn commit_known(&self, id: &str) -> bool {
        self.data.as_ref().is_some_and(|d| {
            d.graph.rows.iter().any(|r| r.id == id) || d.refs.stashes.iter().any(|s| s.target == id)
        })
    }

    fn work_file_side(status: &status::StatusInfo, path: &str, staged: bool) -> Option<bool> {
        kept_work_side(status, path, staged)
    }

    fn file_present(&self, path: &str) -> bool {
        self.data.as_ref().is_some_and(|d| {
            d.status.staged.iter().chain(&d.status.unstaged).chain(&d.status.conflicted).any(|f| f.path == path)
        }) || std::path::Path::new(&self.info.path).join(path).exists()
    }

    /// Keep the open diff, blame, history, reflog, and selection across fetch/refresh.
    /// Fall back only when the shown file or commit is gone.
    fn sync_open_view(&mut self, w: &Window, cx: &mut Context<Self>) {
        if self.reading.is_some() { return; }
        match &self.screen {
            Screen::Blame(file, _) => {
                let file = file.clone();
                if self.file_present(&file) { self.blame(file, w, cx); }
                else { self.screen = Screen::Main; self.patch = None; }
                return;
            }
            Screen::History(file, _) => {
                let file = file.clone();
                if self.file_present(&file) { self.file_history(file, w, cx); }
                else { self.screen = Screen::Main; self.patch = None; }
                return;
            }
            Screen::Reflog(name, _) => {
                let name = name.clone();
                self.reflog(name, w, cx);
                return;
            }
            _ => {}
        }
        if let Some(id) = self.selected_id.clone()
            && matches!(self.selection, Selection::Commit(_))
            && !self.commit_known(&id)
        {
            if let Some(head) = self.data.as_ref().and_then(|d| d.status.head_id.clone()) {
                self.selected_id = Some(head.clone());
                self.read("Reading commit", w, cx, move |r| diff::commit_detail(r, &head),
                    |s, detail, _, _| s.selection = Selection::Commit(detail));
            } else {
                self.selected_id = None;
                self.selection = Selection::Worktree;
            }
        } else if let Selection::Commit(detail) = &self.selection {
            let id = detail.id.clone();
            if self.commit_known(&id) {
                self.read("Reading commit", w, cx, move |r| diff::commit_detail(r, &id),
                    |s, detail, _, _| s.selection = Selection::Commit(detail));
            }
        }
        let Some(patch) = &self.patch else { return };
        let source = patch.source.clone();
        let path = patch.file.path.clone();
        match source {
            Source::Work(staged) => {
                let next = self.data.as_ref().and_then(|d| Self::work_file_side(&d.status, &path, staged));
                if let Some(staged) = next {
                    self.reload_patch(Source::Work(staged), path, w, cx);
                } else {
                    self.patch = None;
                }
            }
            Source::Commit(id) => {
                if self.commit_known(&id) { self.reload_patch(Source::Commit(id), path, w, cx); }
                else { self.patch = None; }
            }
            Source::Compare(from, to) => {
                if self.commit_known(&from) && self.commit_known(&to) {
                    self.reload_patch(Source::Compare(from, to), path, w, cx);
                } else {
                    self.patch = None;
                }
            }
        }
    }

    fn changes(&mut self, w: &mut Window) {
        self.cancel_read();
        self.screen = Screen::Main;
        self.patch = None;
        self.selection = Selection::Worktree;
        self.selected_id = None;
        self.focus.focus(w);
    }

    fn keys(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let main = matches!(self.screen, Screen::Main);
        if self.reset_confirm.is_some() || self.action_confirm.is_some() || self.error_alert.is_some() {
            match k.key.as_str() {
                "escape" | "enter" => {
                    self.reset_confirm = None;
                    self.action_confirm = None;
                    self.error_alert = None;
                    self.focus.focus(w);
                }
                _ => return,
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }
        match (k.modifiers.secondary(), k.key.as_str()) {
            (_, "escape") => self.back(w),
            (true, "r") => self.refresh(w, cx),
            (true, "0") | (false, "0") if main && !k.modifiers.shift => self.changes(w),
            (_, "h") if main && k.modifiers.secondary() => self.jump_to_head(w, cx),
            (true, "f") if main && k.modifiers.alt => {
                self.sidebar_filter.update(cx, |s, cx| s.focus(w, cx));
            }
            (true, "f") if main && k.modifiers.shift => self.run("Fetch", Git::Fetch { remote: None, prune: crate::prefs::prune() }, w, cx),
            (true, "c") if main && self.patch.is_some() && !self.find.read(cx).focus_handle(cx).is_focused(w) => {
                if !self.copy_diff_selection(cx) { return; }
            }
            (true, "f") if main && self.patch.is_some() => {
                self.find_open = true;
                self.find.update(cx, |s, cx| s.focus(w, cx));
            }
            (true, "f") if main => {
                self.search.update(cx, |s, cx| s.focus(w, cx));
            }
            (true, "p") if main && k.modifiers.shift => self.run("Pull", Git::Pull { mode: "merge".into() }, w, cx),
            (true, "u") if main && k.modifiers.shift => self.run("Push", Git::Push { force: false, skip_lease: false }, w, cx),
            (true, "u") if main && k.modifiers.alt => self.run("Unstage all", Git::UnstageAll, w, cx),
            (true, "b") if main && k.modifiers.shift => self.new_branch("HEAD", w, cx),
            (true, "w") if main && k.modifiers.alt => self.add_tree(w, cx),
            (true, "s") if main && k.modifiers.shift => self.stash(w, cx),
            (true, "a") if main && k.modifiers.shift => self.run("Stage all", Git::StageAll, w, cx),
            (true, "m") if main && k.modifiers.shift => {
                self.changes(w);
                self.summary.update(cx, |s, cx| s.focus(w, cx));
            }
            (true, "j") if main => self.sidebar = !self.sidebar,
            (true, ",") => cx.emit(OpenSettings),
            (true, "enter") if main && matches!(self.selection, Selection::Worktree) =>
                self.commit(k.modifiers.shift, w, cx),
            (true, "s") if matches!(self.screen, Screen::Merge(..)) => self.save_merge(true, w, cx),
            (true, "z") if k.modifiers.alt => self.undo(k.modifiers.shift, w, cx),
            (false, "up" | "down") if main && self.focus.is_focused(w) && self.patch.is_none() =>
                self.navigate(k.key == "down", w, cx),
            _ => return,
        }
        cx.notify();
        cx.stop_propagation();
    }

    pub fn data_branch(&self) -> Option<String> {
        self.data.as_ref().and_then(|d| d.status.branch.clone())
    }

    fn dirty(&self) -> bool {
        self.data.as_ref().is_some_and(|d| {
            !d.status.staged.is_empty() || !d.status.unstaged.is_empty() || !d.status.conflicted.is_empty()
        })
    }

    pub(super) fn jump_to_head(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.data.as_ref().and_then(|d| d.status.head_id.clone()) {
            self.inspect(id, false, w, cx);
        }
    }

    pub(crate) fn apply_appearance_prefs(&mut self, cx: &mut Context<Self>) {
        let prefs = crate::prefs::get();
        self.highlight = prefs.highlight;
        self.compact = prefs.compact;
        self.layout.compact = self.compact;
        cx.notify();
    }

    fn apply_demo_view(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.demo_applied { return; }
        let Ok(view) = std::env::var("LEVIATHAN_VIEW") else { return };
        self.demo_applied = true;
        match view.as_str() {
            "commit" | "head" => self.jump_to_head(w, cx),
            "wip" => self.changes(w),
            "diff" => {
                if let Some(path) = self.data.as_ref().and_then(|d| {
                    d.status.unstaged.first().or(d.status.staged.first()).map(|f| f.path.clone())
                }) {
                    let staged = self.data.as_ref().is_some_and(|d| d.status.unstaged.is_empty());
                    self.show_patch(Source::Work(staged), path, w, cx);
                }
            }
            "conflict" | "merge" => {
                if let Some(path) = self.data.as_ref().and_then(|d| d.status.conflicted.first().map(|f| f.path.clone())) {
                    self.merge_editor(path, w, cx);
                }
            }
            "reflog" => self.reflog("HEAD".into(), w, cx),
            "blame" => {
                if let Some(path) = self.data.as_ref().and_then(|d| d.graph.rows.first()).and_then(|_| {
                    std::fs::read_dir(&self.info.path).ok()?.flatten()
                        .find(|e| e.path().is_file() && e.file_name() != ".git")
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                }) {
                    self.blame(path, w, cx);
                }
            }
            "history" => {
                if let Some(path) = std::fs::read_dir(&self.info.path).ok().and_then(|d| {
                    d.flatten().find(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned())
                }) {
                    self.file_history(path, w, cx);
                }
            }
            "rebase" => {
                let base = self.data.as_ref().and_then(|d| {
                    d.graph.rows.iter().find(|r| r.summary == "add src").map(|r| r.id.clone())
                });
                self.plan(base, w, cx);
            }
            "settings" => cx.emit(OpenSettings),
            "forcepush" => self.run("Force push", Git::Push { force: true, skip_lease: true }, w, cx),
            "find" => {
                if let Some(path) = self.data.as_ref().and_then(|d| {
                    d.status.unstaged.first().or(d.status.staged.first()).map(|f| f.path.clone())
                }) {
                    let staged = self.data.as_ref().is_some_and(|d| d.status.unstaged.is_empty());
                    self.show_patch(Source::Work(staged), path, w, cx);
                    self.find.update(cx, |s, cx| s.set_value("fn", w, cx));
                    self.find_query = "fn".into();
                }
            }
            "branch" => self.new_branch("HEAD", w, cx),
            "refs" => {
                if let Some(id) = self.data.as_ref().and_then(|d| d.graph.rows.iter().find(|r| r.refs.len() > 1).map(|r| r.id.clone())) {
                    self.hovered_refs = Some(id);
                }
            }
            "light" => crate::theme::set_theme(crate::theme::ThemeKind::Light),
            "upstream" => {
                if let Some(remote) = self.data.as_ref().and_then(|d| d.refs.remote.iter().find(|b| b.name.ends_with("/main")).cloned()) {
                    self.offer_upstream_sync(remote, w, cx);
                }
            }
            _ => {}
        }
    }

    fn chrome_screen(&self) -> bool {
        matches!(self.screen, Screen::Main | Screen::Reflog(..) | Screen::Merge(..) | Screen::Blame(..) | Screen::History(..) | Screen::Form(..) | Screen::Menu(_))
    }

    fn center_pane(&self, cx: &Context<Self>) -> Div {
        match &self.screen {
            Screen::Main => {
                if let Some(patch) = &self.patch { self.diff_view(patch, cx) }
                else { self.history(cx) }
            }
            Screen::Reflog(..) | Screen::Merge(..) | Screen::Blame(..) | Screen::History(..) => self.tool_view(cx),
            Screen::Form(..) | Screen::Menu(_) => self.history(cx),
            _ => self.history(cx),
        }
    }
}

impl Repo {
    fn prefetch_avatars(&self, w: &Window, cx: &mut Context<Self>) {
        if !crate::prefs::get().avatars { return; }
        let Some(data) = &self.data else { return };
        for row in data.graph.rows.iter().take(120) {
            let email = row.email.clone();
            if crate::avatars::is_bot(&row.author, &email) { continue; }
            if crate::avatars::cached(&email).is_some() || !crate::avatars::take_pending(&email) { continue; }
            let fetch_email = email.clone();
            let job = cx.background_executor().spawn(async move { crate::avatars::fetch(&fetch_email) });
            cx.spawn_in(w, async move |view, cx| {
                let bytes = job.await;
                crate::avatars::store_result(&email, bytes);
                let _ = view.update(cx, |_, cx| cx.notify());
            }).detach();
        }
    }
}

impl Render for Repo {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.prefetch_avatars(w, cx);
        let progress = self.busy.as_deref().or(self.reading).or(self.loading.then_some("Refreshing"));
        let mut root = col().relative().flex_1().track_focus(&self.focus).capture_key_down(cx.listener(Self::keys)).bg(rgb(SURFACE()));
        if self.chrome_screen() {
            if !matches!(self.screen, Screen::Merge(..)) {
                root = root.child(self.toolbar(cx));
            }
            if let Some(data) = &self.data && data.status.state != "clean" {
                let conflicts = data.status.conflicted.len();
                root = root.child(row().flex_none().px_3().py_2().gap_2()
                    .bg(rgb(mix(SURFACE(), if conflicts > 0 { REMOVED() } else { MODIFIED() }, 0.18)))
                    .child(label(if conflicts > 0 {
                        format!("{} in progress: {conflicts} conflicted file(s)", data.status.state)
                    } else {
                        format!("{} in progress: ready to continue", data.status.state)
                    }, TEXT()).flex_1().font_weight(FontWeight::SEMIBOLD))
                    .child(button(cx, "Abort", |s, w, cx| s.run("Abort", Git::OpAbort, w, cx)))
                    .child(button(cx, "Continue", |s, w, cx| {
                        if s.data.as_ref().is_some_and(|d| !d.status.conflicted.is_empty()) { return; }
                        s.run("Continue", Git::OpContinue { delete_orig: crate::prefs::delete_orig() }, w, cx);
                    }).when(conflicts > 0, |s| s.text_color(rgb(DISABLED())).cursor_default())));
            }
            let mut body = div().flex().flex_1().min_h_0();
            if self.sidebar { body = body.child(self.sidebar(cx)); }
            body = body.child(self.center_pane(cx));
            root = root.child(body.child(self.inspector(cx)));
        } else {
            root = root.child(self.tool_view(cx));
        }
        if matches!(self.screen, Screen::Form(_) | Screen::Menu(_)) {
            root = root.child(self.sheet_overlay(cx));
        }
        if let Some(count) = self.reset_confirm {
            root = root.child(self.reset_confirm_overlay(count, cx));
        }
        if self.action_confirm.is_some() {
            root = root.child(self.action_confirm_overlay(cx));
        }
        if let Some(toast) = self.toast.clone() {
            root = root.child(self.toast_overlay(toast, cx));
        }
        if self.error_alert.is_some() {
            root = root.child(self.error_alert_overlay(cx));
        }
        root.child(row().flex_none().bg(rgb(PANEL())).px_3().py_1().text_xs()
            .child(label(self.info.path.clone(), DIM()).flex_1())
            .child(label(progress.map(|p| format!("{p}…")).unwrap_or_else(|| "Ready".into()), BLUE())))
    }
}

#[cfg(test)]
mod tests {
    use super::{kept_work_side, notice::success_toast_text, snapshot, Filter, Git};
    use leviathan_core::diff;
    use std::{fs, process::Command};

    fn git(dir: &std::path::Path, args: &[&str]) {
        assert!(Command::new("git").current_dir(dir).args(args).status().unwrap().success());
    }

    #[test]
    fn fetch_manual_or_auto_sets_no_toast() {
        assert_eq!(success_toast_text("Fetch", "fetch complete"), None);
        assert_eq!(success_toast_text("Fetch", ""), None);
        assert_eq!(success_toast_text("fetch", "Already up to date."), None);
    }

    #[test]
    fn fetch_reload_keeps_an_open_workdir_diff() {
        let temp = tempfile::tempdir().unwrap();
        let remote = temp.path().join("remote.git");
        let repo = temp.path().join("repo");
        assert!(Command::new("git").args(["init", "--bare", remote.to_str().unwrap()]).status().unwrap().success());
        fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-b", "main"]);
        git(&repo, &["config", "user.name", "Tester"]);
        git(&repo, &["config", "user.email", "test@example.org"]);
        git(&repo, &["config", "commit.gpgsign", "false"]);
        fs::write(repo.join("note.txt"), "one\n").unwrap();
        git(&repo, &["add", "note.txt"]);
        git(&repo, &["commit", "-m", "seed"]);
        git(&repo, &["remote", "add", "origin", remote.to_str().unwrap()]);
        git(&repo, &["push", "-u", "origin", "main"]);
        fs::write(repo.join("note.txt"), "two\n").unwrap();

        let path = repo.to_str().unwrap();
        let opened = diff::workdir_diff(&git2::Repository::open(&repo).unwrap(), "note.txt", false, false, false, false).unwrap();
        assert!(!opened.hunks.is_empty(), "diff should open for the edited file");
        let before = snapshot(path, 50, &Filter::default()).unwrap();
        assert_eq!(kept_work_side(&before.status, "note.txt", false), Some(false));

        Git::Fetch { remote: None, prune: false }.run(path).unwrap();
        let after = snapshot(path, 50, &Filter::default()).unwrap();
        assert_eq!(kept_work_side(&after.status, "note.txt", false), Some(false),
            "fetch/reload must keep the open working-tree diff");
        let reloaded = diff::workdir_diff(&git2::Repository::open(&repo).unwrap(), "note.txt", false, false, false, false).unwrap();
        assert_eq!(reloaded.path, "note.txt");
        assert!(!reloaded.hunks.is_empty());

        git(&repo, &["checkout", "--", "note.txt"]);
        let clean = snapshot(path, 50, &Filter::default()).unwrap();
        assert_eq!(kept_work_side(&clean.status, "note.txt", false), None,
            "reload falls back only when the shown file no longer has changes");
    }
}
