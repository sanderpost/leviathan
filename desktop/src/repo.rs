use crate::ui::*;
use git2::Repository;
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputEvent, InputState};
use leviathan_core::{
    action::Action as Git, diff, error::{Error, Result}, graph, insight, journal::Journal,
    ops, refs, status, worktree,
};
use notify::{RecursiveMode, Watcher};
use std::{path::Path as FsPath, time::Duration};

mod actions;
mod changes;
mod history;
mod tools;
use changes::{Patch, Source};
use tools::Screen;

pub struct OpenTab(pub String);
impl EventEmitter<OpenTab> for Repo {}

struct Snapshot {
    status: status::StatusInfo,
    refs: refs::RefsInfo,
    graph: graph::GraphResult,
    trees: Vec<worktree::WorktreeInfo>,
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
    notice: Option<(String, u32)>,
    _watcher: Option<notify::RecommendedWatcher>,
    filter: Filter,
    limit: usize,
    sidebar: bool,
    compact: bool,
    tree: bool,
    sections: [bool; 7],
    search: Entity<InputState>,
    results: Option<Vec<(String, String)>>,
    requests: std::collections::HashMap<String, usize>,
    prs: Vec<leviathan_core::forge::PullRequest>,
    graph_scroll: UniformListScrollHandle,
    selected_id: Option<String>,
    selection: Selection,
    screen: Screen,
    patch: Option<Patch>,
    split: bool,
    ignore: bool,
    full: bool,
    highlight: bool,
    summary: Entity<InputState>,
    description: Entity<InputState>,
    amend: bool,
    no_verify: bool,
    sign: Option<bool>,
}

impl Repo {
    pub fn new(info: ops::RepoInfo, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let summary = input(cx, w, "Commit summary", "", 1);
        cx.subscribe(&summary, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) { cx.notify(); }
        }).detach();
        let search = input(cx, w, "Search commits, authors, SHA", "", 1);
        cx.subscribe_in(&search, w, |this, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) { this.search(w, cx); }
        }).detach();
        let mut this = Self {
            journal: Some(Journal::new(info.path.clone())), journal_head: None,
            info, focus: cx.focus_handle(), busy: None, notice: None, data: None,
            _watcher: None, refresh_id: 0, request_id: 0, loading: false, refresh_pending: false, reading: None,
            filter: Filter::default(), limit: 2000, sidebar: true, compact: false, tree: true,
            sections: [true, true, true, true, true, true, true],
            search, results: None, requests: Default::default(), prs: vec![],
            graph_scroll: UniformListScrollHandle::new(), selected_id: None,
            selection: Selection::Worktree, screen: Screen::Main, patch: None,
            split: false, ignore: false, full: false, highlight: true,
            summary, description: input(cx, w, "Description (optional)", "", 3),
            amend: false, no_verify: false, sign: None,
        };
        this.watch(w, cx);
        this.refresh(w, cx);
        this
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
                    Err(e) => this.notice = Some((format!("Auto-refresh unavailable: {e}"), AMBER)),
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

    // Refreshing the graph must never replace an editor or invalidate a concurrent detail request.
    fn refresh(&mut self, w: &Window, cx: &mut Context<Self>) {
        if self.busy.is_some() { return; }
        self.refresh_id += 1;
        let id = self.refresh_id;
        self.loading = true;
        self.refresh_pending = false;
        let (path, limit, filter) = (self.info.path.clone(), self.limit, self.filter.clone());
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
                        if this.reading.is_none() && matches!(this.screen, Screen::Main)
                            && let Some(p) = &this.patch && matches!(p.source, Source::Work(_)) {
                            this.show_patch(p.source.clone(), p.file.path.clone(), w, cx);
                        }
                    }
                    Err(e) => this.notice = Some((e.0, RED)),
                }
                if this.refresh_pending { this.refresh(w, cx); }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn load_prs(&mut self, w: &Window, cx: &mut Context<Self>) {
        let path = self.info.path.clone();
        let job = cx.background_executor().spawn(async move {
            leviathan_core::forge::list(&Repository::open(path)?).map(|list| list.prs)
        });
        cx.spawn_in(w, async move |view, cx| {
            if let Ok(prs) = job.await {
                let _ = view.update_in(cx, |this, _, cx| {
                    this.requests = prs.iter().filter(|p| p.cross != Some(true))
                        .map(|p| (p.head.clone(), p.number)).collect();
                    this.prs = prs;
                    cx.notify();
                });
            }
        }).detach();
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
                    Err(e) => this.notice = Some((e.0, RED)),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn back(&mut self, w: &mut Window) {
        self.cancel_read();
        if !matches!(self.screen, Screen::Main) {
            self.screen = Screen::Main;
        } else if self.patch.take().is_none() {
            self.selection = Selection::Worktree;
            self.selected_id = None;
        }
        self.focus.focus(w);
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
        match (k.modifiers.secondary(), k.key.as_str()) {
            (_, "escape") => self.back(w),
            (true, "r") => self.refresh(w, cx),
            (true, "f") if main => {
                self.patch = None;
                self.search.update(cx, |s, cx| s.focus(w, cx));
            }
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
}

impl Render for Repo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let progress = self.busy.as_deref().or(self.reading).or(self.loading.then_some("Refreshing"));
        let mut root = col().flex_1().track_focus(&self.focus).capture_key_down(cx.listener(Self::keys));
        if matches!(self.screen, Screen::Main) {
            root = root.child(self.toolbar(cx));
            if let Some(data) = &self.data && data.status.state != "clean" {
                root = root.child(bar().child(label(format!("{} in progress", data.status.state), AMBER).flex_1())
                    .child(button(cx, "Conflicts", |s, w, _| s.changes(w)))
                    .child(self.action(cx, "Continue", Git::OpContinue { delete_orig: false }))
                    .child(self.action(cx, "Abort", Git::OpAbort)));
            }
            let mut body = div().flex().flex_1().min_h_0();
            if self.sidebar && self.patch.is_none() { body = body.child(self.sidebar(cx)); }
            body = if let Some(patch) = &self.patch { body.child(self.diff_view(patch, cx)) }
                else { body.child(self.history(cx)) };
            root = root.child(body.child(self.inspector(cx)));
        } else {
            root = root.child(self.tool_view(cx));
        }
        if let Some((message, color)) = &self.notice {
            let full = message.clone();
            root = root.child(bar().child(div().id("message").overflow_y_scroll().max_h(px(88.))
                .flex_1().text_color(rgb(*color)).child(full.clone()))
                .child(button(cx, "Copy", move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(full.clone()))))
                .child(button(cx, "Dismiss", |s, _, _| s.notice = None)));
        }
        root.child(row().flex_none().bg(rgb(PANEL)).px_3().py_1().text_xs()
            .child(label(self.info.path.clone(), DIM).flex_1())
            .child(label(progress.map(|p| format!("{p}…")).unwrap_or_else(|| "Ready".into()), BLUE)))
    }
}
