use super::*;
use tools::Menu;

struct DragBranch(refs::BranchInfo);

fn lane_x(col: usize, compact: bool) -> Pixels {
    px(if compact { 8. + 12. * col as f32 } else { 10. + 16. * col as f32 })
}

fn elbow(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>, vertical_first: bool) {
    path.move_to(from);
    if (from.x - to.x).abs() < px(0.5) {
        path.line_to(to);
        return;
    }
    let corner = if vertical_first { point(from.x, to.y) } else { point(to.x, from.y) };
    path.line_to(corner);
    path.line_to(to);
}

fn lanes(r: &graph::GraphRow, width: usize, compact: bool, head: bool) -> Div {
    let (top, bottom, column, color, merge, stash) = (
        r.top.clone(), r.bottom.clone(), r.column, lane(r.color), r.parents.len() > 1, r.stash_index.is_some(),
    );
    let height = if compact { 22. } else { 28. };
    let tracks = canvas(|_, _, _| (), move |bounds, _, w, _| {
        let mid = px(height / 2.);
        for e in &top {
            let mut path = PathBuilder::stroke(px(2.));
            if e.dashed { path = path.dash_array(&[px(3.), px(2.)]); }
            elbow(&mut path, bounds.origin + point(lane_x(e.from, compact), px(0.)),
                bounds.origin + point(lane_x(e.to, compact), mid), true);
            if let Ok(path) = path.build() { w.paint_path(path, rgb(lane(e.color))); }
        }
        for e in &bottom {
            let mut path = PathBuilder::stroke(px(2.));
            if e.dashed { path = path.dash_array(&[px(3.), px(2.)]); }
            elbow(&mut path, bounds.origin + point(lane_x(e.from, compact), mid),
                bounds.origin + point(lane_x(e.to, compact), px(height)), false);
            if let Ok(path) = path.build() { w.paint_path(path, rgb(lane(e.color))); }
        }
    });
    let node = px(if compact { 8. } else { 11. });
    div().relative().flex_none().w(lane_x(width.max(1), compact) + px(8.)).h(px(height))
        .child(tracks.size_full())
        .child(div().absolute().left(lane_x(column, compact) - node / 2.).top(px(height / 2.) - node / 2.)
            .size(node).rounded_full().border_2().border_color(rgb(color))
            .bg(if merge || stash || head { rgb(BG) } else { rgb(color) })
            .when(head, |s| s.border_color(rgb(color))))
}

impl Repo {
    pub(super) fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        use gpui_component::{IconName, IconNamed};
        let status = self.data.as_ref().map(|s| &s.status);
        let branch = status.map(|s| format!("{}   ↑{}  ↓{}", s.branch.as_deref().unwrap_or(
            if s.head_id.is_some() { "Detached" } else { "Unborn" }), s.ahead, s.behind)).unwrap_or_default();
        let behind = status.map_or(0, |s| s.behind);
        let ahead = status.map_or(0, |s| s.ahead);
        let undo_label = self.journal.as_ref().and_then(|j| j.undo_label());
        let redo_label = self.journal.as_ref().and_then(|j| j.redo_label());
        let undo_tip = undo_label.as_ref().map(|l| format!("Undo {l}")).unwrap_or_else(|| "Nothing to undo".into());
        let redo_tip = redo_label.as_ref().map(|l| format!("Redo {l}")).unwrap_or_else(|| "Nothing to redo".into());
        let pull_btn = if behind > 0 {
            icon_text_button(cx, "tb-pull", IconName::ArrowDown.path(), behind.to_string(), format!("Pull ({behind} behind)"), |s, w, _| s.menu(Menu::Pull, w))
        } else {
            icon_button(cx, "tb-pull", IconName::ArrowDown.path(), "Pull", |s, w, _| s.menu(Menu::Pull, w))
        };
        let push_btn = if ahead > 0 {
            icon_text_button(cx, "tb-push", IconName::ArrowUp.path(), ahead.to_string(), format!("Push ({ahead} ahead)"), |s, w, cx| s.run("Push", Git::Push { force: false, skip_lease: false }, w, cx))
        } else {
            icon_button(cx, "tb-push", IconName::ArrowUp.path(), "Push", |s, w, cx| s.run("Push", Git::Push { force: false, skip_lease: false }, w, cx))
        };
        bar().id("toolbar").overflow_x_scroll()
            .child(icon_button(cx, "tb-sidebar", if self.sidebar { IconName::PanelLeftClose.path() } else { IconName::PanelLeftOpen.path() }, "Toggle sidebar", |s, _, _| s.sidebar = !s.sidebar))
            .child(row().px_2().gap_1p5().max_w(px(220.)).child(icon("icons/git-branch.svg", 14., GREEN)).child(label(branch, GREEN)))
            .child(icon_button(cx, "tb-undo", IconName::Undo2.path(), undo_tip, |s, w, cx| s.undo(false, w, cx)).when(undo_label.is_none(), |s| s.opacity(0.4)))
            .child(icon_button(cx, "tb-redo", IconName::Redo2.path(), redo_tip, |s, w, cx| s.undo(true, w, cx)).when(redo_label.is_none(), |s| s.opacity(0.4)))
            .child(icon_button(cx, "tb-refresh", "icons/refresh-cw.svg", "Refresh (⌘R)", |s, w, cx| s.refresh(w, cx)))
            .child(icon_button(cx, "tb-fetch", "icons/cloud-download.svg", "Fetch all remotes", |s, w, cx| s.run("Fetch", Git::Fetch { remote: None, prune: true }, w, cx)))
            .child(pull_btn)
            .child(push_btn)
            .child(icon_button(cx, "tb-branch", "icons/git-branch.svg", "New branch at HEAD", |s, w, cx| s.new_branch("HEAD", w, cx)))
            .child(icon_button(cx, "tb-stash", IconName::Inbox.path(), "Stash changes", |s, w, cx| s.stash(w, cx)))
            .child(icon_button(cx, "tb-compare", "icons/git-compare.svg", "Compare refs", |s, w, cx| s.compare_form(w, cx)))
            .child(icon_button(cx, "tb-tools", IconName::Settings2.path(), "Tools", |s, w, _| s.menu(Menu::Tools, w)))
            .child(icon_button(cx, "tb-settings", IconName::Settings.path(), "Settings", |s, w, _| s.menu(Menu::Settings, w)))
            .child(div().flex_1())
            .child(Input::new(&self.search).w(px(240.)))
    }

    pub(super) fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        use gpui_component::{IconName, IconNamed};
        let mut list = col().id("sidebar").w(px(240.)).flex_none().bg(rgb(PANEL))
            .overflow_y_scroll().border_r_1().border_color(rgb(LINE));
        let Some(d) = &self.data else { return list };
        if !self.filter.include.is_empty() || !self.filter.exclude.is_empty() || self.filter.pin.is_some() {
            list = list.child(button(cx, "Clear graph filters", |s, w, cx| {
                s.filter = Filter::default();
                s.refresh(w, cx);
            }).text_color(rgb(AMBER)));
        }
        for (i, kind, branches) in [(0, "LOCAL", &d.refs.local), (1, "REMOTE", &d.refs.remote)] {
            list = list.child(section(cx, i, kind, branches.len(), self.sections[i]));
            if !self.sections[i] { continue; }
            for b in branches {
                let mut name = b.name.clone();
                if b.worktree_path.is_some() { name.push_str("  ◇"); }
                if b.remote.is_none() && let Some(number) = self.requests.get(&b.name) { name += &format!("  #{number}"); }
                if b.ahead + b.behind > 0 { name += &format!(" ↑{} ↓{}", b.ahead, b.behind); }
                let b = b.clone();
                let menu = b.clone();
                let target = b.clone();
                let is_head = b.is_head;
                let branch_icon = if is_head { IconName::CircleCheck.path() } else { SharedString::from("icons/git-branch.svg") };
                list = list.child(row().id(SharedString::from(b.full_name.clone())).flex_none().pr_1()
                    .drag_over::<DragBranch>(|s, _, _, _| s.bg(rgb(ACTIVE)))
                    .on_drop(cx.listener(move |s, drag: &DragBranch, w, cx| {
                        if drag.0.is_head != target.is_head {
                            let other = if target.is_head { &drag.0 } else { &target };
                            s.menu(Menu::Branch(other.clone()), w);
                        } else {
                            s.notice = Some(("Drag between the current branch and another branch to merge or rebase.".into(), AMBER));
                        }
                        cx.notify();
                    }))
                    .child(row().flex_1().py_1().px_2().gap_1p5().id("ref")
                        .child(icon(branch_icon, 13., if is_head { GREEN } else { DIM }))
                        .child(label(name, if is_head { GREEN } else { TEXT }).flex_1())
                        .on_drag(DragBranch(b.clone()), |drag, _, _, cx| cx.new(|_| DragLabel(drag.0.name.clone())))
                        .cursor_pointer().hover(|s| s.bg(rgb(LINE))).on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                            if e.click_count() > 1 { s.checkout(&b, w, cx); }
                            else { s.inspect(b.target.clone(), e.modifiers().secondary(), w, cx); }
                        })))
                    .child(icon_button_sm(cx, SharedString::from(format!("branch-menu:{}", menu.full_name)), IconName::Ellipsis.path(), "Branch actions", move |s, w, _| s.menu(Menu::Branch(menu.clone()), w))));
            }
        }
        list = list.child(section(cx, 2, "REMOTES", d.refs.remotes.len(), self.sections[2]));
        if self.sections[2] {
            for r in &d.refs.remotes {
                let r = r.clone();
                let remote = r.name.clone();
                list = list.child(icon_text_button(cx, SharedString::from(format!("remote:{}", r.name)), IconName::Globe.path(), r.name.clone(), "Remote actions", move |s, w, _| s.menu(Menu::Remote(r.clone()), w))
                    .bg(transparent_black()).w_full().drag_over::<DragBranch>(|s, _, _, _| s.bg(rgb(ACTIVE)))
                    .on_drop(cx.listener(move |s, drag: &DragBranch, w, cx| {
                        if drag.0.remote.is_none() {
                            s.push_branch(drag.0.name.clone(), remote.clone(), w, cx);
                        }
                    })));
            }
            list = list.child(icon_text_button(cx, "add-remote", IconName::Plus.path(), "Remote", "Add remote", |s, w, cx| s.add_remote(w, cx)).bg(transparent_black()).text_color(rgb(BLUE)));
        }
        list = list.child(section(cx, 3, "WORKTREES", d.trees.len(), self.sections[3]));
        if self.sections[3] {
            for (i, t) in d.trees.iter().enumerate() {
                let t = t.clone();
                let title = t.branch_short.as_deref().unwrap_or(&t.name).to_string();
                list = list.child(icon_text_button(cx, ("worktree", i), IconName::Folder.path(), title, "Worktree actions", move |s, w, _| s.menu(Menu::Tree(t.clone()), w))
                    .bg(transparent_black()).w_full());
            }
            list = list.child(icon_text_button(cx, "add-worktree", IconName::Plus.path(), "Worktree", "Add worktree", |s, w, cx| s.add_tree(w, cx)).bg(transparent_black()).text_color(rgb(BLUE)));
        }
        list = list.child(section(cx, 4, "PULL REQUESTS", self.prs.len(), self.sections[4]));
        if self.sections[4] {
            if self.prs.is_empty() {
                list = list.child(label("No open requests", DIM).px_2().text_xs());
            }
            for pr in &self.prs {
                let url = pr.url.clone();
                list = list.child(icon_text_button(cx, ("pr", pr.number), "icons/git-pull-request.svg", format!("#{}  {}", pr.number, pr.title), "Open pull request in browser", move |_, _, cx| {
                    if url.starts_with("https://") || url.starts_with("http://") { cx.open_url(&url); }
                }).bg(transparent_black()).w_full());
            }
        }
        list = list.child(section(cx, 5, "STASHES", d.refs.stashes.len(), self.sections[5]));
        if self.sections[5] {
            for st in &d.refs.stashes {
                let st = st.clone();
                list = list.child(icon_text_button(cx, ("stash", st.index), IconName::Inbox.path(), format!("#{}  {}", st.index, st.message), "Stash actions", move |s, w, _| s.menu(Menu::Stash(st.clone()), w))
                    .bg(transparent_black()).w_full());
            }
        }
        list = list.child(section(cx, 6, "TAGS", d.refs.tags.len(), self.sections[6]));
        if self.sections[6] {
            for t in &d.refs.tags {
                let t = t.clone();
                list = list.child(icon_text_button(cx, SharedString::from(format!("tag:{}", t.name)), "icons/tag.svg", t.name.clone(), "Tag actions", move |s, w, _| s.menu(Menu::Tag(t.clone()), w))
                    .bg(transparent_black()).w_full());
            }
        }
        list.child(div().flex_1()).child(icon_text_button(cx, "open-reflog", "icons/history.svg", "Reflog", "Open reflog viewer", |s, w, cx| s.reflog("HEAD".into(), w, cx)).m_2())
    }

    pub(super) fn checkout(&mut self, b: &refs::BranchInfo, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = &b.worktree_path {
            self.back(w);
            cx.emit(OpenTab(path.clone()));
        } else {
            self.run("Checkout", Git::Checkout { target: b.name.clone(), remote: b.remote.is_some(), auto_stash: true }, w, cx);
        }
    }

    pub(super) fn inspect(&mut self, id: String, compare: bool, w: &mut Window, cx: &mut Context<Self>) {
        if compare && let Some(from) = self.selected_id.clone() {
            self.compare(from, id, w, cx);
            return;
        }
        self.screen = Screen::Main;
        self.patch = None;
        self.selected_id = Some(id.clone());
        self.focus.focus(w);
        if let Some(i) = self.position() { self.graph_scroll.scroll_to_item(i, ScrollStrategy::Center); }
        self.read("Reading commit", w, cx, move |r| diff::commit_detail(r, &id),
            |s, detail, _, _| s.selection = Selection::Commit(detail));
    }

    pub(super) fn compare(&mut self, from: String, to: String, w: &mut Window, cx: &mut Context<Self>) {
        let ignore = self.ignore;
        self.read("Comparing", w, cx, move |r| diff::compare(r, &from, &to, ignore),
            |s, data, w, _| {
                s.changes(w);
                s.selected_id = Some(data.to_id.clone());
                s.selection = Selection::Compare(data);
            });
    }

    pub(super) fn search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value();
        if query.trim().is_empty() {
            self.results = None;
            self.cancel_read();
            cx.notify();
            return;
        }
        self.read("Searching", w, cx, move |r| {
            let hits = insight::search(r, &query, 50_000)?;
            Ok(hits.ids.into_iter().filter_map(|id| {
                let commit = r.find_commit(id.parse().ok()?).ok()?;
                let text = format!("{}  ·  {}", commit.summary().unwrap_or(""), commit.author().name().unwrap_or(""));
                Some((id, text))
            }).collect())
        }, |s, rows, w, _| {
            s.results = Some(rows);
            s.graph_scroll = UniformListScrollHandle::new();
            s.focus.focus(w);
        });
    }

    fn position(&self) -> Option<usize> {
        let id = self.selected_id.as_ref()?;
        if let Some(results) = &self.results {
            results.iter().position(|(hit, _)| hit == id)
        } else {
            self.data.as_ref()?.graph.rows.iter().position(|r| &r.id == id)
        }
    }

    pub(super) fn navigate(&mut self, down: bool, w: &mut Window, cx: &mut Context<Self>) {
        let i = match (self.position(), down) {
            (None, _) => 0,
            (Some(i), true) => i + 1,
            (Some(0), false) => { self.changes(w); return; }
            (Some(i), false) => i - 1,
        };
        let id = if let Some(results) = &self.results { results.get(i).map(|(id, _)| id) }
            else { self.data.as_ref().and_then(|s| s.graph.rows.get(i)).map(|r| &r.id) };
        if let Some(id) = id { self.inspect(id.clone(), false, w, cx); }
    }

    fn graph_row(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let mut line = row().id(i).h(px(32.)).pr_2().w_full().cursor_pointer().overflow_hidden()
            .hover(|s| s.bg(rgb(LINE)));
        let id = if let Some(results) = &self.results {
            let (id, text) = &results[i];
            line = line.child(label(id[..7].to_string(), BLUE).px_2()).child(label(text.clone(), TEXT));
            id.clone()
        } else {
            let graph = &self.data.as_ref().unwrap().graph;
            let r = &graph.rows[i];
            let id = r.id.clone();
            let base = r.parents.first().cloned();
            let stash = r.stash_index.and_then(|index| self.data.as_ref()?.refs.stashes.get(index)).cloned();
            line = line.on_mouse_down(MouseButton::Right, cx.listener(move |s, _, w, cx| {
                    let menu = match &stash {
                        Some(stash) => Menu::Stash(stash.clone()),
                        None => Menu::Commit(id.clone(), base.clone()),
                    };
                    s.menu(menu, w);
                    cx.notify();
                }));
            let mut refs = row().w(px(168.)).flex_none().overflow_hidden().gap_1();
            for tag in r.refs.iter().take(3) {
                let color = if tag.is_current || tag.kind == "head" { lane(r.color) }
                    else if tag.kind == "tag" { AMBER } else if tag.kind == "remote" { DIM } else { BLUE };
                let suffix = if tag.worktree_path.is_some() { " ◇" } else { "" };
                refs = refs.child(pill(format!("{}{suffix}", tag.name), color, tag.is_current));
            }
            line = line.child(refs).child(lanes(r, graph.max_width.min(16).max(r.width), self.compact, r.refs.iter().any(|t| t.is_current)));
            line = line.child(label(r.summary.clone(), if r.stash_index.is_some() { AMBER } else { TEXT }).flex_1())
                .child(label(r.author.clone(), DIM).text_xs().w(px(92.)).flex_none())
                .child(label(ago(r.time), DIM).text_xs().w(px(72.)).flex_none())
                .child(label(r.short_id.clone(), DIM).text_xs().w(px(64.)).flex_none());
            r.id.clone()
        };
        line.h(px(if self.compact { 22. } else { 28. }))
            .when(self.selected_id.as_ref() == Some(&id), |s| s.bg(rgb(ACTIVE)))
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| s.inspect(id.clone(), e.modifiers().secondary(), w, cx)))
    }

    pub(super) fn history(&self, cx: &Context<Self>) -> Div {
        let Some(d) = &self.data else { return col().flex_1() };
        let count = self.results.as_ref().map_or(d.graph.rows.len(), Vec::len);
        let st = &d.status;
        let changes = format!("// WIP     {} unstaged   ·   {} staged   ·   {} conflicts", st.unstaged.len(), st.staged.len(), st.conflicted.len());
        col().flex_1().overflow_hidden()
            .when(self.results.is_some(), |s| s.child(bar().child(label(format!("{count} search results"), BLUE).flex_1())
                .child(button(cx, "Clear", |s, w, cx| {
                    s.results = None;
                    s.search.update(cx, |state, cx| state.set_value("", w, cx));
                    s.focus.focus(w);
                }))))
            .child(row().flex_none().px_2().h(px(24.)).bg(rgb(PANEL)).border_b_1().border_color(rgb(LINE)).text_xs()
                .child(label("BRANCH / TAG", DIM).w(px(168.)).flex_none())
                .child(label("GRAPH", DIM).w(lane_x(d.graph.max_width.min(16).max(1), self.compact) + px(8.)).flex_none())
                .child(label("COMMIT MESSAGE", DIM).flex_1())
                .child(label("AUTHOR", DIM).w(px(92.)).flex_none())
                .child(label("DATE", DIM).w(px(72.)).flex_none())
                .child(label("SHA", DIM).w(px(64.)).flex_none()))
            .child(button(cx, changes, |s, w, _| s.changes(w)).rounded_none().py_2().text_color(rgb(GREEN))
                .when(matches!(self.selection, Selection::Worktree), |s| s.bg(rgb(ACTIVE))))
            .when(count == 0, |s| s.child(label("No commits to display", DIM).p_4()))
            .child(uniform_list("graph", count, cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                range.map(|i| s.graph_row(i, cx)).collect::<Vec<_>>()
            })).track_scroll(self.graph_scroll.clone()).flex_1())
            .when(d.graph.has_more && self.results.is_none(), |s| s.child(
                button(cx, "Load 2,000 more", |s, w, cx| { s.limit += 2000; s.refresh(w, cx); })))
    }
}

fn section(cx: &Context<Repo>, index: usize, title: &str, count: usize, open: bool) -> Stateful<Div> {
    use gpui_component::{IconName, IconNamed};
    row().id(("section", index)).flex_none().w_full().px_2().py_1().mt_1().gap_1()
        .cursor_pointer().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(DIM))
        .hover(|s| s.bg(rgb(LINE)).text_color(rgb(TEXT)))
        .child(svg().path(if open { IconName::ChevronDown.path() } else { IconName::ChevronRight.path() }).size(px(12.)).flex_none())
        .child(label(format!("{title}  {count}"), DIM).flex_1())
        .on_click(cx.listener(move |this, _, _, cx| {
            this.sections[index] = !this.sections[index];
            cx.notify();
        }))
}
