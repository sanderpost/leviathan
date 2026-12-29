use super::*;
use crate::{branch_tree, pills::group_pills};
use gpui_component::IconNamed;
use tools::Menu;

struct DragBranch(refs::BranchInfo);

fn metrics(compact: bool) -> (f32, f32, f32, f32) {
    if compact { (COMPACT_ROW, COMPACT_LANE, COMPACT_NODE, 1.5) }
    else { (ROW_HEIGHT, LANE_WIDTH, NODE_RADIUS, 2.2) }
}

fn lane_x(col: usize, compact: bool) -> Pixels {
    let (_, width, _, _) = metrics(compact);
    px(GRAPH_INSET + width * col as f32 + width / 2.)
}

fn elbow(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>, vertical_first: bool) {
    path.move_to(from);
    if (from.x - to.x).abs() < px(0.5) {
        path.line_to(to);
        return;
    }
        let radius = 4.;
        if vertical_first {
            let mid_y = to.y;
            let dir = if to.x > from.x { 1. } else { -1. };
            path.line_to(point(from.x, mid_y - px(radius)));
            path.line_to(point(from.x + px(dir * radius), mid_y));
            path.line_to(to);
        } else {
            let dir = if to.x > from.x { 1. } else { -1. };
            path.line_to(point(to.x - px(dir * radius), from.y));
            path.line_to(point(to.x, from.y + px(radius)));
            path.line_to(to);
        }
}

fn graph_width(lanes: usize, compact: bool) -> Pixels {
    let (_, width, _, _) = metrics(compact);
    px((width * lanes.max(1) as f32 + GRAPH_INSET * 2.).max(if compact { 48. } else { 68. }))
}

fn lanes(r: &graph::GraphRow, width: usize, compact: bool, head: bool, wip: bool) -> Div {
    let (top, bottom, column, color, merge, stash, author) = (
        r.top.clone(), r.bottom.clone(), r.column, lane(r.color), r.parents.len() > 1, r.stash_index.is_some(), r.author.clone(),
    );
    let (height, _, node_r, stroke) = metrics(compact);
    let tracks = canvas(|_, _, _| (), move |bounds, _, w, _| {
        let mid = px(height / 2.);
        for e in &top {
            let mut path = PathBuilder::stroke(px(stroke));
            if e.dashed { path = path.dash_array(&[px(1.5), px(4.)]); }
            elbow(&mut path, bounds.origin + point(lane_x(e.from, compact), px(0.)),
                bounds.origin + point(lane_x(e.to, compact), mid), true);
            if let Ok(path) = path.build() { w.paint_path(path, rgb(lane(e.color))); }
        }
        for e in &bottom {
            let mut path = PathBuilder::stroke(px(stroke));
            if e.dashed { path = path.dash_array(&[px(1.5), px(4.)]); }
            elbow(&mut path, bounds.origin + point(lane_x(e.from, compact), mid),
                bounds.origin + point(lane_x(e.to, compact), px(height)), false);
            if let Ok(path) = path.build() { w.paint_path(path, rgb(lane(e.color))); }
        }
        if wip {
            let mut path = PathBuilder::stroke(px(stroke)).dash_array(&[px(1.5), px(4.)]);
            path.move_to(bounds.origin + point(lane_x(column, compact), px(0.)));
            path.line_to(bounds.origin + point(lane_x(column, compact), mid));
            if let Ok(path) = path.build() { w.paint_path(path, rgb(color)); }
        }
    });
    let node = px(node_r * 2.);
    let initials = initials(&author);
    div().relative().flex_none().w(graph_width(width, compact)).h(px(height))
        .child(tracks.size_full())
        .when(head, |s| s.child(div().absolute()
            .left(lane_x(column, compact) - px(node_r + 4.))
            .top(px(height / 2.) - px(node_r + 4.))
            .size(px((node_r + 4.) * 2.))
            .rounded_full().bg(rgb(mix(SURFACE, color, 0.28)))))
        .child(div().absolute().left(lane_x(column, compact) - node / 2.).top(px(height / 2.) - node / 2.)
            .size(node).rounded_full()
            .bg(if merge || stash { rgb(SURFACE) } else { rgb(color) })
            .border_2().border_color(rgb(color))
            .when(merge, |s| s.child(div().m(px(3.)).size(px(node_r)).rounded_full().bg(rgb(SURFACE))))
            .when(!compact && !merge && !stash, |s| s.flex().items_center().justify_center()
                .child(div().text_color(rgb(NODE_INK)).text_size(px(8.)).font_weight(FontWeight::BOLD).child(initials))))
}

impl Repo {
    pub(super) fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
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
            icon_text_button(cx, "tb-pull", "icons/arrow-down.svg", format!("Pull {behind}"), format!("Pull ({behind} behind)"), |s, w, _| s.menu(Menu::Pull, w))
        } else {
            icon_button(cx, "tb-pull", "icons/arrow-down.svg", "Pull", |s, w, _| s.menu(Menu::Pull, w))
        };
        let push_btn = if ahead > 0 {
            icon_text_button(cx, "tb-push", "icons/arrow-up.svg", format!("Push {ahead}"), format!("Push ({ahead} ahead)"), |s, w, cx| s.run("Push", Git::Push { force: false, skip_lease: false }, w, cx))
        } else {
            icon_button(cx, "tb-push", "icons/arrow-up.svg", "Push", |s, w, cx| s.run("Push", Git::Push { force: false, skip_lease: false }, w, cx))
        };
        bar().id("toolbar").overflow_x_scroll()
            .child(icon_button(cx, "tb-sidebar", "icons/panel-left.svg", "Toggle sidebar", |s, _, _| s.sidebar = !s.sidebar))
            .child(row().px_2().gap_1p5().max_w(px(240.)).child(icon("icons/git-branch.svg", 13., ADDED)).child(label(branch, TEXT).text_xs()))
            .child(icon_button(cx, "tb-undo", "icons/undo.svg", undo_tip, |s, w, cx| s.undo(false, w, cx)).when(undo_label.is_none(), |s| s.opacity(0.35)))
            .child(icon_button(cx, "tb-redo", "icons/redo.svg", redo_tip, |s, w, cx| s.undo(true, w, cx)).when(redo_label.is_none(), |s| s.opacity(0.35)))
            .child(icon_button(cx, "tb-refresh", "icons/refresh-cw.svg", "Refresh", |s, w, cx| s.refresh(w, cx)))
            .child(icon_button(cx, "tb-fetch", "icons/cloud-download.svg", "Fetch all remotes", |s, w, cx| s.run("Fetch", Git::Fetch { remote: None, prune: true }, w, cx)))
            .child(pull_btn)
            .child(push_btn)
            .child(icon_button(cx, "tb-head", "icons/git-branch.svg", "Jump to HEAD", |s, w, cx| s.jump_to_head(w, cx)))
            .child(icon_button(cx, "tb-branch", "icons/git-branch.svg", "New branch at HEAD", |s, w, cx| s.new_branch("HEAD", w, cx)))
            .child(icon_button(cx, "tb-stash", "icons/inbox.svg", "Stash changes", |s, w, cx| s.stash(w, cx)))
            .child(icon_button(cx, "tb-compare", "icons/git-compare.svg", "Compare refs", |s, w, cx| s.compare_form(w, cx)))
            .child(icon_button(cx, "tb-tools", "icons/settings.svg", "Tools", |s, w, _| s.menu(Menu::Tools, w)))
            .child(icon_button(cx, "tb-settings", "icons/settings.svg", "Settings", |s, w, _| s.menu(Menu::Settings, w)))
            .child(div().flex_1())
            .child(icon("icons/search.svg", 13., DIM))
            .child(Input::new(&self.search).w(px(230.)))
    }

    fn matches_filter(&self, name: &str, cx: &App) -> bool {
        let q = self.sidebar_filter.read(cx).value();
        q.trim().is_empty() || name.to_lowercase().contains(&q.to_lowercase())
    }

    pub(super) fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        use gpui_component::{IconName, IconNamed};
        let mut list = col().id("sidebar").w(px(SIDEBAR_WIDTH)).flex_none().bg(rgb(PANEL))
            .border_r_1().border_color(rgb(LINE));
        list = list.child(row().flex_none().px_2().py_1p5().gap_1()
            .child(icon("icons/search.svg", 12., DIM))
            .child(Input::new(&self.sidebar_filter).flex_1()));
        let Some(d) = &self.data else { return list.child(div().flex_1()) };
        if !self.filter.include.is_empty() || !self.filter.exclude.is_empty() || self.filter.pin.is_some() {
            list = list.child(button(cx, "Show all branches", |s, w, cx| {
                s.filter = Filter::default();
                s.refresh(w, cx);
            }).text_color(rgb(ACCENT)).mx_2());
        }
        let mut scroll = col();
        let local: Vec<_> = d.refs.local.iter().filter(|b| self.matches_filter(&b.name, cx)).cloned().collect();
        scroll = scroll.child(section(cx, 0, "LOCAL", "icons/laptop.svg", local.len(), self.sections[0]));
        if self.sections[0] {
            scroll = self.branch_tree_view(scroll, &local, None, 0, cx);
        }
        let remote: Vec<_> = d.refs.remote.iter().filter(|b| self.matches_filter(&b.name, cx)).cloned().collect();
        scroll = scroll.child(section(cx, 1, "REMOTE", "icons/cloud.svg", remote.len(), self.sections[1]));
        if self.sections[1] {
            for r in &d.refs.remotes {
                let branches: Vec<_> = remote.iter().filter(|b| b.remote.as_deref() == Some(r.name.as_str())).cloned().collect();
                let remote = r.clone();
                scroll = scroll.child(row().id(SharedString::from(format!("remote-h:{}", r.name))).flex_none().h(px(22.)).px_3().gap_1()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER)))
                    .child(icon("icons/cloud.svg", 12., DIM))
                    .child(label(r.name.clone(), TEXT).text_xs().flex_1())
                    .child(label(branches.len().to_string(), MUTED).text_xs())
                    .on_click(cx.listener(move |s, _, w, _| s.menu(Menu::Remote(remote.clone()), w)))
                    .drag_over::<DragBranch>(|s, _, _, _| s.bg(rgb(ACTIVE)))
                    .on_drop({
                        let name = r.name.clone();
                        cx.listener(move |s, drag: &DragBranch, w, cx| {
                            if drag.0.remote.is_none() { s.push_branch(drag.0.name.clone(), name.clone(), w, cx); }
                        })
                    }));
                scroll = self.branch_tree_view(scroll, &branches, Some(&format!("{}/", r.name)), 1, cx);
            }
            scroll = scroll.child(icon_text_button(cx, "add-remote", IconName::Plus.path(), "Add remote", "Add remote", |s, w, cx| s.add_remote(w, cx)).text_color(rgb(ACCENT)).mx_2());
        }
        scroll = scroll.child(section(cx, 3, "WORKTREES", "icons/folder.svg", d.trees.len(), self.sections[3]));
        if self.sections[3] {
            for (i, t) in d.trees.iter().enumerate() {
                let t = t.clone();
                let title = t.branch_short.clone().unwrap_or_else(|| t.name.clone());
                scroll = scroll.child(row().id(("worktree", i)).flex_none().h(px(22.)).px_3().gap_1()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER)))
                    .child(icon("icons/folder.svg", 12., DIM))
                    .child(label(title, TEXT).text_xs().flex_1())
                    .on_click(cx.listener(move |s, _, w, _| s.menu(Menu::Tree(t.clone()), w))));
            }
        }
        scroll = scroll.child(section(cx, 5, "STASHES", "icons/history.svg", d.refs.stashes.len(), self.sections[5]));
        if self.sections[5] {
            for st in &d.refs.stashes {
                let st = st.clone();
                scroll = scroll.child(row().id(("stash", st.index)).flex_none().h(px(22.)).px_3().gap_1()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER)))
                    .child(label(st.message.clone(), TEXT).text_xs().flex_1())
                    .child(label(format!("#{}", st.index), MUTED).text_xs())
                    .on_click(cx.listener(move |s, _, w, _| s.menu(Menu::Stash(st.clone()), w))));
            }
        }
        scroll = scroll.child(section(cx, 4, "MERGE REQUESTS", "icons/git-pull-request.svg", self.prs.len(), self.sections[4]));
        if self.sections[4] {
            if self.prs.is_empty() {
                scroll = scroll.child(label("No open requests", MUTED).px_3().text_xs());
            }
            for pr in &self.prs {
                let url = pr.url.clone();
                scroll = scroll.child(row().id(("pr", pr.number)).flex_none().h(px(22.)).px_3()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER)))
                    .child(label(format!("#{}  {}", pr.number, pr.title), TEXT).text_xs().flex_1())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        if url.starts_with("https://") || url.starts_with("http://") { cx.open_url(&url); }
                    })));
            }
        }
        scroll = scroll.child(section(cx, 6, "TAGS", "icons/tag.svg", d.refs.tags.len(), self.sections[6]));
        if self.sections[6] {
            for t in d.refs.tags.iter().filter(|t| self.matches_filter(&t.name, cx)) {
                let t = t.clone();
                let target = t.target.clone();
                scroll = scroll.child(row().id(SharedString::from(format!("tag:{}", t.name))).flex_none().h(px(22.)).px_3().gap_1()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER)))
                    .child(icon("icons/tag.svg", 12., DIM))
                    .child(label(t.name.clone(), TEXT).text_xs().flex_1())
                    .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                        if e.click_count() > 1 { s.menu(Menu::Tag(t.clone()), w); }
                        else { s.inspect(target.clone(), false, w, cx); }
                    })));
            }
        }
        list.child(scroll.id("sidebar-scroll").overflow_y_scroll().flex_1()).child(row().flex_none().h(px(32.)).px_3().gap_2().border_t_1().border_color(rgb(LINE))
            .cursor_pointer().hover(|s| s.bg(rgb(HOVER)))
            .child(icon("icons/history.svg", 13., DIM))
            .child(label("Reflog", TEXT).text_xs())
            .id("open-reflog")
            .on_click(cx.listener(|s, _, w, cx| s.reflog("HEAD".into(), w, cx))))
    }

    fn branch_tree_view(&self, mut scroll: Div, branches: &[refs::BranchInfo], strip: Option<&str>, depth: usize, cx: &Context<Self>) -> Div {
        let _ = depth;
        let nodes = branch_tree::build(branches, strip);
        self.paint_nodes(nodes, depth, &mut scroll, cx);
        scroll
    }

    fn paint_nodes(&self, nodes: Vec<branch_tree::Node>, depth: usize, scroll: &mut Div, cx: &Context<Self>) {
        for node in nodes {
            if let Some(branch) = node.branch {
                let row = self.branch_row(branch, node.name, depth, cx);
                *scroll = std::mem::replace(scroll, div()).child(row);
            } else {
                let open = branch_tree::contains_head(&node) || !self.sidebar_filter.read(cx).value().is_empty();
                let folder = row().id(SharedString::from(format!("folder:{}", node.path)))
                    .flex_none().h(px(22.)).pl(px(14. + depth as f32 * 14.)).pr_2().gap_1()
                    .child(icon("icons/folder.svg", 11., DIM))
                    .child(label(node.name.clone(), DIM).text_xs().flex_1())
                    .child(label(branch_tree::leaf_count(&node).to_string(), MUTED).text_xs());
                *scroll = std::mem::replace(scroll, div()).child(folder);
                if open {
                    self.paint_nodes(node.children, depth + 1, scroll, cx);
                }
            }
        }
    }

    fn branch_row(&self, b: refs::BranchInfo, display: String, depth: usize, cx: &Context<Self>) -> Stateful<Div> {
        let target = b.clone();
        let menu = b.clone();
        let inspect = b.clone();
        let is_head = b.is_head;
        row().id(SharedString::from(b.full_name.clone())).flex_none().h(px(22.))
            .pl(px(14. + depth as f32 * 14.)).pr_1().gap_1()
            .when(is_head, |s| s.bg(rgb(mix(PANEL, ACCENT, 0.16))))
            .hover(|s| s.bg(rgb(HOVER)))
            .drag_over::<DragBranch>(|s, _, _, _| s.bg(rgb(ACTIVE)))
            .on_drop(cx.listener(move |s, drag: &DragBranch, w, cx| {
                if drag.0.is_head != target.is_head {
                    let other = if target.is_head { &drag.0 } else { &target };
                    s.menu(Menu::Branch(other.clone()), w);
                }
                cx.notify();
            }))
            .child(icon(if is_head { "icons/check.svg" } else { "icons/git-branch.svg" }, 12., if is_head { ADDED } else { DIM }))
            .child(label(display, TEXT).text_xs().flex_1().when(is_head, |s| s.font_weight(FontWeight::SEMIBOLD)))
            .when(b.ahead > 0, |s| s.child(label(format!("{}↑", b.ahead), DIM).text_xs()))
            .when(b.behind > 0, |s| s.child(label(format!("{}↓", b.behind), DIM).text_xs()))
            .child(icon_button_sm(cx, SharedString::from(format!("branch-menu:{}", menu.full_name)), gpui_component::IconName::Ellipsis.path(), "Branch actions", move |s, w, _| s.menu(Menu::Branch(menu.clone()), w)))
            .on_drag(DragBranch(b.clone()), |drag, _, _, cx| cx.new(|_| DragLabel(drag.0.name.clone())))
            .cursor_pointer()
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                if e.click_count() > 1 { s.checkout(&inspect, w, cx); }
                else { s.inspect(inspect.target.clone(), e.modifiers().secondary(), w, cx); }
            }))
    }

    pub(super) fn checkout(&mut self, b: &refs::BranchInfo, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = &b.worktree_path {
            self.back(w);
            cx.emit(OpenTab(path.clone()));
            return;
        }
        if b.remote.is_some() {
            self.offer_upstream_sync(b.clone(), w, cx);
            return;
        }
        self.run("Checkout", Git::Checkout { target: b.name.clone(), remote: false, auto_stash: true }, w, cx);
    }

    pub(super) fn offer_upstream_sync(&mut self, remote: refs::BranchInfo, w: &mut Window, cx: &mut Context<Self>) {
        let plan = Repository::open(&self.info.path).ok().and_then(|repo| upstream::plan(&repo, &remote.name).ok());
        let Some(plan) = plan else {
            self.run("Checkout", Git::Checkout { target: remote.name.clone(), remote: true, auto_stash: true }, w, cx);
            return;
        };
        if plan.relation != "behind" && plan.relation != "diverged" {
            self.run("Checkout", Git::Checkout { target: remote.name.clone(), remote: true, auto_stash: true }, w, cx);
            return;
        }
        let local = plan.local.clone().unwrap_or_default();
        let diverged = plan.relation == "diverged";
        let mut message = if diverged {
            let lost = plan.lost.iter().map(|c| format!("{} {}", c.short_id, c.summary)).collect::<Vec<_>>().join("\n");
            format!("Local {local} has commits that are not on {}. Resetting discards them:\n{lost}", plan.remote)
        } else {
            format!("Your local {local} is behind {}. Fast-forward local {local} to {}?", plan.remote, plan.remote)
        };
        if plan.dirty {
            message.push_str("\nThe working tree has uncommitted changes. Stash them first; they will not be discarded silently.");
        } else if !plan.checked_out {
            message.push_str(&format!("\n{local} is not checked out, so only the branch ref will move."));
        }
        let buttons: Vec<&str> = if diverged {
            if plan.dirty { vec!["Cancel", "Stash and Reset"] } else { vec!["Cancel", "Reset"] }
        } else if plan.dirty {
            vec!["Cancel", "Stash and Fast-forward"]
        } else {
            vec!["Cancel", "Fast-forward"]
        };
        let level = if diverged { PromptLevel::Critical } else { PromptLevel::Warning };
        let answer = w.prompt(level, &message, Some(&self.info.path), &buttons, cx);
        let remote_name = plan.remote.clone();
        cx.spawn_in(w, async move |view, cx| {
            let Ok(index) = answer.await else { return };
            let choice = buttons.get(index).copied().unwrap_or("Cancel");
            if choice == "Cancel" { return; }
            let stash = choice.starts_with("Stash");
            let _ = view.update_in(cx, |this, w, cx| {
                this.run(
                    if diverged { "Reset local branch" } else { "Fast-forward local branch" },
                    Git::UpstreamSync { remote: remote_name.clone(), hard: diverged, stash },
                    w, cx,
                );
            });
        }).detach();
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
        let wip = self.dirty() && self.results.is_none();
        if let Some(results) = &self.results {
            results.iter().position(|(hit, _)| hit == id)
        } else {
            self.data.as_ref()?.graph.rows.iter().position(|r| &r.id == id).map(|i| i + wip as usize)
        }
    }

    pub(super) fn navigate(&mut self, down: bool, w: &mut Window, cx: &mut Context<Self>) {
        let i = match (self.position(), down) {
            (None, _) => 0,
            (Some(i), true) => i + 1,
            (Some(0), false) => { self.changes(w); return; }
            (Some(i), false) => i - 1,
        };
        if self.dirty() && self.results.is_none() && i == 0 {
            self.changes(w);
            return;
        }
        let idx = if self.dirty() && self.results.is_none() { i.saturating_sub(1) } else { i };
        let id = if let Some(results) = &self.results { results.get(i).map(|(id, _)| id) }
            else { self.data.as_ref().and_then(|s| s.graph.rows.get(idx)).map(|r| &r.id) };
        if let Some(id) = id { self.inspect(id.clone(), false, w, cx); }
    }

    fn wip_row(&self, cx: &Context<Self>) -> Stateful<Div> {
        let st = &self.data.as_ref().unwrap().status;
        let head = st.head_id.as_ref().and_then(|id| self.data.as_ref()?.graph.rows.iter().find(|r| &r.id == id));
        let column = head.map(|r| r.column).unwrap_or(0);
        let color = head.map(|r| lane(r.color)).unwrap_or(lane(0));
        let selected = matches!(self.selection, Selection::Worktree) && self.selected_id.is_none();
        let (height, _, _, _) = metrics(self.compact);
        let graph_w = graph_width(self.data.as_ref().unwrap().graph.max_width.min(16).max(1), self.compact);
        let tracks = {
            let compact = self.compact;
            canvas(|_, _, _| (), move |bounds, _, w, _| {
                let mut path = PathBuilder::stroke(px(2.)).dash_array(&[px(1.5), px(4.)]);
                let x = lane_x(column, compact);
                path.move_to(bounds.origin + point(x, px(height / 2. + 6.)));
                path.line_to(bounds.origin + point(x, px(height)));
                if let Ok(path) = path.build() { w.paint_path(path, rgb(color)); }
            })
        };
        let mut counts = row().gap_2().px_2();
        counts = counts.child(label("// WIP", TEXT).font_family(mono_font()).text_xs().font_weight(FontWeight::SEMIBOLD));
        if !st.unstaged.is_empty() { counts = counts.child(label(format!("{}", st.unstaged.len()), MODIFIED).text_xs()); }
        if !st.staged.is_empty() { counts = counts.child(label(format!("{}", st.staged.len()), ADDED).text_xs()); }
        if !st.conflicted.is_empty() { counts = counts.child(label(format!("{}", st.conflicted.len()), REMOVED).text_xs()); }
        row().id("wip-row").h(px(height)).w_full().cursor_pointer()
            .child(div().w(px(190.)).flex_none())
            .child(div().relative().w(graph_w).h(px(height)).flex_none()
                .child(tracks.size_full())
                .child(div().absolute().left(lane_x(column, self.compact) - px(7.)).top(px(height / 2. - 7.))
                    .size(px(14.)).rounded_full().border_2().border_color(rgb(color)).bg(rgb(SURFACE))))
            .child(counts.flex_1())
            .when(selected, |s| s.bg(rgb(mix(SURFACE, ACCENT, 0.16))).border_1().border_color(rgb(ACCENT)))
            .hover(|s| s.bg(rgb(HOVER)))
            .on_click(cx.listener(|s, _, w, _| s.changes(w)))
    }

    fn ref_pills(&self, r: &graph::GraphRow, cx: &Context<Self>) -> Stateful<Div> {
        let pills = group_pills(&r.refs);
        let color = lane(r.color);
        let expanded = self.hovered_refs.as_deref() == Some(r.id.as_str());
        let row_id = r.id.clone();
        let mut wrap = row().w(px(190.)).flex_none().pl_2().pr_1().gap_1().overflow_hidden().h_full()
            .id(SharedString::from(format!("refs:{}", r.id)))
            .on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                if *hovered { s.hovered_refs = Some(row_id.clone()); }
                else if s.hovered_refs.as_deref() == Some(row_id.as_str()) { s.hovered_refs = None; }
                cx.notify();
            }));
        if pills.is_empty() { return wrap; }
        let show = if expanded { pills.len() } else { 1 };
        for pill_model in pills.iter().take(show) {
            wrap = wrap.child(self.pill_view(pill_model, color, r.id.clone(), cx));
        }
        if !expanded && pills.len() > 1 {
            wrap = wrap.child(div().px_1().h(px(PILL_HEIGHT)).rounded_sm().text_xs()
                .bg(rgb(mix(SURFACE, color, 0.26))).border_1().border_color(rgb(color))
                .child(format!("+{}", pills.len() - 1)));
        }
        wrap
    }

    fn pill_view(&self, pill: &crate::pills::GraphPill, color: u32, commit: String, cx: &Context<Self>) -> Stateful<Div> {
        let checkout_name = pill.remote_name.clone().unwrap_or_else(|| pill.name.clone());
        let remote = pill.remote && !pill.local;
        let mut chip = row().id(SharedString::from(format!("pill:{}:{}", commit, pill.display)))
            .flex_none().h(px(PILL_HEIGHT)).px_1p5().gap_1().rounded_sm().cursor_pointer()
            .bg(rgb(mix(SURFACE, color, if pill.current { 0.30 } else if pill.tag { 0.12 } else { 0.18 })))
            .border_1().border_color(rgb(color));
        if pill.current { chip = chip.child(icon("icons/check.svg", 9., color)); }
        if pill.tag { chip = chip.child(icon("icons/tag.svg", 9., color)); }
        chip = chip.child(label(pill.display.clone(), TEXT).text_xs().when(pill.current, |s| s.font_weight(FontWeight::BOLD)));
        if pill.local { chip = chip.child(icon("icons/laptop.svg", 10., TEXT)); }
        if pill.remote { chip = chip.child(icon("icons/cloud.svg", 10., RENAMED)); }
        chip.on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
            if e.click_count() > 1 {
                if let Some(b) = s.data.as_ref().and_then(|d| {
                    d.refs.local.iter().chain(d.refs.remote.iter()).find(|b| b.name == checkout_name || b.name.ends_with(&format!("/{checkout_name}"))).cloned()
                }) {
                    s.checkout(&b, w, cx);
                }
            } else {
                s.inspect(commit.clone(), e.modifiers().secondary(), w, cx);
            }
        })).when(remote, |s| s.border_color(rgb(DIM)))
    }

    fn graph_row(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let wip = self.dirty() && self.results.is_none();
        if wip && i == 0 { return self.wip_row(cx); }
        let i = if wip { i - 1 } else { i };
        let (height, _, node_r, _) = metrics(self.compact);
        let mut line = row().id(i + 1).h(px(height)).w_full().cursor_pointer().overflow_hidden()
            .hover(|s| s.bg(rgb(HOVER)));
        let id = if let Some(results) = &self.results {
            let (id, text) = &results[i];
            line = line.child(label(id[..7.min(id.len())].to_string(), ACCENT).px_2()).child(label(text.clone(), TEXT));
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
            let selected = self.selected_id.as_ref() == Some(&r.id);
            let head = r.refs.iter().any(|t| t.is_current || t.kind == "head");
            let head_id = self.data.as_ref().and_then(|d| d.status.head_id.clone());
            let wip_into = self.dirty() && head_id.as_deref() == Some(r.id.as_str());
            let node_x = 190. + f32::from(lane_x(r.column, self.compact));
            line = line.child(self.ref_pills(r, cx))
                .child(lanes(r, graph.max_width.min(16).max(r.width), self.compact, head, wip_into));
            line = line.child(label(r.author.clone(), DIM).text_xs().w(px(115.)).flex_none().px_2())
                .child(label(r.summary.clone(), if r.stash_index.is_some() { MODIFIED } else { TEXT }).flex_1().px_2())
                .child(label(r.short_id.clone(), DIM).text_xs().font_family(mono_font()).w(px(72.)).flex_none().px_2());
            if selected {
                line = line.child(div().absolute().left(px(node_x)).right_0().top_0().h(px(height))
                    .bg(rgb(mix(SURFACE, ACCENT, 0.22)))
                    .border_1().border_color(rgb(ACCENT))
                    .rounded_l(px(node_r)));
            }
            r.id.clone()
        };
        line.relative()
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| s.inspect(id.clone(), e.modifiers().secondary(), w, cx)))
    }

    pub(super) fn history(&self, cx: &Context<Self>) -> Div {
        let Some(d) = &self.data else { return col().flex_1().bg(rgb(SURFACE)) };
        let wip = self.dirty() && self.results.is_none();
        let count = self.results.as_ref().map_or(d.graph.rows.len() + wip as usize, Vec::len);
        let graph_w = graph_width(d.graph.max_width.min(16).max(1), self.compact);
        col().flex_1().overflow_hidden().bg(rgb(SURFACE))
            .when(self.results.is_some(), |s| s.child(bar().child(label(format!("{count} matching commits"), ACCENT).flex_1())
                .child(button(cx, "Clear search", |s, w, cx| {
                    s.results = None;
                    s.search.update(cx, |state, cx| state.set_value("", w, cx));
                    s.focus.focus(w);
                }))))
            .child(row().flex_none().h(px(HEADER_HEIGHT)).bg(rgb(PANEL)).border_b_1().border_color(rgb(LINE))
                .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(DIM))
                .child(label("BRANCH / TAG", DIM).w(px(190.)).flex_none().px_2())
                .child(label("GRAPH", DIM).w(graph_w).flex_none().px_2())
                .child(label("AUTHOR", DIM).w(px(115.)).flex_none().px_2())
                .child(label("COMMIT MESSAGE", DIM).flex_1().px_2())
                .child(label("SHA", DIM).w(px(72.)).flex_none().px_2()))
            .when(count == 0, |s| s.child(label("No commits to display", DIM).p_4()))
            .child(uniform_list("graph", count, cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                range.map(|i| s.graph_row(i, cx)).collect::<Vec<_>>()
            })).track_scroll(self.graph_scroll.clone()).flex_1())
            .when(d.graph.has_more && self.results.is_none(), |s| s.child(
                button(cx, "Load more commits", |s, w, cx| { s.limit += 2000; s.refresh(w, cx); }).m_2()))
    }
}

fn section(cx: &Context<Repo>, index: usize, title: &'static str, icon_path: &'static str, count: usize, open: bool) -> Stateful<Div> {
    use gpui_component::{IconName, IconNamed};
    row().id(("section", index)).flex_none().w_full().px_2().h(px(26.)).gap_1()
        .cursor_pointer().bg(rgb(mix(PANEL, WHITE, 0.02)))
        .border_t_1().border_color(rgb(LINE))
        .hover(|s| s.bg(rgb(HOVER)))
        .child(svg().path(if open { IconName::ChevronDown.path() } else { IconName::ChevronRight.path() }).size(px(10.)).text_color(rgb(DIM)).flex_none())
        .child(icon(icon_path, 12., DIM))
        .child(label(title, DIM).text_xs().font_weight(FontWeight::SEMIBOLD).flex_1())
        .child(label(count.to_string(), ACCENT).text_xs().font_weight(FontWeight::SEMIBOLD))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.sections[index] = !this.sections[index];
            cx.notify();
        }))
}
