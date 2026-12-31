use super::*;
use crate::{branch_tree, columns::{self, GraphCol}, pills::{append_detached_worktree_pills, group_pills, row_has_pills}};
use gpui_component::menu::DropdownMenu;
use lyon::tessellation::{LineCap, LineJoin};
use menus::with_menu;
use tools::Menu;

struct DragCol(GraphCol);

struct DragBranch(refs::BranchInfo);

fn metrics(compact: bool) -> (f32, f32, f32, f32) {
    if compact { (COMPACT_ROW, COMPACT_LANE, COMPACT_NODE, 1.5) }
    else { (ROW_HEIGHT, LANE_WIDTH, NODE_RADIUS, 2.2) }
}

fn elbow_radius(compact: bool) -> f32 {
    crate::lane_elbow::elbow_radius(compact)
}

fn lane_x(col: usize, compact: bool) -> Pixels {
    let (_, width, _, _) = metrics(compact);
    px(GRAPH_INSET + width * col as f32 + width / 2.)
}

fn lane_alpha(color: u32, alpha: f32) -> gpui::Rgba {
    let mut c = rgb(color);
    c.a = alpha;
    c
}

fn lane_stroke(width: f32) -> PathBuilder {
    PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(
        StrokeOptions::default()
            .with_line_width(width)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round),
    ))
}

fn elbow(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>, vertical_first: bool, radius: f32) {
    path.move_to(from);
    let Some(geom) = crate::lane_elbow::elbow_geom(
        f32::from(from.x), f32::from(from.y), f32::from(to.x), f32::from(to.y), vertical_first, radius,
    ) else {
        path.line_to(to);
        return;
    };
    if geom.sharp {
        path.line_to(point(px(geom.corner.0), px(geom.corner.1)));
        path.line_to(to);
        return;
    }
    path.line_to(point(px(geom.arc_from.0), px(geom.arc_from.1)));
    path.cubic_bezier_to(
        point(px(geom.arc_to.0), px(geom.arc_to.1)),
        point(px(geom.ctrl_a.0), px(geom.ctrl_a.1)),
        point(px(geom.ctrl_b.0), px(geom.ctrl_b.1)),
    );
    path.line_to(to);
}

fn graph_width(lanes: usize, compact: bool) -> Pixels {
    let (_, width, _, _) = metrics(compact);
    px((width * lanes.max(1) as f32 + GRAPH_INSET * 2.).max(if compact { 48. } else { 68. }))
}

fn lanes(r: &graph::GraphRow, width: usize, compact: bool, head: bool, wip: bool, email: &str, connector: bool) -> Div {
    let (top, bottom, column, color, merge, stash, author) = (
        r.top.clone(), r.bottom.clone(), r.column, lane(r.color), r.parents.len() > 1, r.stash_index.is_some(), r.author.clone(),
    );
    let (height, _, node_r, stroke) = metrics(compact);
    let radius = elbow_radius(compact);
    let tracks = canvas(|_, _, _| (), move |bounds, _, w, _| {
        let mid = px(height / 2.);
        if connector {
            let mut path = lane_stroke(if compact { 1.2 } else { 1.5 });
            path.move_to(bounds.origin + point(px(0.), mid));
            path.line_to(bounds.origin + point(lane_x(column, compact), mid));
            if let Ok(path) = path.build() { w.paint_path(path, lane_alpha(color, 0.75)); }
        }
        let touches = |e: &graph::Edge| e.from == column || e.to == column;
        let mut paint = |edges: &[graph::Edge], y0: f32, y1: f32, vertical_first: bool, only_touch: bool| {
            for e in edges.iter().filter(|e| touches(e) == only_touch) {
                let mut path = lane_stroke(stroke);
                if e.dashed { path = path.dash_array(&[px(1.5), px(4.)]); }
                elbow(&mut path, bounds.origin + point(lane_x(e.from, compact), px(y0)),
                    bounds.origin + point(lane_x(e.to, compact), px(y1)), vertical_first, radius);
                if let Ok(path) = path.build() { w.paint_path(path, rgb(lane(e.color))); }
            }
        };
        paint(&top, 0., height / 2., true, false);
        paint(&bottom, height / 2., height, false, false);
        paint(&top, 0., height / 2., true, true);
        paint(&bottom, height / 2., height, false, true);
        if wip {
            let mut path = lane_stroke(stroke).dash_array(&[px(1.5), px(4.)]);
            path.move_to(bounds.origin + point(lane_x(column, compact), px(0.)));
            path.line_to(bounds.origin + point(lane_x(column, compact), mid));
            if let Ok(path) = path.build() { w.paint_path(path, lane_alpha(color, 0.9)); }
        }
    });
    let initials = initials(&author);
    let bot = crate::avatars::is_bot(&author, email);
    let avatar = (!compact && !merge && !stash && !bot && crate::prefs::get().avatars)
        .then(|| crate::avatars::cached(email)).flatten();
    let node_r = if merge { if compact { 4. } else { 5.5 } } else { node_r };
    let node = px(node_r * 2.);
    let mut mark = div().absolute().left(lane_x(column, compact) - node / 2.).top(px(height / 2.) - node / 2.)
        .size(node).rounded_full();
    if merge {
        let hole = px((node_r - if compact { 1.6 } else { 3. }).max(1.5) * 2.);
        mark = mark.bg(rgb(color)).flex().items_center().justify_center()
            .child(div().size(hole).rounded_full().bg(rgb(SURFACE())));
    } else if stash {
        mark = mark.bg(rgb(SURFACE())).border_2().border_color(rgb(color));
    } else if let Some(path) = avatar {
        let inner = px((node_r - 1.8).max(2.) * 2.);
        mark = mark.bg(rgb(color)).flex().items_center().justify_center().child(
            div().size(inner).rounded_full().overflow_hidden()
                .child(img(path).size(inner).rounded_full()),
        );
    } else {
        mark = mark.bg(rgb(color)).flex().items_center().justify_center();
        if !compact {
            mark = if bot {
                mark.child(icon("icons/gear.svg", 12., 0x111111))
            } else {
                mark.child(div().text_color(gpui::rgba(0x000000d1)).text_size(px(8.5)).font_weight(FontWeight::BLACK).child(initials))
            };
        }
    }
    div().relative().flex_none().w(graph_width(width, compact)).h(px(height))
        .child(tracks.size_full())
        .when(head && !merge, |s| s.child(div().absolute()
            .left(lane_x(column, compact) - px(node_r + 4.))
            .top(px(height / 2.) - px(node_r + 4.))
            .size(px((node_r + 4.) * 2.))
            .rounded_full().bg(lane_alpha(color, 0.28))))
        .child(mark)
}

impl Repo {
    fn forge_noun(&self) -> &'static str {
        if self.forge.as_ref().and_then(|f| f.provider.as_deref()) == Some("gitlab") { "Merge Request" } else { "Pull Request" }
    }

    pub(super) fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let status = self.data.as_ref().map(|s| &s.status);
        let subtitle = status.map(|s| {
            let mut parts = vec![s.branch.clone().unwrap_or_else(|| "detached HEAD".into())];
            if self.info.is_worktree == Some(true) { parts.push("worktree".into()); }
            if s.ahead > 0 { parts.push(format!("↑{}", s.ahead)); }
            if s.behind > 0 { parts.push(format!("↓{}", s.behind)); }
            parts.join("  ")
        }).unwrap_or_default();
        let behind = status.map_or(0, |s| s.behind);
        let ahead = status.map_or(0, |s| s.ahead);
        let dirty = status.is_some_and(|s| !s.staged.is_empty() || !s.unstaged.is_empty() || !s.conflicted.is_empty());
        let undo_label = self.journal.as_ref().and_then(|j| j.undo_label());
        let redo_label = self.journal.as_ref().and_then(|j| j.redo_label());
        let can_undo = undo_label.is_some() && self.busy.is_none();
        let can_redo = redo_label.is_some() && self.busy.is_none();
        let undo_tip = undo_label.as_ref().map(|l| format!("Undo {l}")).unwrap_or_else(|| "Nothing to undo".into());
        let redo_tip = redo_label.as_ref().map(|l| format!("Redo {l}")).unwrap_or_else(|| "Nothing to redo".into());
        let pull_label = if behind > 0 { format!("Pull {behind}") } else { "Pull".into() };
        let push_label = if ahead > 0 { format!("Push {ahead}") } else { "Push".into() };
        let dim = self.file_view_open();
        let live = !dim;
        let pull_btn = icon_text_button_enabled(cx, "tb-pull", "icons/arrow-down-circle.svg", pull_label, "Pull", live, |s, w, cx| {
            if !s.file_view_open() { s.run("Pull", Git::Pull { mode: "merge".into() }, w, cx); }
        });
        let push_btn = icon_text_button_enabled(cx, "tb-push", "icons/arrow-up-circle.svg", push_label, "Push", live, |s, w, cx| {
            if !s.file_view_open() { s.run("Push", Git::Push { force: false, skip_lease: false }, w, cx); }
        });
        let pull_chevron = if live {
            let entity = cx.entity();
            toolbar_chevron("tb-pull-menu").dropdown_menu_with_anchor(gpui::Corner::TopLeft, move |menu, _, cx| {
                let repo = entity.clone();
                entity.read(cx).pull_menu(menu, repo)
            }).into_any_element()
        } else {
            toolbar_chevron_disabled(cx, "tb-pull-menu", "Pull options").into_any_element()
        };
        let push_chevron = if live {
            let entity = cx.entity();
            toolbar_chevron("tb-push-menu").dropdown_menu_with_anchor(gpui::Corner::TopLeft, move |menu, _, cx| {
                let repo = entity.clone();
                entity.read(cx).push_menu(menu, repo)
            }).into_any_element()
        } else {
            toolbar_chevron_disabled(cx, "tb-push-menu", "Push options").into_any_element()
        };
        let can_pop = self.data.as_ref().is_some_and(|d| !d.refs.stashes.is_empty());
        let can_stash = dirty || can_pop;
        let stash_chevron = if live && can_stash {
            let entity = cx.entity();
            toolbar_chevron("tb-stash-menu").dropdown_menu_with_anchor(gpui::Corner::TopLeft, move |menu, _, cx| {
                let repo = entity.clone();
                entity.read(cx).stash_bar_menu(menu, repo)
            }).into_any_element()
        } else {
            toolbar_chevron_disabled(cx, "tb-stash-menu", "Stash options").into_any_element()
        };
        let noun = self.forge_noun();
        let can_pr = self.forge.as_ref().and_then(|f| f.authenticated) == Some(true) && status.and_then(|s| s.branch.as_ref()).is_some();
        let pr_tip = if can_pr {
            format!("Create a {} for {}", noun.to_lowercase(), status.and_then(|s| s.branch.clone()).unwrap_or_else(|| "this branch".into()))
        } else {
            format!("Sign in with {} auth login to create {}s", self.forge.as_ref().and_then(|f| f.cli.clone()).unwrap_or_else(|| "gh".into()), noun.to_lowercase())
        };
        let mut actions = row().flex_none().gap_2().items_center()
            .child(icon_text_button_enabled(cx, "tb-undo", "icons/undo.svg", "Undo", undo_tip, can_undo && live, |s, w, cx| { if !s.file_view_open() { s.undo(false, w, cx); } }))
            .child(icon_text_button_enabled(cx, "tb-redo", "icons/redo.svg", "Redo", redo_tip, can_redo && live, |s, w, cx| { if !s.file_view_open() { s.undo(true, w, cx); } }))
            .child(icon_text_button_enabled(cx, "tb-fetch", "icons/refresh-cw.svg", "Fetch", "Fetch all remotes", live, |s, w, cx| { if !s.file_view_open() { s.run("Fetch", Git::Fetch { remote: None, prune: crate::prefs::prune() }, w, cx); } }))
            .child(row().gap_0().child(pull_btn).child(pull_chevron))
            .child(row().gap_0().child(push_btn).child(push_chevron));
        if let Some(reason) = self.push_rejected.clone() {
            let skip = self.push_stale_lease;
            let tip = if reason.is_empty() {
                "Push was rejected — click to force push (--force-with-lease)".to_string()
            } else {
                reason
            };
            let force = button(cx, if skip { "Force Push (--force)" } else { "Force Push" }, move |s, w, cx| {
                s.push_rejected = None;
                s.run("Force push", Git::Push { force: true, skip_lease: skip }, w, cx);
            }).text_color(rgb(REMOVED())).tooltip({
                let tip = tip.clone();
                move |w, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
            });
            let entity = cx.entity();
            let force = with_menu(force, move |menu, _, cx| {
                entity.read(cx).push_rejected_menu(menu, entity.clone())
            });
            actions = actions.child(force);
        }
        actions = actions
            .child(icon_text_button_enabled(cx, "tb-branch", "icons/git-branch.svg", "Branch", "Create a branch at HEAD", live, |s, w, cx| { if !s.file_view_open() { s.new_branch("HEAD", w, cx); } }))
            .child(row().gap_0()
                .child(icon_text_button_enabled(cx, "tb-stash", "icons/tray-down.svg", "Stash", "Stash all changes", can_stash && live, |s, w, cx| {
                    if !s.file_view_open() { s.run("Stash", Git::StashSave { message: String::new(), untracked: true }, w, cx); }
                }))
                .child(stash_chevron))
            .child(icon_text_button_enabled(cx, "tb-pop", "icons/tray-up.svg", "Pop", "Pop the latest stash", can_pop && live, |s, w, cx| {
                if s.file_view_open() { return; }
                if s.data.as_ref().is_some_and(|d| d.refs.stashes.is_empty()) {
                    s.show_toast("No stashes", w, cx);
                } else {
                    s.run("Pop stash", Git::StashPop { index: 0 }, w, cx);
                }
            }));
        if self.forge.as_ref().and_then(|f| f.provider.as_ref()).is_some() {
            actions = actions.child(icon_text_button_enabled(cx, "tb-pr", "icons/git-pull-request.svg", noun, pr_tip, can_pr && live, |s, w, cx| {
                if !s.file_view_open() { s.create_pr_form(w, cx); }
            }));
        }
        let search_empty = self.search.read(cx).value().is_empty();
        let mut trailing = row().flex_1().justify_end().min_w_0().gap_2().when(dim, |s| s.opacity(0.45));
        if let Some(busy) = &self.busy {
            trailing = trailing.child(label(format!("{busy}…"), DIM()).text_xs());
        }
        trailing = trailing
            .child(icon("icons/search.svg", 13., DIM()))
            .child(Input::new(&self.search).w(px(230.)));
        if !search_empty {
            trailing = trailing.child(icon_button(cx, "tb-search-clear", "icons/x.svg", "Clear search", |s, w, cx| {
                s.search.update(cx, |state, cx| state.set_value("", w, cx));
            }));
        }
        trailing = trailing.child(icon_button(cx, "tb-settings", "icons/settings.svg", "Open Settings", |_, _, cx| cx.emit(OpenSettings)));
        bar().id("toolbar").bg(rgb(SURFACE())).px_2p5()
            .child(row().flex_1().justify_start().min_w_0().gap_2()
                .child(icon_button(cx, "tb-sidebar", "icons/panel-left.svg", "Toggle sidebar", |s, _, _| s.sidebar = !s.sidebar))
                .child(icon_button(cx, "tb-repos", "icons/grid.svg", "Back to repositories", |_, _, cx| cx.emit(ShowRepositories)))
                .child(col().min_w(px(80.)).max_w(px(220.))
                    .child(label(self.info.name.clone(), TEXT()).text_sm().font_weight(FontWeight::SEMIBOLD))
                    .child(label(subtitle, DIM()).text_xs())))
            .child(actions)
            .child(trailing)
    }

    fn matches_filter(&self, name: &str, cx: &App) -> bool {
        let q = self.sidebar_filter.read(cx).value();
        q.trim().is_empty() || name.to_lowercase().contains(&q.to_lowercase())
    }

    pub(super) fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        use gpui_component::{IconName, IconNamed};
        let mut list = col().id("sidebar").w(px(SIDEBAR_WIDTH)).flex_none().bg(rgb(PANEL()))
            .border_r_1().border_color(rgb(LINE()));
        list = list.child(row().flex_none().px_2().py_1p5().gap_1()
            .child(icon("icons/search.svg", 12., DIM()))
            .child(Input::new(&self.sidebar_filter).flex_1()));
        let Some(d) = &self.data else { return list.child(div().flex_1()) };
        if !self.filter.include.is_empty() || !self.filter.exclude.is_empty() || self.filter.pin.is_some() {
            list = list.child(button(cx, "Show all branches", |s, w, cx| {
                s.filter = Filter::default();
                s.refresh(w, cx);
            }).text_color(rgb(ACCENT())).mx_2());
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
                let remote_row = row().id(SharedString::from(format!("remote-h:{}", r.name))).flex_none().h(px(22.)).px_3().gap_1()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER())))
                    .child(icon("icons/cloud.svg", 12., DIM()))
                    .child(label(r.name.clone(), TEXT()).text_xs().flex_1())
                    .child(label(branches.len().to_string(), MUTED()).text_xs())
                    .on_click(cx.listener({
                        let remote = remote.clone();
                        move |s, _, w, _| s.menu(Menu::Remote(remote.clone()), w)
                    }))
                    .drag_over::<DragBranch>(|s, _, _, _| s.bg(rgb(ACTIVE())))
                    .on_drop({
                        let name = r.name.clone();
                        cx.listener(move |s, drag: &DragBranch, w, cx| {
                            if drag.0.remote.is_none() { s.push_branch(drag.0.name.clone(), name.clone(), w, cx); }
                        })
                    });
                let entity = cx.entity();
                scroll = scroll.child(with_menu(remote_row, move |menu, _, cx| {
                    entity.read(cx).remote_menu(menu, remote.clone(), entity.clone())
                }));
                scroll = self.branch_tree_view(scroll, &branches, Some(&format!("{}/", r.name)), 1, cx);
            }
            scroll = scroll.child(icon_text_button(cx, "add-remote", IconName::Plus.path(), "Add remote", "Add remote", |s, w, cx| s.add_remote(w, cx)).text_color(rgb(ACCENT())).mx_2());
        }
        let worktrees = section(cx, 3, "WORKTREES", "icons/folder.svg", d.trees.len(), self.sections[3]);
        let entity = cx.entity();
        scroll = scroll.child(with_menu(worktrees, move |menu, _, cx| {
            entity.read(cx).worktrees_bar_menu(menu, entity.clone())
        }));
        if self.sections[3] {
            scroll = scroll.child(icon_text_button(cx, "add-worktree", "icons/plus.svg", "Add worktree", "Add worktree", |s, w, cx| s.add_tree(w, cx)).text_color(rgb(ACCENT())).mx_2());
            scroll = scroll.child(icon_text_button(cx, "preview-prune-worktrees", "icons/folder.svg", "Preview prune", "Preview prune stale worktrees", |s, w, cx| {
                s.run("Preview prune", Git::WorktreePrune { dry_run: true }, w, cx);
            }).mx_2());
            scroll = scroll.child(icon_text_button(cx, "prune-worktrees", "icons/folder.svg", "Prune", "Prune stale worktrees", |s, w, cx| {
                s.run("Prune", Git::WorktreePrune { dry_run: false }, w, cx);
            }).mx_2());
            for (i, t) in d.trees.iter().enumerate() {
                let t = t.clone();
                let title = t.branch_short.clone().unwrap_or_else(|| t.name.clone());
                let tree_row = row().id(("worktree", i)).flex_none().h(px(22.)).px_3().gap_1()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER())))
                    .child(icon("icons/folder.svg", 12., DIM()))
                    .child(label(title, TEXT()).text_xs().flex_1())
                    .on_click(cx.listener({
                        let t = t.clone();
                        move |s, _, w, _| s.menu(Menu::Tree(t.clone()), w)
                    }));
                let entity = cx.entity();
                scroll = scroll.child(with_menu(tree_row, move |menu, _, cx| {
                    entity.read(cx).worktree_menu(menu, t.clone(), entity.clone())
                }));
            }
        }
        scroll = scroll.child(section(cx, 5, "STASHES", "icons/history.svg", d.refs.stashes.len(), self.sections[5]));
        if self.sections[5] {
            for st in &d.refs.stashes {
                let st = st.clone();
                let stash_row = row().id(("stash", st.index)).flex_none().h(px(22.)).px_3().gap_1()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER())))
                    .child(label(st.message.clone(), TEXT()).text_xs().flex_1())
                    .child(label(format!("#{}", st.index), MUTED()).text_xs())
                    .on_click({
                        let id = st.target.clone();
                        cx.listener(move |s, _, w, cx| s.inspect(id.clone(), false, w, cx))
                    });
                let entity = cx.entity();
                scroll = scroll.child(with_menu(stash_row, move |menu, _, cx| {
                    entity.read(cx).stash_menu(menu, st.clone(), entity.clone())
                }));
            }
        }
        if self.forge.as_ref().and_then(|f| f.provider.as_ref()).is_some() {
            let title = if self.forge_noun() == "Merge Request" { "MERGE REQUESTS" } else { "PULL REQUESTS" };
            scroll = scroll.child(self.pr_section_header(cx, title));
            if self.sections[4] {
                let noun = self.forge_noun().to_lowercase();
                if let Some(forge) = &self.forge {
                    let forge_name = if forge.provider.as_deref() == Some("gitlab") { "GitLab" } else { "GitHub" };
                    if forge.installed != Some(true) {
                        scroll = scroll.child(label(format!("Install the {forge_name} CLI to see {noun}s:"), MUTED()).px_3().text_xs());
                        scroll = scroll.child(label(format!("brew install {}", forge.cli.as_deref().unwrap_or("gh")), DIM()).px_3().text_xs().font_family(mono_font()));
                    } else if forge.authenticated != Some(true) {
                        scroll = scroll.child(label(format!("Sign in to {forge_name} from Terminal:"), MUTED()).px_3().text_xs());
                        scroll = scroll.child(label(format!("{} auth login", forge.cli.as_deref().unwrap_or("gh")), DIM()).px_3().text_xs().font_family(mono_font()));
                        scroll = scroll.child(button(cx, "Check Again", |s, w, cx| s.load_forge(w, cx)).mx_3());
                    } else if let Some(err) = &self.pr_error {
                        scroll = scroll.child(label(err.clone(), REMOVED()).px_3().text_xs());
                    } else if self.prs.is_empty() {
                        scroll = scroll.child(label(if self.pr_loading { "Loading…".into() } else { format!("No open {noun}s") }, MUTED()).px_3().text_xs());
                    }
                }
                for pr in &self.prs {
                    let number = pr.number as u64;
                    let head = pr.head.clone();
                    let mut line1 = row().gap_1().child(label(format!("#{}", pr.number), DIM()).text_xs().font_family(mono_font()).flex_none());
                    if pr.draft {
                        line1 = line1.child(label("DRAFT", MUTED()).text_size(px(8.)).font_weight(FontWeight::BOLD).px_1().rounded_sm().bg(rgb(HOVER())));
                    }
                    match pr.review.as_deref() {
                        Some("APPROVED") => line1 = line1.child(icon("icons/check.svg", 10., ADDED())),
                        Some("CHANGES_REQUESTED") => line1 = line1.child(label("!", REMOVED()).text_xs()),
                        Some("REVIEW_REQUIRED") => line1 = line1.child(label("◉", DIM()).text_xs()),
                        _ => {}
                    }
                    line1 = line1.child(label(pr.title.clone(), TEXT()).text_xs().flex_1());
                    let prefix = if pr.cross == Some(true) { format!("{}:", pr.author.as_deref().unwrap_or("fork")) } else { String::new() };
                    let author = pr.author.as_ref().map(|a| format!(" · {a}")).unwrap_or_default();
                    let line2 = label(format!("{prefix}{} → {}{author}", pr.head, pr.base), DIM()).text_xs();
                    let pr_row = col().id(("pr", pr.number)).flex_none().w_full().pl(px(14.)).pr(px(10.)).py(px(3.)).gap_0()
                        .cursor_pointer().hover(|s| s.bg(rgb(HOVER())))
                        .child(line1)
                        .child(line2)
                        .on_click(cx.listener(move |s, event: &ClickEvent, w, cx| {
                            if event.click_count() >= 2 {
                                s.run("Checkout request", Git::PrCheckout { number }, w, cx);
                            } else if let Some(branch) = s.data.as_ref().and_then(|d| {
                                d.refs.local.iter().chain(&d.refs.remote).find(|b| b.name == head || b.name.ends_with(&format!("/{head}"))).map(|b| b.target.clone())
                            }) {
                                s.inspect(branch, false, w, cx);
                            }
                        }));
                    let entity = cx.entity();
                    let pr_clone = pr.clone();
                    scroll = scroll.child(with_menu(pr_row, move |menu, _, cx| {
                        entity.read(cx).pr_menu(menu, pr_clone.clone(), entity.clone())
                    }));
                }
            }
        }
        if !d.submodules.submodules.is_empty() {
            scroll = scroll.child(section(cx, 7, "SUBMODULES", "icons/folder.svg", d.submodules.submodules.len(), self.sections[7]));
            if self.sections[7] {
                scroll = scroll.child(row().px_2().gap_1()
                    .child(button(cx, "Update all", |s, w, cx| s.run("Update submodules", Git::SubmoduleUpdate { sub: None }, w, cx)))
                    .child(button(cx, "Sync", |s, w, cx| s.run("Sync submodules", Git::SubmoduleSync, w, cx)))
                    .child(button(cx, "Add", |s, w, cx| s.form("Add submodule", &[("URL", ""), ("Path", "")], &["Add"],
                        |v, _| Git::SubmoduleAdd { url: v[0].clone(), sub: v[1].clone() }, w, cx))));
                for (i, module) in d.submodules.submodules.iter().enumerate() {
                    let path = std::path::Path::new(&self.info.path).join(&module.path).to_string_lossy().into_owned();
                    let open = path.clone();
                    let update = module.path.clone();
                    let url = module.url.clone();
                    let reveal = path.clone();
                    let mut line = row().id(("sub", i)).flex_none().h(px(22.)).px_3().gap_1()
                        .child(label(format!("{} · {}", module.path, module.state), TEXT()).text_xs().flex_1())
                        .child(button(cx, "Update", move |s, w, cx| s.run("Update submodule", Git::SubmoduleUpdate { sub: Some(update.clone()) }, w, cx)));
                    if module.state != "uninitialized" {
                        line = line.child(button(cx, "Open", move |_, _, cx| cx.emit(OpenTab(open.clone()))));
                    }
                    if let Some(url) = url {
                        line = line.child(button(cx, "Copy URL", move |s, w, cx| s.copy_text(url.clone(), w, cx)));
                    }
                    line = line.child(button(cx, "Reveal", move |_, _, _| menus::reveal(reveal.clone())));
                    scroll = scroll.child(line);
                }
            }
        }
        if let Some(lfs) = &d.lfs && (lfs.installed || !lfs.patterns.is_empty()) {
            scroll = scroll.child(section(cx, 8, "GIT LFS", "icons/folder.svg", lfs.files.len(), self.sections[8]));
            if self.sections[8] {
                if !lfs.installed {
                    scroll = scroll.child(label("Install git-lfs and ensure it is on PATH.", AMBER()).px_3().text_xs());
                } else {
                    scroll = scroll.child(row().px_2().gap_1().flex_wrap()
                        .child(button(cx, "Track", |s, w, cx| s.form("Track pattern", &[("Pattern", "")], &["Track"],
                            |v, _| Git::LfsTrack { pattern: v[0].clone() }, w, cx)))
                        .child(button(cx, "Pull", |s, w, cx| s.run("LFS pull", Git::LfsPull, w, cx)))
                        .child(button(cx, "Fetch", |s, w, cx| s.run("LFS fetch", Git::LfsFetch, w, cx)))
                        .child(button(cx, "Prune", |s, w, cx| s.run("LFS prune", Git::LfsPrune, w, cx)))
                        .child(button(cx, "Install", |s, w, cx| s.run("Install LFS", Git::LfsInstall, w, cx))));
                }
                for (i, pattern) in lfs.patterns.iter().enumerate() {
                    let pattern = pattern.clone();
                    scroll = scroll.child(row().id(("lfs", i)).px_3()
                        .child(label(pattern.clone(), TEXT()).text_xs().flex_1())
                        .child(button(cx, "Untrack", move |s, w, cx| s.run("Untrack", Git::LfsUntrack { pattern: pattern.clone() }, w, cx))));
                }
                let missing = lfs.files.iter().filter(|f| !f.downloaded).count();
                scroll = scroll.child(label(format!("{} LFS file{}{}", lfs.files.len(), if lfs.files.len() == 1 { "" } else { "s" },
                    if missing > 0 { format!(" · {missing} not downloaded") } else { String::new() }), if missing > 0 { AMBER() } else { DIM() }).px_3().text_xs());
            }
        }
        scroll = scroll.child(section(cx, 6, "TAGS", "icons/tag.svg", d.refs.tags.len(), self.sections[6]));
        if self.sections[6] {
            for t in d.refs.tags.iter().filter(|t| self.matches_filter(&t.name, cx)) {
                let t = t.clone();
                let target = t.target.clone();
                let tag_row = row().id(SharedString::from(format!("tag:{}", t.name))).flex_none().h(px(22.)).px_3().gap_1()
                    .cursor_pointer().hover(|s| s.bg(rgb(HOVER())))
                    .child(icon("icons/tag.svg", 12., DIM()))
                    .child(label(t.name.clone(), TEXT()).text_xs().flex_1())
                    .on_click(cx.listener(move |s, _, w, cx| s.inspect(target.clone(), false, w, cx)));
                let entity = cx.entity();
                scroll = scroll.child(with_menu(tag_row, move |menu, w, cx| {
                    let model = entity.read(cx).menu_model();
                    model.tag_menu(menu, t.clone(), entity.clone(), w, cx)
                }));
            }
        }
        list.child(scroll.id("sidebar-scroll").overflow_y_scroll().flex_1()).child(row().flex_none().h(px(32.)).px_3().gap_2().border_t_1().border_color(rgb(LINE()))
            .cursor_pointer().hover(|s| s.bg(rgb(HOVER())))
            .child(icon("icons/history.svg", 13., DIM()))
            .child(label("Reflog", TEXT()).text_xs())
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
                    .child(icon("icons/folder.svg", 11., DIM()))
                    .child(label(node.name.clone(), DIM()).text_xs().flex_1())
                    .child(label(branch_tree::leaf_count(&node).to_string(), MUTED()).text_xs());
                *scroll = std::mem::replace(scroll, div()).child(folder);
                if open {
                    self.paint_nodes(node.children, depth + 1, scroll, cx);
                }
            }
        }
    }

    fn branch_row(&self, b: refs::BranchInfo, display: String, depth: usize, cx: &Context<Self>) -> impl IntoElement {
        let target = b.clone();
        let inspect = b.clone();
        let is_head = b.is_head;
        let row = row().id(SharedString::from(b.full_name.clone())).flex_none().h(px(22.))
            .pl(px(14. + depth as f32 * 14.)).pr_1().gap_1()
            .when(is_head, |s| s.bg(rgb(mix(PANEL(), ACCENT(), 0.16))))
            .hover(|s| s.bg(rgb(HOVER())))
            .drag_over::<DragBranch>(|s, _, _, _| s.bg(rgb(ACTIVE())))
            .on_drop(cx.listener(move |s, drag: &DragBranch, w, cx| {
                if drag.0.is_head != target.is_head {
                    let other = if target.is_head { &drag.0 } else { &target };
                    s.menu(Menu::Branch(other.clone()), w);
                }
                cx.notify();
            }))
            .child(icon(if is_head { "icons/check.svg" } else { "icons/git-branch.svg" }, 12., if is_head { ADDED() } else { DIM() }))
            .child(label(display, TEXT()).text_xs().flex_1().when(is_head, |s| s.font_weight(FontWeight::SEMIBOLD)))
            .when(b.ahead > 0, |s| s.child(label(format!("{}↑", b.ahead), DIM()).text_xs()))
            .when(b.behind > 0, |s| s.child(label(format!("{}↓", b.behind), DIM()).text_xs()))
            .on_drag(DragBranch(b.clone()), |drag, _, _, cx| cx.new(|_| DragLabel(drag.0.name.clone())))
            .cursor_pointer()
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                if e.click_count() > 1 { s.checkout(&inspect, w, cx); }
                else { s.inspect(inspect.target.clone(), e.modifiers().secondary(), w, cx); }
            }));
        let entity = cx.entity();
        with_menu(row, move |menu, w, cx| {
            let model = entity.read(cx).menu_model();
            model.branch_context_menu(menu, b.clone(), entity.clone(), w, cx)
        })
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
            |s, detail, _, _| {
                s.commit_expanded = crate::wip_tree::default_commit_expanded(&detail.files);
                s.commit_tree_for = detail.id.clone();
                s.selection = Selection::Commit(detail);
            });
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
            let labels = graph::ref_labels(r).unwrap_or_default();
            Ok(hits.ids.into_iter().filter_map(|id| {
                let oid = id.parse().ok()?;
                let commit = r.find_commit(oid).ok()?;
                Some(graph::GraphRow {
                    short_id: id[..7.min(id.len())].to_string(),
                    summary: commit.summary().unwrap_or("").to_string(),
                    author: commit.author().name().unwrap_or("").to_string(),
                    email: commit.author().email().unwrap_or("").to_string(),
                    time: commit.time().seconds(),
                    parents: commit.parent_ids().map(|p| p.to_string()).collect(),
                    refs: labels.get(&oid).cloned().unwrap_or_default(),
                    column: 0,
                    color: 0,
                    top: vec![],
                    bottom: vec![],
                    width: 1,
                    stash_index: None,
                    id,
                })
            }).collect::<Vec<_>>())
        }, |s, mut rows, w, _| {
            if let Some(data) = &s.data {
                for row in &mut rows {
                    if let Some(existing) = data.graph.rows.iter().find(|r| r.id == row.id) {
                        *row = existing.clone();
                    }
                }
            }
            s.results = Some(rows);
            s.graph_scroll = UniformListScrollHandle::new();
            s.focus.focus(w);
        });
    }

    fn position(&self) -> Option<usize> {
        let id = self.selected_id.as_ref()?;
        let wip = self.dirty() && self.results.is_none();
        if let Some(results) = &self.results {
            results.iter().position(|row| &row.id == id)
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
        let id = if let Some(results) = &self.results { results.get(i).map(|r| &r.id) }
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
        let auto = graph_width(self.data.as_ref().unwrap().graph.max_width.min(16).max(1), self.compact);
        let graph_w = px(self.display_layout().width(GraphCol::Graph, f32::from(auto)).unwrap_or(f32::from(auto)).max(108.));
        let tracks = {
            let compact = self.compact;
            canvas(|_, _, _| (), move |bounds, _, w, _| {
                let mut path = lane_stroke(2.).dash_array(&[px(1.5), px(4.)]);
                let x = lane_x(column, compact);
                path.move_to(bounds.origin + point(x, px(height / 2. + 6.)));
                path.line_to(bounds.origin + point(x, px(height)));
                if let Ok(path) = path.build() { w.paint_path(path, rgb(color)); }
            })
        };
        let mut counts = row().gap_2().px_2();
        counts = counts.child(label("// WIP", TEXT()).font_family(mono_font()).text_xs().font_weight(FontWeight::SEMIBOLD));
        if !st.unstaged.is_empty() { counts = counts.child(label(format!("{}", st.unstaged.len()), MODIFIED()).text_xs()); }
        if !st.staged.is_empty() { counts = counts.child(label(format!("{}", st.staged.len()), ADDED()).text_xs()); }
        if !st.conflicted.is_empty() { counts = counts.child(label(format!("{}", st.conflicted.len()), REMOVED()).text_xs()); }
        row().id("wip-row").relative().h(px(height)).w_full().cursor_pointer()
            .when(self.layout.show_refs, |s| s.child(div().w(px(self.display_layout().refs)).flex_none()))
            .when(self.layout.show_graph, |s| s.child(div().relative().w(graph_w).h(px(height)).flex_none().overflow_hidden()
                .child(tracks.size_full())
                .child(div().absolute().left(lane_x(column, self.compact) - px(7.)).top(px(height / 2. - 7.))
                    .size(px(14.)).rounded_full().border_2().border_color(rgb(color)).bg(rgb(SURFACE())))))
            .child(counts.flex_1())
            .when(selected, |s| {
                let start = self.selection_highlight_start(column);
                let (_, _, node_r, _) = metrics(self.compact);
                s.child(div().absolute().left(px(start)).right_0().top_0().bottom_0()
                    .rounded_l(px(if start > 0. { node_r } else { 0. }))
                    .bg(rgb(wip_selection_fill()))
                    .border_1().border_color(rgb(ACCENT())))
            })
            .when(!selected, |s| s.hover(|s| s.bg(rgb(HOVER()))))
            .on_click(cx.listener(|s, _, w, _| s.changes(w)))
    }

    fn set_refs_hover(&mut self, row_id: String, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.refs_hover_gen = self.refs_hover_gen.wrapping_add(1);
            if self.hovered_refs.as_deref() != Some(row_id.as_str()) {
                self.hovered_refs = Some(row_id);
                cx.notify();
            }
            return;
        }
        if self.hovered_refs.as_deref() != Some(row_id.as_str()) { return; }
        self.refs_hover_gen = self.refs_hover_gen.wrapping_add(1);
        let token = self.refs_hover_gen;
        cx.spawn(async move |view, cx| {
            Timer::after(Duration::from_millis(120)).await;
            let _ = view.update(cx, |this, cx| {
                if this.refs_hover_gen == token && this.hovered_refs.as_deref() == Some(row_id.as_str()) {
                    this.hovered_refs = None;
                    cx.notify();
                }
            });
        }).detach();
    }

    fn graph_columns(&self) -> Vec<GraphCol> {
        self.layout.visible().into_iter().filter(|col| {
            !(self.results.is_some() && *col == GraphCol::Graph)
        }).collect()
    }

    fn show_graph_col(&self) -> bool {
        self.layout.show_graph && self.results.is_none()
    }

    fn collapsed_columns(&self) -> leviathan_core::graph_layout::GraphColumnCollapse {
        self.layout.collapse(self.history_width.get(), self.graph_auto_width(), self.show_graph_col())
    }

    fn display_layout(&self) -> columns::GraphLayout {
        self.layout.display(self.history_width.get(), self.graph_auto_width(), self.show_graph_col())
    }

    fn ref_pills(&self, r: &graph::GraphRow, cx: &Context<Self>) -> Stateful<Div> {
        let mut pills = group_pills(&r.refs);
        if let Some(d) = &self.data {
            append_detached_worktree_pills(&mut pills, &r.id, &d.trees);
        }
        let color = lane(r.color);
        let width = self.display_layout().refs;
        let connector = self.show_graph_col() && !pills.is_empty();
        let expanded = pills.len() > 1 && self.hovered_refs.as_deref() == Some(r.id.as_str());
        let mut wrap = row().w(px(width)).flex_none().pl_2().gap_1().h_full().items_center().relative()
            .overflow_hidden()
            .id(SharedString::from(format!("refs:{}", r.id)));
        if pills.is_empty() { return wrap; }
        let origins = self.refs_origins.clone();
        let origin_id = r.id.clone();
        let hover_id = r.id.clone();
        let mut cluster = row().id(SharedString::from(format!("refs-cluster:{}", r.id)))
            .gap_1().items_center().min_w_0().flex_shrink()
            .when(expanded, |s| s.opacity(0.))
            .on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                s.set_refs_hover(hover_id.clone(), *hovered, cx);
            }));
        cluster = cluster.child(canvas(move |bounds, _, _| {
            origins.borrow_mut().insert(origin_id.clone(), bounds.origin);
        }, |_, _, _, _| {}).absolute().size_full());
        cluster = cluster.max_w_full().child(self.pill_view(&pills[0], color, r.id.clone(), false, cx));
        if pills.len() > 1 {
            cluster = cluster.child(div().flex_none().px_1().h(px(if self.compact { 16. } else { PILL_HEIGHT })).rounded(px(4.)).text_size(px(9.5)).font_weight(FontWeight::BOLD)
                .bg(lane_alpha(color, 0.26)).border_1().border_color(lane_alpha(color, 0.8))
                .child(format!("+{}", pills.len() - 1)));
        }
        wrap = wrap.child(cluster);
        if connector {
            wrap = wrap.child(div().flex_1().h(px(if self.compact { 1.2 } else { 1.5 })).min_w(px(4.)).bg(lane_alpha(color, 0.75)));
        }
        wrap
    }

    fn refs_stack(&self, r: &graph::GraphRow, cx: &Context<Self>) -> Option<(Point<Pixels>, gpui::Stateful<Div>)> {
        let mut pills = group_pills(&r.refs);
        if let Some(d) = &self.data {
            append_detached_worktree_pills(&mut pills, &r.id, &d.trees);
        }
        if pills.len() < 2 { return None; }
        let origin = *self.refs_origins.borrow().get(&r.id)?;
        let color = lane(r.color);
        let mut stack = div().flex().flex_col().flex_none().rounded_sm().overflow_hidden()
            .bg(rgb(PANEL())).border_1().border_color(rgb(color)).shadow_lg();
        for (i, pill) in pills.iter().enumerate() {
            if i > 0 { stack = stack.child(div().h(px(1.)).w_full().bg(rgb(mix(PANEL(), color, 0.32)))); }
            stack = stack.child(self.pill_view(pill, color, r.id.clone(), true, cx));
        }
        let row_id = r.id.clone();
        Some((origin, div().id(SharedString::from(format!("refs-stack:{}", r.id))).flex_none().occlude()
            .on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                s.set_refs_hover(row_id.clone(), *hovered, cx);
            }))
            .on_mouse_down(MouseButton::Right, |_, _, cx| {
                // The stack covers pills on the rows below. Stop this click from
                // also opening the covered pill's menu.
                cx.stop_propagation();
            })
            .child(stack)))
    }

    fn pill_text_max(&self, pill: &crate::pills::GraphPill) -> f32 {
        let mut used = 28.;
        if self.show_graph_col() { used += 10.; }
        if pill.current { used += 13.; }
        if pill.tag { used += 13.; }
        if pill.local { used += 14.; }
        if pill.remote { used += 14.; }
        if pill.detached_worktree || pill.worktree_path.is_some() { used += 20.; }
        (self.display_layout().refs - used).max(28.)
    }

    fn ellipsize_pill(name: &str, max_px: f32) -> String {
        let max_chars = ((max_px / 6.1).floor() as usize).max(4);
        let count = name.chars().count();
        if count <= max_chars { return name.to_string(); }
        let mut out: String = name.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }

    fn pill_view(&self, pill: &crate::pills::GraphPill, color: u32, commit: String, stacked: bool, cx: &Context<Self>) -> AnyElement {
        let checkout_name = pill.remote_name.clone().unwrap_or_else(|| pill.name.clone());
        let remote = pill.remote && !pill.local;
        let fill = if pill.tag { 0.12 } else if pill.current { 0.30 } else if pill.remote_only() { 0.09 } else { 0.18 };
        let help = pill.display.clone();
        let mut chip = row().id(SharedString::from(format!("pill:{}:{}:{}", commit, pill.display, stacked as u8)))
            .h(px(if self.compact { 16. } else { PILL_HEIGHT })).px_1p5().gap_1().items_center().cursor_pointer()
            .when(stacked, |s| s.flex_none())
            .when(!stacked, |s| s.min_w_0().max_w_full().flex_shrink().overflow_hidden().rounded(px(4.)).border_1().border_color(lane_alpha(color, if pill.current { 1. } else { 0.72 })))
            .bg(lane_alpha(color, fill))
            .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(help.clone()).build(w, cx));
        if pill.current { chip = chip.child(icon("icons/check.svg", 8.5, color)); }
        if pill.tag { chip = chip.child(icon("icons/tag.svg", 8.5, color)); }
        let name = if stacked {
            plain(pill.display.clone(), TEXT()).whitespace_nowrap().flex_none()
        } else {
            let shown = Self::ellipsize_pill(&pill.display, self.pill_text_max(pill));
            plain(shown, TEXT()).whitespace_nowrap().flex_none()
        };
        chip = chip.child(name.text_size(px(if self.compact { 9.5 } else { 10.5 })).font_weight(if pill.current { FontWeight::BOLD } else { FontWeight::MEDIUM }));
        if pill.local { chip = chip.child(icon("icons/laptop.svg", 9.5, TEXT())); }
        if pill.remote { chip = chip.child(icon("icons/cloud.svg", 9.5, RENAMED())); }
        if pill.detached_worktree || pill.worktree_path.is_some() {
            chip = chip.child(label("WT", RENAMED()).text_size(px(8.)).font_weight(FontWeight::BOLD));
        }
        let detached_path = pill.detached_worktree.then(|| pill.worktree_path.clone()).flatten();
        let chip = chip.on_click(cx.listener({
            let commit = commit.clone();
            move |s, e: &ClickEvent, w, cx| {
                if e.click_count() > 1 {
                    if let Some(path) = detached_path.clone() {
                        cx.emit(OpenTab(path));
                    } else if let Some(b) = s.data.as_ref().and_then(|d| {
                        d.refs.local.iter().chain(d.refs.remote.iter()).find(|b| b.name == checkout_name || b.name.ends_with(&format!("/{checkout_name}"))).cloned()
                    }) {
                        s.checkout(&b, w, cx);
                    }
                } else {
                    s.inspect(commit.clone(), e.modifiers().secondary(), w, cx);
                }
            }
        })).when(remote && !stacked, |s| s.border_color(rgb(DIM())));
        let entity = cx.entity();
        let pill = pill.clone();
        with_menu(chip, move |menu, w, cx| {
            let model = entity.read(cx).menu_model();
            model.pill_menu(menu, pill.clone(), commit.clone(), entity.clone(), w, cx)
        }).into_any_element()
    }

    fn column_cell(&self, col: GraphCol, r: &graph::GraphRow, head: bool, wip_into: bool, cx: &Context<Self>) -> AnyElement {
        match col {
            GraphCol::Refs => self.ref_pills(r, cx).into_any_element(),
            GraphCol::Graph => {
                let auto = graph_width(self.data.as_ref().unwrap().graph.max_width.min(16).max(r.width), self.compact);
                let width = self.display_layout().width(GraphCol::Graph, f32::from(auto)).unwrap_or(f32::from(auto));
                let connector = self.layout.show_refs && self.data.as_ref().is_some_and(|d| row_has_pills(&r.refs, &r.id, &d.trees));
                div().w(px(width)).flex_none().overflow_hidden().child(lanes(r, self.data.as_ref().unwrap().graph.max_width.min(16).max(r.width), self.compact, head, wip_into, &r.email, connector)).into_any_element()
            }
            GraphCol::Author => label(r.author.clone(), DIM()).text_size(px(if self.compact { 11.5 } else { 12. })).w(px(self.display_layout().author)).flex_none().overflow_hidden().px_2().into_any_element(),
            GraphCol::Message => {
                let layout = self.display_layout();
                let text = label(r.summary.clone(), if r.stash_index.is_some() { MODIFIED() } else { TEXT() }).min_w_0().w_full().overflow_hidden().text_size(px(if self.compact { 11.5 } else { 12. })).px_2();
                if layout.message > 0. { text.w(px(layout.message)).flex_none().into_any_element() }
                else { text.flex_1().into_any_element() }
            }
            GraphCol::Date => {
                let collapsed = self.collapsed_columns();
                let text = if collapsed.date_compact { short_day(r.time) } else { ago(r.time) };
                label(text, DIM()).text_size(px(if self.compact { 11.5 } else { 12. })).w(px(self.display_layout().date)).flex_none().overflow_hidden().px_2().into_any_element()
            }
            GraphCol::Sha => row().w(px(self.display_layout().sha)).flex_none().justify_end().overflow_hidden().px_2()
                .child(label(r.short_id.clone(), DIM()).text_size(px(11.)).font_family(mono_font()).text_right())
                .into_any_element(),
        }
    }

    fn graph_row(&self, i: usize, cx: &Context<Self>) -> AnyElement {
        let wip = self.dirty() && self.results.is_none();
        if wip && i == 0 { return self.wip_row(cx).into_any_element(); }
        let i = if wip { i - 1 } else { i };
        let (height, _, _, _) = metrics(self.compact);
        let mut line = row().id(i + 1).relative().h(px(height)).w_full().cursor_pointer()
            .hover(|s| s.bg(rgb(HOVER())));
        let r = if let Some(results) = &self.results {
            results[i].clone()
        } else {
            self.data.as_ref().unwrap().graph.rows[i].clone()
        };
        let selected = self.selected_id.as_ref() == Some(&r.id);
        let head = r.refs.iter().any(|t| t.is_current || t.kind == "head");
        let head_id = self.data.as_ref().and_then(|d| d.status.head_id.clone());
        let wip_into = self.dirty() && self.results.is_none() && head_id.as_deref() == Some(r.id.as_str());
        let color = lane(r.color);
        let tint_start = self.lane_tint_start(r.column);
        let tint_radius = if tint_start > 0. { (height - 4.) / 2. } else { 0. };
        line = line.child(div().absolute().left(px(tint_start)).right_0().top(px(2.)).bottom(px(2.))
            .rounded_l(px(tint_radius))
            .bg(linear_gradient(
                90.,
                linear_color_stop(lane_alpha(color, 0.08), 0.),
                linear_color_stop(lane_alpha(color, 0.02), 1.),
            )));
        for col in self.graph_columns() {
            let cell = self.column_cell(col, &r, head, wip_into, cx);
            if col == GraphCol::Refs {
                // Pills own their context menus. A row menu here would open on top of them.
                line = line.child(cell);
            } else {
                let entity = cx.entity();
                let commit = r.id.clone();
                let mut wrap = div().child(cell);
                if col == GraphCol::Message && self.display_layout().message <= 0. {
                    wrap = wrap.flex_1().min_w_0().overflow_hidden();
                } else {
                    wrap = wrap.flex_none();
                }
                line = line.child(with_menu(wrap, move |menu, w, cx| {
                    let model = entity.read(cx).menu_model();
                    model.commit_menu(menu, commit.clone(), entity.clone(), w, cx)
                }));
            }
        }
        if selected {
            let start = self.selection_highlight_start(r.column);
            let (_, _, node_r, _) = metrics(self.compact);
            line = line.child(div().absolute().left(px(start)).right_0().top_0().bottom_0()
                .rounded_l(px(if start > 0. { node_r } else { 0. }))
                .bg(lane_alpha(ACCENT(), 0.16))
                .border_1().border_color(rgb(ACCENT())));
        }
        let id = r.id.clone();
        line.on_click(cx.listener({
            let id = id.clone();
            move |s, e: &ClickEvent, w, cx| s.inspect(id.clone(), e.modifiers().secondary(), w, cx)
        })).into_any_element()
    }

    fn column_settings_menu(&self, _auto_graph: f32, cx: &Context<Self>) -> impl IntoElement {
        let item = |id: &'static str, title: &'static str, checked: bool, enabled: bool, click: fn(&mut Repo)| {
            row().id(id).h(px(24.)).px_2().gap_2().items_center()
                .when(enabled, |s| s.cursor_pointer().hover(|s| s.bg(rgb(HOVER()))))
                .child(label(if checked { "✓" } else { " " }, if enabled { ACCENT() } else { DISABLED() }).w(px(12.)).text_xs())
                .child(label(title, if enabled { TEXT() } else { DISABLED() }).text_xs())
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled { click(s); }
                    columns::save(&s.layout);
                    cx.notify();
                }))
        };
        deferred(div().absolute().top(px(HEADER_HEIGHT + 2.)).right(px(8.)).occlude()
            .w(px(190.)).py_1().rounded_md().bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
            .child(item("col-graph", "Graph", self.layout.show_graph, true, |s| s.layout.show_graph = !s.layout.show_graph))
            .child(item("col-refs", "Branch / Tag", self.layout.show_refs, true, |s| s.layout.show_refs = !s.layout.show_refs))
            .child(item("col-message", "Commit Message", true, false, |_| {}))
            .child(item("col-author", "Author", self.layout.show_author, true, |s| s.layout.show_author = !s.layout.show_author))
            .child(item("col-date", "Date", self.layout.show_date, true, |s| s.layout.show_date = !s.layout.show_date))
            .child(item("col-sha", "SHA", self.layout.show_sha, true, |s| s.layout.show_sha = !s.layout.show_sha))
            .child(div().h(px(1.)).bg(rgb(LINE())).my_1())
            .child(item("col-compact", "Compact Graph", self.compact, true, |s| {
                s.compact = !s.compact;
                s.layout.compact = s.compact;
                crate::prefs::update(|p| p.compact = s.compact);
            }))
            .child(div().h(px(1.)).bg(rgb(LINE())).my_1())
            .child(row().id("col-reset").h(px(24.)).px_2().items_center().cursor_pointer()
                .hover(|s| s.bg(rgb(HOVER())))
                .child(label("Reset Columns", TEXT()).text_xs())
                .on_click(cx.listener(|s, _, _, cx| {
                    s.layout.reset(false);
                    s.compact = false;
                    s.column_settings_open = false;
                    columns::save(&s.layout);
                    crate::prefs::update(|p| p.compact = false);
                    cx.notify();
                }))))
        .with_priority(3)
    }

    fn column_width(&self, col: GraphCol, auto_graph: f32) -> f32 {
        self.display_layout().width(col, auto_graph).unwrap_or_else(|| self.message_width.get().max(80.))
    }

    fn graph_auto_width(&self) -> f32 {
        let lanes = self.data.as_ref().map(|d| d.graph.max_width.min(16).max(1)).unwrap_or(1);
        f32::from(graph_width(lanes, self.compact))
    }

    /// Mac `bandStartX`: tint starts at the commit-node center. A flexible column
    /// before the graph makes the Mac band start at the row's left edge.
    fn lane_tint_start(&self, column: usize) -> f32 {
        if !self.show_graph_col() { return 0.; }
        columns::tint_start_x(&self.display_layout(), column, self.compact, self.graph_auto_width())
    }

    /// Mac `selectionHighlightStartX`: the highlight skips Branch/Tag and begins
    /// at the commit-node center when the graph column is visible.
    fn selection_highlight_start(&self, column: usize) -> f32 {
        if !self.show_graph_col() {
            return if self.layout.show_refs && self.graph_columns().first() == Some(&GraphCol::Refs) {
                self.display_layout().refs
            } else {
                0.
            };
        }
        columns::selection_start_x(&self.display_layout(), column, self.compact, self.graph_auto_width(), self.message_width.get())
    }

    fn resize_handle(&self, col: GraphCol, auto_graph: f32, _left: f32, cx: &Context<Self>) -> impl IntoElement {
        let dragging = self.resize.is_some_and(|resize| resize.0 == col);
        div().id(SharedString::from(format!("resize:{}", col.id())))
            .absolute().right_0().top_0().h_full().w(px(10.))
            .flex().justify_center().cursor_col_resize().occlude()
            .child(div().w(px(if dragging { 2. } else { 1. })).h_full().bg(rgb(if dragging { ACCENT() } else { LINE() })))
            .hover(|s| s.bg(lane_alpha(ACCENT(), 0.18)))
            .on_mouse_down(MouseButton::Left, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                let width = s.column_width(col, auto_graph);
                s.resize = Some((col, f32::from(e.position.x), width));
                s.column_settings_open = false;
                cx.stop_propagation();
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if let Some((col, start_x, start_w)) = s.resize {
                    s.layout.set_width(col, start_w + f32::from(e.position.x) - start_x);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| {
                if s.resize.take().is_some() {
                    columns::save(&s.layout);
                    cx.stop_propagation();
                }
            }))
    }

    fn header_cell(&self, col: GraphCol, auto_graph: f32, cx: &Context<Self>) -> AnyElement {
        let layout = self.display_layout();
        let collapsed = self.collapsed_columns();
        let width = layout.width(col, auto_graph);
        let icon_header = match col {
            GraphCol::Author => collapsed.author_header == leviathan_core::graph_layout::HeaderMode::Icon,
            GraphCol::Message => collapsed.message_header == leviathan_core::graph_layout::HeaderMode::Icon,
            GraphCol::Date => collapsed.date_header == leviathan_core::graph_layout::HeaderMode::Icon,
            _ => false,
        };
        let header_label = if icon_header {
            let path = match col {
                GraphCol::Author => "icons/user.svg",
                GraphCol::Message => "icons/message-circle.svg",
                GraphCol::Date => "icons/clock.svg",
                _ => "icons/clock.svg",
            };
            row().flex_1().child(icon(path, 11., DIM()))
                .id(SharedString::from(format!("col-drag:{}", col.id())))
                .on_drag(DragCol(col), |drag, _, _, cx| cx.new(|_| DragLabel(drag.0.title().into())))
                .into_any_element()
        } else {
            label(col.title(), DIM()).text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).flex_1()
                .when(col == GraphCol::Sha, |s| s.text_right())
                .id(SharedString::from(format!("col-drag:{}", col.id())))
                .on_drag(DragCol(col), |drag, _, _, cx| cx.new(|_| DragLabel(drag.0.title().into())))
                .into_any_element()
        };
        let mut cell = row().id(SharedString::from(format!("col:{}", col.id()))).relative().h_full().pl_2().pr(px(10.))
            .cursor_pointer()
            .drag_over::<DragCol>(|s, _, _, _| s.bg(rgb(ACTIVE())))
            .on_drop(cx.listener(move |s, drag: &DragCol, _, cx| {
                s.layout.move_before(drag.0, col);
                columns::save(&s.layout);
                cx.notify();
            }))
            .child(header_label);
        if col == GraphCol::Message && width.is_none() {
            let measured = self.message_width.clone();
            cell = cell.flex_1().child(
                canvas(move |bounds, _, _| measured.set(f32::from(bounds.size.width)), |_, _, _, _| {})
                    .absolute().top_0().left_0().right(px(10.)).bottom_0(),
            );
        } else if let Some(width) = width {
            cell = cell.w(px(width)).flex_none();
        }
        cell.child(self.resize_handle(col, auto_graph, 0., cx)).into_any_element()
    }

    pub(super) fn history(&self, cx: &Context<Self>) -> Div {
        let Some(d) = &self.data else { return col().flex_1().bg(rgb(SURFACE())) };
        let wip = self.dirty() && self.results.is_none();
        let count = self.results.as_ref().map_or(d.graph.rows.len() + wip as usize, Vec::len);
        let auto_graph = f32::from(graph_width(d.graph.max_width.min(16).max(1), self.compact));
        let mut header = row().flex_none().h(px(HEADER_HEIGHT)).bg(rgb(PANEL())).border_b_1().border_color(rgb(LINE()))
            .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(DIM()))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if let Some((col, start_x, start_w)) = s.resize {
                    s.layout.set_width(col, start_w + f32::from(e.position.x) - start_x);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| {
                if s.resize.take().is_some() { columns::save(&s.layout); }
            }));
        for col in self.graph_columns() {
            header = header.child(self.header_cell(col, auto_graph, cx));
        }
        let message_flex = self.graph_columns().contains(&GraphCol::Message) && self.display_layout().message <= 0.;
        if !message_flex {
            header = header.child(div().flex_1());
        }
        header = header.child(
            div().id("graph-column-settings").flex_none().size(px(24.)).rounded_sm()
                .flex().items_center().justify_center().cursor_pointer()
                .hover(|s| s.bg(rgb(HOVER())))
                .child(icon("icons/settings.svg", 12., DIM()))
                .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new("Graph columns").build(w, cx))
                .on_mouse_down(MouseButton::Left, cx.listener(|repo, _, _, cx| {
                    repo.column_settings_open = !repo.column_settings_open;
                    cx.stop_propagation();
                    cx.notify();
                })),
        );
        let entity = cx.entity();
        let header = with_menu(header, move |menu, _, cx| entity.read(cx).column_menu(menu, entity.clone()));
        let history_origin = self.history_origin.clone();
        let history_width = self.history_width.clone();
        col().relative().flex_1().overflow_hidden().bg(rgb(SURFACE()))
            .child(canvas(move |bounds, window, _| {
                history_origin.set(bounds.origin);
                let width = f32::from(bounds.size.width);
                if (history_width.get() - width).abs() > 0.5 {
                    history_width.set(width);
                    window.refresh();
                }
            }, |_, _, _, _| {}).absolute().size_full())
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if let Some((col, start_x, start_w)) = s.resize {
                    s.layout.set_width(col, start_w + f32::from(e.position.x) - start_x);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| {
                if s.resize.take().is_some() { columns::save(&s.layout); }
            }))
            .when(self.results.is_some(), |s| s.child(bar().child(label(format!("{count} matching commits"), ACCENT()).flex_1())
                .child(button(cx, "Clear search", |s, w, cx| {
                    s.results = None;
                    s.search.update(cx, |state, cx| state.set_value("", w, cx));
                    s.focus.focus(w);
                }))))
            .child(header)
            .when(self.column_settings_open, |s| s.child(self.column_settings_menu(auto_graph, cx)))
            .when(count == 0, |s| s.child(label("No commits to display", DIM()).p_4()))
            .child(uniform_list("graph", count, cx.processor(move |s, range: std::ops::Range<usize>, w, cx| {
                if crate::prefs::get().lazy_load && !crate::prefs::get().show_all_commits
                    && s.results.is_none() && !s.loading
                    && s.data.as_ref().is_some_and(|d| d.graph.has_more)
                    && range.end >= count.saturating_sub(1)
                {
                    s.limit = s.limit.saturating_add(crate::prefs::get().initial_commits.max(500));
                    s.refresh(w, cx);
                }
                range.map(|i| s.graph_row(i, cx)).collect::<Vec<_>>()
            })).track_scroll(self.graph_scroll.clone()).flex_1())
            .when_some(self.hovered_refs.as_ref().and_then(|id| {
                d.graph.rows.iter().find(|r| r.id == *id)
                    .or_else(|| self.results.as_ref().and_then(|rows| rows.iter().find(|r| r.id == *id)))
                    .and_then(|r| self.refs_stack(r, cx))
            }), |s, (origin, stack)| {
                s.child(deferred(
                    anchored().position(origin).anchor(Corner::TopLeft).snap_to_window_with_margin(px(8.)).child(stack)
                ).with_priority(2))
            })
            .when(d.graph.has_more && self.results.is_none() && !crate::prefs::get().show_all_commits, |s| {
                if crate::prefs::get().lazy_load {
                    s.child(label("Loading more commits…", DIM()).p_2())
                } else {
                    s.child(button(cx, "Load more commits", |s, w, cx| {
                        s.limit += crate::prefs::get().initial_commits.max(500);
                        s.refresh(w, cx);
                    }).m_2())
                }
            })
    }
}

impl Repo {
    fn pr_section_header(&self, cx: &Context<Self>, title: &'static str) -> impl IntoElement {
        use gpui_component::{IconName, IconNamed};
        let open = self.sections[4];
        let hover = self.pr_header_hover;
        let can_create = self.forge.as_ref().and_then(|f| f.authenticated) == Some(true);
        let noun = self.forge_noun();
        let mut header = row().id("section-prs").flex_none().w_full().px_2().h(px(26.)).gap_1()
            .cursor_pointer().bg(rgb(mix(PANEL(), WHITE, 0.02)))
            .border_t_1().border_color(rgb(LINE()))
            .hover(|s| s.bg(rgb(HOVER())))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if this.pr_header_hover != *hovered {
                    this.pr_header_hover = *hovered;
                    cx.notify();
                }
            }))
            .child(svg().path(if open { IconName::ChevronDown.path() } else { IconName::ChevronRight.path() }).size(px(10.)).text_color(rgb(DIM())).flex_none())
            .child(icon("icons/git-pull-request.svg", 12., DIM()))
            .child(label(title, DIM()).text_xs().font_weight(FontWeight::SEMIBOLD).flex_1());
        if hover {
            if self.pr_loading {
                header = header.child(label("…", DIM()).text_xs());
            }
            header = header
                .child(icon_button_sm(cx, "pr-refresh", "icons/arrow-clockwise.svg", "Refresh", |s, w, cx| {
                    s.load_prs(w, cx);
                    s.load_forge(w, cx);
                }));
            if can_create {
                header = header.child(icon_button_sm(cx, "pr-create", "icons/plus.svg", format!("Create {noun}"), |s, w, cx| s.create_pr_form(w, cx)));
            } else {
                header = header.child(icon_button_sm_enabled(cx, "pr-create", "icons/plus.svg", format!("Create {noun}"), false, |_, _, _| {}));
            }
        }
        header
            .child(label(self.prs.len().to_string(), ACCENT()).text_xs().font_weight(FontWeight::SEMIBOLD))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sections[4] = !this.sections[4];
                cx.notify();
            }))
    }
}

fn section(cx: &Context<Repo>, index: usize, title: &'static str, icon_path: &'static str, count: usize, open: bool) -> Stateful<Div> {
    use gpui_component::{IconName, IconNamed};
    row().id(("section", index)).flex_none().w_full().px_2().h(px(26.)).gap_1()
        .cursor_pointer().bg(rgb(mix(PANEL(), WHITE, 0.02)))
        .border_t_1().border_color(rgb(LINE()))
        .hover(|s| s.bg(rgb(HOVER())))
        .child(svg().path(if open { IconName::ChevronDown.path() } else { IconName::ChevronRight.path() }).size(px(10.)).text_color(rgb(DIM())).flex_none())
        .child(icon(icon_path, 12., DIM()))
        .child(label(title, DIM()).text_xs().font_weight(FontWeight::SEMIBOLD).flex_1())
        .child(label(count.to_string(), ACCENT()).text_xs().font_weight(FontWeight::SEMIBOLD))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.sections[index] = !this.sections[index];
            cx.notify();
        }))
}
