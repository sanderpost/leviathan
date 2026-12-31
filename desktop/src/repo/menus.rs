//! Native right-click menus matching the macOS Leviathan actions.
use super::*;
use crate::pills::{group_pills, GraphPill};
use tools::Menu;
use gpui_component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};

/// Context-menu `on_click` does not fire on Linux. See
/// https://github.com/longbridge/gpui-kit/issues/3134
/// Activate on mouse-down, and keep the item handler so Enter still works.
pub(crate) fn click_item(
    label: impl Into<SharedString>,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + Clone + 'static,
) -> PopupMenuItem {
    menu_item(label, None, false, handler)
}

pub(crate) fn menu_item(
    label: impl Into<SharedString>,
    shortcut: Option<&'static str>,
    disabled: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + Clone + 'static,
) -> PopupMenuItem {
    let label = label.into();
    let mouse = handler.clone();
    let rendered = label.clone();
    PopupMenuItem::element(move |_, _| {
        let mouse = mouse.clone();
        let rendered = rendered.clone();
        let mut item = div()
            .id(rendered.clone())
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .when(disabled, |s| s.text_color(rgb(DISABLED())))
            .when(!disabled, |s| s.cursor_pointer())
            .child(rendered.clone());
        if let Some(shortcut) = shortcut {
            item = item.child(div().text_xs().text_color(rgb(if disabled { DISABLED() } else { DIM() })).child(shortcut));
        }
        if !disabled {
            item = item.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                mouse(&ClickEvent::default(), window, cx);
            });
        }
        item
    })
    .on_click(handler)
    .disabled(disabled)
}

pub(crate) fn act(
    repo: Entity<Repo>,
    label: impl Into<SharedString>,
    f: impl Fn(&mut Repo, &mut Window, &mut Context<Repo>) + Clone + 'static,
) -> PopupMenuItem {
    act_item(repo, label, None, false, f)
}

pub(crate) fn act_item(
    repo: Entity<Repo>,
    label: impl Into<SharedString>,
    shortcut: Option<&'static str>,
    disabled: bool,
    f: impl Fn(&mut Repo, &mut Window, &mut Context<Repo>) + Clone + 'static,
) -> PopupMenuItem {
    menu_item(label, shortcut, disabled, move |_, w, cx| {
        if disabled { return; }
        let handle = w.window_handle();
        let f = f.clone();
        let repo = repo.clone();
        // Menu clicks run while the window is already borrowed, so the action
        // has to wait until that update finishes.
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let _ = repo.update(cx, |this, cx| {
                    f(this, window, cx);
                    cx.notify();
                });
            });
        });
    })
}

pub(crate) fn copy_item(repo: Entity<Repo>, label: &'static str, text: String) -> PopupMenuItem {
    act_item(repo, label, None, false, move |s, w, cx| s.copy_text(text.clone(), w, cx))
}

pub fn reveal(path: String) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").args(["-R", &path]).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").args(["/select,", &path]).spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let dir = std::path::Path::new(&path).parent().unwrap_or(std::path::Path::new(&path));
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

fn open_path(path: String) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&path).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", &path]).spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
}

impl Repo {
    fn toggle_pin(&mut self, full_name: String) {
        self.filter.pin = if self.filter.pin.as_deref() == Some(full_name.as_str()) { None } else { Some(full_name) };
    }

    fn toggle_solo(&mut self, full_name: String) {
        if let Some(i) = self.filter.include.iter().position(|n| n == &full_name) {
            self.filter.include.remove(i);
        } else {
            self.filter.exclude.retain(|n| n != &full_name);
            self.filter.include.push(full_name);
        }
    }

    fn toggle_hide(&mut self, full_name: String) {
        if let Some(i) = self.filter.exclude.iter().position(|n| n == &full_name) {
            self.filter.exclude.remove(i);
        } else {
            self.filter.include.retain(|n| n != &full_name);
            self.filter.exclude.push(full_name);
        }
    }
}

impl MenuModel {
    fn find_branch(&self, name: &str) -> Option<refs::BranchInfo> {
        self.data.as_ref().and_then(|d| {
            d.refs.local.iter().chain(d.refs.remote.iter())
                .find(|b| b.name == name || b.full_name == name)
                .cloned()
        })
    }

    fn linked_worktree(&self, full_name: &str) -> Option<worktree::WorktreeInfo> {
        self.data.as_ref().and_then(|d| {
            d.trees.iter().find(|t| !t.is_main && t.branch.as_deref() == Some(full_name)).cloned()
        })
    }

    fn forge_ready(&self) -> bool {
        self.forge.as_ref().and_then(|f| f.authenticated) == Some(true)
    }

    pub(crate) fn forge_noun(&self) -> &'static str {
        if self.forge.as_ref().and_then(|f| f.provider.as_deref()) == Some("gitlab") { "Merge Request" } else { "Pull Request" }
    }

    fn pr_for(&self, branch: &str) -> Option<leviathan_core::forge::PullRequest> {
        self.prs.iter().find(|p| p.head == branch && p.cross != Some(true)).cloned()
    }

    fn graph_row(&self, id: &str) -> Option<graph::GraphRow> {
        self.data.as_ref().and_then(|d| d.graph.rows.iter().find(|r| r.id == id).cloned())
            .or_else(|| self.results.as_ref().and_then(|rows| rows.iter().find(|r| r.id == id).cloned()))
    }

    pub(super) fn commit_menu(&self, menu: PopupMenu, id: String, repo: Entity<Repo>, w: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
        let Some(row) = self.graph_row(&id) else {
            return menu.item(copy_item(repo.clone(), "Copy SHA", id));
        };
        if let Some(idx) = row.stash_index {
            if let Some(stash) = self.data.as_ref().and_then(|d| {
                d.refs.stashes.iter().find(|s| s.index == idx || s.target == row.id).cloned()
            }) {
                return self.stash_graph_menu(menu, stash, row.id.clone(), repo);
            }
        }
        let current = self.data.as_ref().and_then(|d| d.status.branch.clone()).unwrap_or_else(|| "HEAD".into());
        let locals: Vec<_> = row.refs.iter().filter(|r| r.kind == "local" && !r.is_current).cloned().collect();
        let remotes: Vec<_> = row.refs.iter().filter(|r| r.kind == "remote").cloned().collect();
        let summary = row.summary.clone();
        let parents = row.parents.clone();
        let head = self.data.as_ref().and_then(|d| d.status.head_id.clone());
        let selected = self.selected_id.clone();
        let mut menu = menu.min_w(px(240.));

        for r in &locals {
            if let Some(path) = r.worktree_path.clone() {
                let name = r.name.clone();
                let label = crate::theme::file_name(&path).to_string();
                menu = menu.item(act(repo.clone(), format!("Open Worktree for {name} ({label})"), move |s, _, cx| {
                    s.back_and_open(path.clone(), cx);
                }));
            } else if let Some(info) = self.find_branch(&r.name) {
                let name = info.name.clone();
                menu = menu.item(act(repo.clone(), format!("Check Out {name}"), move |s, w, cx| s.checkout(&info, w, cx)));
            }
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Check Out Commit (detached)", move |s, w, cx| {
                s.run("Checkout", Git::Checkout { target: id.clone(), remote: false, auto_stash: true }, w, cx);
            }));
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Create Branch Here…", move |s, w, cx| s.new_branch(&id, w, cx)));
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Create Worktree Here…", move |s, w, cx| s.add_tree_from(&id, w, cx)));
        }
        menu = menu.separator();
        if let Some(head) = head.clone() && head != id {
            let from = id.clone();
            menu = menu.item(act(repo.clone(), "Compare with HEAD", move |s, w, cx| s.compare(from.clone(), head.clone(), w, cx)));
        }
        if let Some(sel) = selected.clone() && sel != id {
            let from = sel.clone();
            let to = id.clone();
            let short = sel[..7.min(sel.len())].to_string();
            menu = menu.item(act(repo.clone(), format!("Compare with Selected ({short})"), move |s, w, cx| {
                s.compare(from.clone(), to.clone(), w, cx);
            }));
        }
        menu = menu.separator();
        for r in &locals {
            let name = r.name.clone();
            let merge = name.clone();
            menu = menu.item(act(repo.clone(), format!("Merge {name} into {current}"), move |s, w, cx| {
                s.run("Merge", Git::Merge { target: merge.clone(), mode: "default".into(), delete_orig: crate::prefs::delete_orig() }, w, cx);
            }));
            let merge_name = name.clone();
            let merge_repo = repo.clone();
            menu = menu.submenu(format!("Merge {name} Options"), w, cx, move |menu, _, _| {
                let mut menu = menu;
                for (title, mode) in [("Fast-Forward Only (--ff-only)", "ff-only"), ("Create Merge Commit (--no-ff)", "no-ff"), ("Squash Merge (--squash)", "squash")] {
                    let name = merge_name.clone();
                    menu = menu.item(act(merge_repo.clone(), title, move |s, w, cx| {
                        s.run("Merge", Git::Merge { target: name.clone(), mode: mode.into(), delete_orig: crate::prefs::delete_orig() }, w, cx);
                    }));
                }
                menu
            });
            let onto = name.clone();
            menu = menu.item(act(repo.clone(), format!("Rebase {current} onto {name}"), move |s, w, cx| {
                s.run("Rebase", Git::Rebase { onto: onto.clone() }, w, cx);
            }));
        }
        if head.as_deref() == Some(id.as_str()) {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Edit Commit Message…", move |s, w, cx| {
                s.edit_commit_message(id.clone(), w, cx);
            }));
        }
        {
            let base = parents.first().cloned();
            menu = menu.item(act(repo.clone(), "Interactive Rebase from Here…", move |s, w, cx| s.plan(base.clone(), w, cx)));
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Cherry-pick Commit", move |s, w, cx| {
                s.run("Cherry-pick", Git::CherryPick { id: id.clone(), no_commit: false }, w, cx);
            }));
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Cherry-pick (No Commit)", move |s, w, cx| {
                s.run("Cherry-pick", Git::CherryPick { id: id.clone(), no_commit: true }, w, cx);
            }));
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Revert Commit", move |s, w, cx| {
                s.run("Revert", Git::Revert { id: id.clone(), no_commit: false }, w, cx);
            }));
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Revert (No Commit)", move |s, w, cx| {
                s.run("Revert", Git::Revert { id: id.clone(), no_commit: true }, w, cx);
            }));
        }
        if parents.len() <= 1 {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Drop Commit…", move |s, w, cx| {
                s.run("Drop commit", Git::CommitDrop { id: id.clone() }, w, cx);
            }));
        }
        {
            let id = id.clone();
            let reset_repo = repo.clone();
            menu = menu.submenu(format!("Reset {current} to This Commit"), w, cx, move |menu, _, _| {
                let mut menu = menu;
                for (title, mode) in [
                    ("Soft: keep all changes staged", "soft"),
                    ("Mixed: keep working copy, unstage", "mixed"),
                    ("Hard: discard all changes", "hard"),
                ] {
                    let id = id.clone();
                    menu = menu.item(act(reset_repo.clone(), title, move |s, w, cx| {
                        s.run("Reset", Git::Reset { target: id.clone(), mode: mode.into() }, w, cx);
                    }));
                }
                menu
            });
        }
        if !locals.is_empty() || !remotes.is_empty() {
            menu = menu.separator();
            for r in &locals {
                if let Some(info) = self.find_branch(&r.name) && info.worktree_path.is_none() {
                    let name = info.name.clone();
                    let remote = info.remote.clone();
                    let delete_name = name.clone();
                    menu = menu.item(act(repo.clone(), format!("Delete {name}…"), move |s, w, cx| {
                        s.run("Delete branch", Git::BranchDelete { name: delete_name.clone(), remote: remote.clone(), force: false }, w, cx);
                    }));
                    if let Some(rem) = self.data.as_ref().and_then(|d| d.refs.remote.iter().find(|b| b.name.ends_with(&format!("/{name}"))).cloned()) {
                        let local = name.clone();
                        let remote_name = rem.remote.clone().unwrap_or_default();
                        let remote_branch = rem.name.clone();
                        menu = menu.item(act(repo.clone(), format!("Delete {name} and {}…", rem.name), move |s, w, cx| {
                            s.run("Delete branches", Git::BranchDeleteBoth {
                                local: local.clone(), remote: remote_name.clone(), remote_branch: remote_branch.clone(), force: false,
                            }, w, cx);
                        }));
                    }
                }
            }
        }
        menu = menu.separator();
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Create Patch from Commit…", move |s, w, cx| {
                let id = id.clone();
                s.form("Export commit patch", &[("Destination", "")], &["Export"],
                    move |v, _| Git::PatchCreate { id: id.clone(), dest: v[0].clone() }, w, cx);
            }));
        }
        menu = menu.item(act(repo.clone(), "Apply Patch…", |s, w, cx| s.apply_patch(w, cx)));
        menu = menu.separator();
        menu = menu.item(copy_item(repo.clone(), "Copy SHA", id.clone()));
        menu = menu.item(copy_item(repo.clone(), "Copy Message", summary));
        menu = menu.separator();
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Create Tag Here…", move |s, w, cx| s.new_tag(&id, w, cx)));
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo, "Create Annotated Tag Here…", move |s, w, cx| s.new_tag_ex(&id, true, w, cx)));
        }
        menu
    }

    fn stash_graph_menu(&self, menu: PopupMenu, stash: refs::StashInfo, commit: String, repo: Entity<Repo>) -> PopupMenu {
        let index = stash.index as u64;
        let mut menu = menu.min_w(px(220.));
        menu = menu.item(act(repo.clone(), "Apply Stash", move |s, w, cx| s.run("Apply stash", Git::StashApply { index }, w, cx)));
        menu = menu.item(act(repo.clone(), "Pop Stash", move |s, w, cx| s.run("Pop stash", Git::StashPop { index }, w, cx)));
        menu = menu.item(act(repo.clone(), "Create Branch from Stash…", move |s, w, cx| {
            s.form("Branch from stash", &[("Branch name", "")], &["Create"],
                move |v, _| Git::StashBranch { name: v[0].clone(), index }, w, cx);
        }));
        menu = menu.separator();
        menu = menu.item(copy_item(repo.clone(), "Copy Stash SHA", commit));
        menu = menu.separator();
        menu.item(act(repo, "Drop Stash…", move |s, w, cx| s.run("Drop stash", Git::StashDrop { index }, w, cx)))
    }

    pub(super) fn pill_menu(&self, menu: PopupMenu, pill: GraphPill, commit: String, repo: Entity<Repo>, w: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
        if pill.detached_worktree {
            return self.detached_worktree_pill_menu(menu, &pill, repo);
        }
        if pill.tag {
            if let Some(tag) = self.data.as_ref().and_then(|d| d.refs.tags.iter().find(|t| t.name == pill.name).cloned()) {
                return self.tag_menu(menu, tag, repo, w, cx);
            }
        }
        let current = self.data.as_ref().and_then(|d| d.status.branch.clone()).unwrap_or_else(|| "HEAD".into());
        let local = pill.local.then(|| self.find_branch(&pill.name)).flatten();
        let remote = pill.remote_name.as_ref().and_then(|n| self.find_branch(n));
        let target = local.as_ref().map(|b| b.name.clone())
            .or_else(|| remote.as_ref().map(|b| b.name.clone()))
            .unwrap_or_else(|| pill.display.clone());
        let is_head = local.as_ref().is_some_and(|b| b.is_head);
        let row = self.graph_row(&commit);
        let short = row.as_ref().map(|r| r.short_id.clone()).unwrap_or_else(|| commit[..7.min(commit.len())].to_string());
        let parents = row.as_ref().map(|r| r.parents.len()).unwrap_or(1);
        let summary = row.as_ref().map(|r| r.summary.clone()).unwrap_or_default();
        let head_id = self.data.as_ref().and_then(|d| d.status.head_id.clone());
        let linked = local.as_ref().and_then(|b| self.linked_worktree(&b.full_name));
        let mut menu = menu.min_w(px(260.));

        if is_head {
            menu = menu.item(act(repo.clone(), "Pull (fast-forward if possible)", |s, w, cx| {
                s.run("Pull", Git::Pull { mode: "merge".into() }, w, cx);
            }));
            menu = menu.item(act(repo.clone(), "Pull (fast-forward only)", |s, w, cx| {
                s.run("Pull", Git::Pull { mode: "ff-only".into() }, w, cx);
            }));
            menu = menu.item(act(repo.clone(), "Pull (rebase)", |s, w, cx| {
                s.run("Pull", Git::Pull { mode: "rebase".into() }, w, cx);
            }));
            let name = target.clone();
            menu = menu.item(act(repo.clone(), format!("Push {name}"), |s, w, cx| {
                s.run("Push", Git::Push { force: false, skip_lease: false }, w, cx);
            }));
            menu = menu.item(act(repo.clone(), format!("Force Push {target} (with lease)"), |s, w, cx| {
                s.run("Force push", Git::Push { force: true, skip_lease: false }, w, cx);
            }));
            menu = menu.item(act(repo.clone(), format!("Force Push {target} (--force)"), |s, w, cx| {
                s.run("Force push", Git::Push { force: true, skip_lease: true }, w, cx);
            }));
            if let Some(local) = local.clone() {
                let candidates = self.data.as_ref().map(|d| d.refs.remote.clone()).unwrap_or_default();
                if !candidates.is_empty() {
                    let branch = local.name.clone();
                    let up_repo = repo.clone();
                    menu = menu.submenu("Set Upstream", w, cx, move |menu, _, _| {
                        let mut menu = menu;
                        for remote in &candidates {
                            let branch = branch.clone();
                            let upstream = remote.name.clone();
                            menu = menu.item(act(up_repo.clone(), remote.name.clone(), move |s, w, cx| {
                                s.run("Set upstream", Git::BranchUpstream { name: branch.clone(), upstream: upstream.clone() }, w, cx);
                            }));
                        }
                        menu
                    });
                }
            }
            menu = menu.separator();
        } else {
            if let Some(path) = pill.worktree_path.clone() {
                let label = crate::theme::file_name(&path).to_string();
                menu = menu.item(act(repo.clone(), format!("Open Worktree ({label})"), move |s, _, cx| {
                    s.back_and_open(path.clone(), cx);
                }));
            } else if let Some(info) = local.clone() {
                let name = info.name.clone();
                menu = menu.item(act(repo.clone(), format!("Check Out {name}"), move |s, w, cx| s.checkout(&info, w, cx)));
            } else if let Some(info) = remote.clone() {
                let name = info.name.clone();
                menu = menu.item(act(repo.clone(), format!("Check Out {name}"), move |s, w, cx| s.checkout(&info, w, cx)));
            }
            {
                let commit = commit.clone();
                menu = menu.item(act(repo.clone(), "Check Out Commit (detached)", move |s, w, cx| {
                    s.run("Checkout", Git::Checkout { target: commit.clone(), remote: false, auto_stash: true }, w, cx);
                }));
            }
            menu = menu.separator();
            let merge = target.clone();
            menu = menu.item(act(repo.clone(), format!("Merge {target} into {current}"), move |s, w, cx| {
                s.run("Merge", Git::Merge { target: merge.clone(), mode: "default".into(), delete_orig: crate::prefs::delete_orig() }, w, cx);
            }));
            let merge_target = target.clone();
            let merge_repo = repo.clone();
            menu = menu.submenu("Merge Options", w, cx, move |menu, _, _| {
                let mut menu = menu;
                for (title, mode) in [("Fast-Forward Only (--ff-only)", "ff-only"), ("Create Merge Commit (--no-ff)", "no-ff"), ("Squash Merge (--squash)", "squash")] {
                    let target = merge_target.clone();
                    menu = menu.item(act(merge_repo.clone(), title, move |s, w, cx| {
                        s.run("Merge", Git::Merge { target: target.clone(), mode: mode.into(), delete_orig: crate::prefs::delete_orig() }, w, cx);
                    }));
                }
                menu
            });
            let onto = target.clone();
            menu = menu.item(act(repo.clone(), format!("Rebase {current} onto {target}"), move |s, w, cx| {
                s.run("Rebase", Git::Rebase { onto: onto.clone() }, w, cx);
            }));
            menu = menu.separator();
        }

        menu = super::worktree_menus::append_pill_create_worktree(menu, &pill, &target, &commit, &short, is_head, repo.clone(), w, cx);

        menu = menu.separator();
        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Create Branch Here…", move |s, w, cx| s.new_branch(&commit, w, cx)));
        }
        {
            let commit = commit.clone();
            let reset_repo = repo.clone();
            menu = menu.submenu(format!("Reset {current} to This Commit"), w, cx, move |menu, _, _| {
                let mut menu = menu;
                for (title, mode) in [
                    ("Soft: keep all changes staged", "soft"),
                    ("Mixed: keep working copy, unstage", "mixed"),
                    ("Hard: discard all changes", "hard"),
                ] {
                    let commit = commit.clone();
                    menu = menu.item(act(reset_repo.clone(), title, move |s, w, cx| {
                        s.run("Reset", Git::Reset { target: commit.clone(), mode: mode.into() }, w, cx);
                    }));
                }
                menu
            });
        }
        if head_id.as_deref() == Some(commit.as_str()) {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Edit Commit Message…", move |s, w, cx| {
                s.edit_commit_message(commit.clone(), w, cx);
            }));
        }
        {
            let base = row.as_ref().and_then(|r| r.parents.first().cloned());
            menu = menu.item(act(repo.clone(), "Interactive Rebase from Here…", move |s, w, cx| s.plan(base.clone(), w, cx)));
        }
        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Cherry-pick Commit", move |s, w, cx| {
                s.run("Cherry-pick", Git::CherryPick { id: commit.clone(), no_commit: false }, w, cx);
            }));
        }
        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Cherry-pick (No Commit)", move |s, w, cx| {
                s.run("Cherry-pick", Git::CherryPick { id: commit.clone(), no_commit: true }, w, cx);
            }));
        }
        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Revert Commit", move |s, w, cx| {
                s.run("Revert", Git::Revert { id: commit.clone(), no_commit: false }, w, cx);
            }));
        }
        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Revert (No Commit)", move |s, w, cx| {
                s.run("Revert", Git::Revert { id: commit.clone(), no_commit: true }, w, cx);
            }));
        }
        if parents <= 1 {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Drop Commit…", move |s, w, cx| {
                s.run("Drop commit", Git::CommitDrop { id: commit.clone() }, w, cx);
            }));
        }

        if let Some(local) = local.clone() && self.forge_ready() {
            menu = menu.separator();
            if let Some(pr) = self.pr_for(&local.name) {
                let url = pr.url.clone();
                let noun = self.forge_noun();
                menu = menu.item(click_item(format!("Open {noun} #{}", pr.number), move |_, _, cx| {
                    if url.starts_with("https://") || url.starts_with("http://") { cx.open_url(&url); }
                }));
            } else if local.is_head {
                let noun = self.forge_noun();
                menu = menu.item(act(repo.clone(), format!("Create {noun}…"), |s, w, cx| s.create_pr_form(w, cx)));
            }
        }

        menu = menu.separator();
        menu = menu.item(act(repo.clone(), "Apply Patch…", |s, w, cx| s.apply_patch(w, cx)));
        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Create Patch from Commit…", move |s, w, cx| {
                let id = commit.clone();
                s.form("Export commit patch", &[("Destination", "")], &["Export"],
                    move |v, _| Git::PatchCreate { id: id.clone(), dest: v[0].clone() }, w, cx);
            }));
        }

        if local.is_some() || remote.is_some() {
            menu = menu.separator();
            if let Some(info) = local.clone() {
                let old = info.name.clone();
                menu = menu.item(act(repo.clone(), format!("Rename {old}…"), move |s, w, cx| {
                    let old = old.clone();
                    let rename = old.clone();
                    s.form("Rename branch", &[("New name", &old)], &["Rename"],
                        move |v, _| Git::BranchRename { old: rename.clone(), new: v[0].clone() }, w, cx);
                }));
            }
            if let Some(local) = local.clone() {
                let (next, removed) = self.append_linked_worktree_remove(menu, &local.full_name, &local.name, repo.clone());
                menu = next;
                if !removed && !local.is_head {
                    let name = local.name.clone();
                    menu = menu.item(act(repo.clone(), format!("Delete {name}…"), move |s, w, cx| {
                        s.run("Delete branch", Git::BranchDelete { name: name.clone(), remote: None, force: false }, w, cx);
                    }));
                }
            }
            if let Some(info) = remote.clone() {
                let name = info.name.clone();
                let remote_name = info.remote.clone();
                menu = menu.item(act(repo.clone(), format!("Delete {name}…"), move |s, w, cx| {
                    s.run("Delete branch", Git::BranchDelete { name: name.clone(), remote: remote_name.clone(), force: false }, w, cx);
                }));
            }
            if let (Some(local), Some(remote)) = (local.clone(), remote.clone()) && !local.is_head && linked.is_none() {
                if let Some((remote_name, _)) = remote.name.split_once('/') {
                    let local_name = local.name.clone();
                    let remote_branch = remote.name.clone();
                    let remote_name = remote_name.to_string();
                    menu = menu.item(act(repo.clone(), format!("Delete {} and {}…", local.name, remote.name), move |s, w, cx| {
                        s.run("Delete branches", Git::BranchDeleteBoth {
                            local: local_name.clone(), remote: remote_name.clone(), remote_branch: remote_branch.clone(), force: false,
                        }, w, cx);
                    }));
                }
            }
        }

        menu = menu.separator();
        menu = menu.item(copy_item(repo.clone(), "Copy Branch Name", target.clone()));
        menu = menu.item(copy_item(repo.clone(), "Copy Commit SHA", commit.clone()));
        menu = menu.item(copy_item(repo.clone(), "Copy Commit Message", summary));

        if let Some(full_name) = local.as_ref().map(|b| b.full_name.clone()).or_else(|| remote.as_ref().map(|b| b.full_name.clone())) {
            menu = menu.separator();
            let pinned = self.filter.pin.as_deref() == Some(full_name.as_str());
            let solo = self.filter.include.iter().any(|n| n == &full_name);
            let hidden = self.filter.exclude.iter().any(|n| n == &full_name);
            {
                let full_name = full_name.clone();
                menu = menu.item(act(repo.clone(), if pinned { "Unpin from Left" } else { "Pin to Left" }, move |s, w, cx| {
                    s.toggle_pin(full_name.clone());
                    s.results = None;
                    s.refresh(w, cx);
                }));
            }
            {
                let full_name = full_name.clone();
                let label = if solo { format!("Unsolo {target}") } else { format!("Solo {target}") };
                menu = menu.item(act(repo.clone(), label, move |s, w, cx| {
                    s.toggle_solo(full_name.clone());
                    s.results = None;
                    s.refresh(w, cx);
                }));
            }
            {
                let label = if hidden { format!("Show {target}") } else { format!("Hide {target}") };
                menu = menu.item(act(repo.clone(), label, move |s, w, cx| {
                    s.toggle_hide(full_name.clone());
                    s.results = None;
                    s.refresh(w, cx);
                }));
            }
        }

        menu = menu.separator();
        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Create Tag Here…", move |s, w, cx| s.new_tag(&commit, w, cx)));
        }
        // More than 20 items makes the popup scroll, and that clip hides submenus.
        menu.item(act(repo, "Create Annotated Tag Here…", move |s, w, cx| s.new_tag_ex(&commit, true, w, cx)))
            .scrollable(false)
    }

    pub(super) fn branch_context_menu(&self, menu: PopupMenu, b: refs::BranchInfo, repo: Entity<Repo>, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
        let current = self.data.as_ref().and_then(|d| d.status.branch.clone());
        let mut menu = menu.min_w(px(240.));
        if let Some(path) = b.worktree_path.clone() {
            let label = crate::theme::file_name(&path).to_string();
            menu = menu.item(act(repo.clone(), format!("Open Worktree ({label})"), move |s, _, cx| s.back_and_open(path.clone(), cx)));
        } else if !b.is_head {
            let info = b.clone();
            menu = menu.item(act(repo.clone(), format!("Check Out {}", b.name), move |s, w, cx| s.checkout(&info, w, cx)));
        }
        if let Some(current) = current.clone() && !b.is_head && b.name != current {
            menu = menu.separator();
            let name = b.name.clone();
            menu = menu.item(act(repo.clone(), format!("Merge {} into {current}", b.name), move |s, w, cx| {
                s.run("Merge", Git::Merge { target: name.clone(), mode: "default".into(), delete_orig: crate::prefs::delete_orig() }, w, cx);
            }));
            menu = menu.submenu("Merge Options", window, cx, {
                let name = b.name.clone();
                let repo = repo.clone();
                move |mut menu, _, _| {
                    for (title, mode) in [("Fast-Forward Only (--ff-only)", "ff-only"), ("Create Merge Commit (--no-ff)", "no-ff"), ("Squash Merge (--squash)", "squash")] {
                        let name = name.clone();
                        menu = menu.item(act(repo.clone(), title, move |s, w, cx| {
                            s.run("Merge", Git::Merge { target: name.clone(), mode: mode.into(), delete_orig: crate::prefs::delete_orig() }, w, cx);
                        }));
                    }
                    menu
                }
            });
            let onto = b.name.clone();
            menu = menu.item(act(repo.clone(), format!("Rebase {current} onto {}", b.name), move |s, w, cx| {
                s.run("Rebase", Git::Rebase { onto: onto.clone() }, w, cx);
            }));
            let from = current.clone();
            let to = b.name.clone();
            menu = menu.item(act(repo.clone(), format!("Compare with {current}"), move |s, w, cx| s.compare(from.clone(), to.clone(), w, cx)));
        }
        menu = menu.separator();
        {
            let start = b.name.clone();
            menu = menu.item(act(repo.clone(), "Create Branch Here…", move |s, w, cx| s.new_branch(&start, w, cx)));
        }
        if b.worktree_path.is_none() && !b.is_head {
            let start = b.name.clone();
            menu = menu.item(act(repo.clone(), "Create Worktree Here…", move |s, w, cx| s.add_tree_from(&start, w, cx)));
        }
        {
            let target = b.target.clone();
            menu = menu.item(act(repo.clone(), "Create Tag Here…", move |s, w, cx| s.new_tag(&target, w, cx)));
        }
        if b.remote.is_none() {
            let full = b.full_name.clone();
            menu = menu.item(act(repo.clone(), "Show Reflog…", move |s, w, cx| s.reflog(full.clone(), w, cx)));
        }
        menu = menu.separator();
        {
            let name = b.full_name.clone();
            let pinned = self.filter.pin.as_deref() == Some(name.as_str());
            menu = menu.item(act(repo.clone(), if pinned { "Unpin from Left" } else { "Pin to Left" }, move |s, w, cx| {
                s.toggle_pin(name.clone());
                s.results = None;
                s.refresh(w, cx);
            }));
        }
        {
            let name = b.full_name.clone();
            let solo = self.filter.include.iter().any(|n| n == &name);
            menu = menu.item(act(repo.clone(), if solo { "Unsolo in Graph" } else { "Solo in Graph" }, move |s, w, cx| {
                s.toggle_solo(name.clone());
                s.results = None;
                s.refresh(w, cx);
            }));
        }
        {
            let name = b.full_name.clone();
            let hidden = self.filter.exclude.iter().any(|n| n == &name);
            menu = menu.item(act(repo.clone(), if hidden { "Show in Graph" } else { "Hide in Graph" }, move |s, w, cx| {
                s.toggle_hide(name.clone());
                s.results = None;
                s.refresh(w, cx);
            }));
        }
        if b.remote.is_none() {
            menu = menu.separator();
            let old = b.name.clone();
            menu = menu.item(act(repo.clone(), "Rename…", move |s, w, cx| {
                let old = old.clone();
                let rename = old.clone();
                s.form("Rename branch", &[("New name", &old)], &["Rename"],
                    move |v, _| Git::BranchRename { old: rename.clone(), new: v[0].clone() }, w, cx);
            }));
            let suffix = format!("/{}", b.name);
            let matching: Vec<String> = self.data.as_ref().map(|d| {
                d.refs.remote.iter().filter(|r| r.name.ends_with(&suffix)).map(|r| r.name.clone()).collect()
            }).unwrap_or_default();
            if !matching.is_empty() && b.upstream.is_none() {
                menu = menu.submenu("Set Upstream", window, cx, {
                    let local = b.name.clone();
                    let repo = repo.clone();
                    move |mut menu, _, _| {
                        for remote_branch in &matching {
                            let local = local.clone();
                            let upstream = remote_branch.clone();
                            menu = menu.item(act(repo.clone(), remote_branch.clone(), move |s, w, cx| {
                                s.run("Set upstream", Git::BranchUpstream { name: local.clone(), upstream: upstream.clone() }, w, cx);
                            }));
                        }
                        menu
                    }
                });
            }
        }
        if b.remote.is_none() && self.forge_ready() {
            let noun = self.forge_noun();
            if let Some(pr) = self.pr_for(&b.name) {
                let url = pr.url.clone();
                menu = menu.item(act(repo.clone(), format!("Open {noun} #{}", pr.number), move |_, _, cx| {
                    if url.starts_with("https://") || url.starts_with("http://") {
                        cx.open_url(&url);
                    }
                }));
            } else if b.is_head {
                menu = menu.item(act(repo.clone(), format!("Create {noun}…"), |s, w, cx| s.create_pr_form(w, cx)));
            }
        }
        menu = menu.item(copy_item(repo.clone(), "Copy Branch Name", b.name.clone()));
        if !b.is_head {
            menu = menu.separator();
            let (next, removed) = if b.remote.is_none() {
                self.append_linked_worktree_remove(menu, &b.full_name, &b.name, repo.clone())
            } else {
                (menu, false)
            };
            menu = next;
            if !removed && b.worktree_path.is_none() {
                let name = b.name.clone();
                let remote = b.remote.clone();
                menu = menu.item(act(repo.clone(), if b.remote.is_some() { format!("Delete {} on Remote…", b.name) } else { format!("Delete {}…", b.name) }, move |s, w, cx| {
                    s.run("Delete branch", Git::BranchDelete { name: name.clone(), remote: remote.clone(), force: false }, w, cx);
                }));
                if b.remote.is_none() {
                    let suffix = format!("/{}", b.name);
                    if let Some(rem) = self.data.as_ref().and_then(|d| {
                        d.refs.remote.iter().find(|r| b.upstream.as_deref() == Some(r.name.as_str()) || r.name.ends_with(&suffix)).cloned()
                    }) {
                        if let Some((remote_name, _)) = rem.name.split_once('/') {
                            let local = b.name.clone();
                            let remote = remote_name.to_string();
                            let remote_branch = rem.name.clone();
                            menu = menu.item(act(repo.clone(), format!("Delete {} and {}…", b.name, rem.name), move |s, w, cx| {
                                s.run("Delete branches", Git::BranchDeleteBoth {
                                    local: local.clone(), remote: remote.clone(), remote_branch: remote_branch.clone(), force: false,
                                }, w, cx);
                            }));
                        }
                    }
                }
            }
        }
        menu
    }

    pub(super) fn tag_menu(&self, menu: PopupMenu, tag: refs::TagInfo, repo: Entity<Repo>, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
        let remotes = self.data.as_ref().map(|d| d.refs.remotes.clone()).unwrap_or_default();
        let mut menu = menu.min_w(px(220.));
        {
            let target = tag.target.clone();
            menu = menu.item(act(repo.clone(), "Check Out", move |s, w, cx| {
                s.run("Checkout", Git::Checkout { target: target.clone(), remote: false, auto_stash: true }, w, cx);
            }));
        }
        {
            let target = tag.target.clone();
            menu = menu.item(act(repo.clone(), "Create Branch Here…", move |s, w, cx| s.new_branch(&target, w, cx)));
        }
        if remotes.len() > 1 {
            menu = menu.submenu("Push Tag to Remote", window, cx, {
                let remotes = remotes.clone();
                let name = tag.name.clone();
                let repo = repo.clone();
                move |mut menu, _, _| {
                    for remote in &remotes {
                        let name = name.clone();
                        let remote_name = remote.name.clone();
                        menu = menu.item(act(repo.clone(), format!("Push to {}", remote.name), move |s, w, cx| {
                            s.run("Push tag", Git::TagPush { name: name.clone(), remote: remote_name.clone() }, w, cx);
                        }));
                    }
                    menu
                }
            });
        } else {
            let name = tag.name.clone();
            let remote = remotes.first().map(|r| r.name.clone()).unwrap_or_else(|| "origin".into());
            menu = menu.item(act(repo.clone(), "Push Tag", move |s, w, cx| {
                s.run("Push tag", Git::TagPush { name: name.clone(), remote: remote.clone() }, w, cx);
            }));
        }
        menu = menu.item(copy_item(repo.clone(), "Copy Name", tag.name.clone()));
        menu = menu.separator();
        {
            let name = tag.name.clone();
            menu = menu.item(act(repo.clone(), "Delete Tag Locally…", move |s, w, cx| {
                s.run("Delete tag", Git::TagDelete { name: name.clone() }, w, cx);
            }));
        }
        if remotes.len() == 1 {
            let name = tag.name.clone();
            let remote = remotes[0].name.clone();
            menu = menu.item(act(repo.clone(), format!("Delete Tag from {}…", remotes[0].name), move |s, w, cx| {
                s.run("Delete remote tag", Git::TagDeleteRemote { name: name.clone(), remote: remote.clone() }, w, cx);
            }));
        } else if remotes.len() > 1 {
            menu = menu.submenu("Delete Tag from Remote", window, cx, {
                let remotes = remotes.clone();
                let name = tag.name.clone();
                let repo = repo.clone();
                move |mut menu, _, _| {
                    for remote in &remotes {
                        let name = name.clone();
                        let remote_name = remote.name.clone();
                        menu = menu.item(act(repo.clone(), format!("Delete from {}…", remote.name), move |s, w, cx| {
                            s.run("Delete remote tag", Git::TagDeleteRemote { name: name.clone(), remote: remote_name.clone() }, w, cx);
                        }));
                    }
                    menu = menu.separator();
                    let remotes: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
                    let name = name.clone();
                    menu.item(act(repo.clone(), "Delete from All Remotes…", move |s, w, cx| {
                        s.delete_tag_from_remotes(name.clone(), remotes.clone(), w, cx);
                    }))
                }
            });
        }
        menu
    }
}

impl Repo {
    pub(super) fn remote_menu(&self, menu: PopupMenu, remote: refs::RemoteInfo, repo: Entity<Self>) -> PopupMenu {
        let mut menu = menu.min_w(px(200.));
        {
            let name = remote.name.clone();
            menu = menu.item(act(repo.clone(), format!("Fetch {}", remote.name), move |s, w, cx| {
                s.run("Fetch", Git::Fetch { remote: Some(name.clone()), prune: crate::prefs::prune() }, w, cx);
            }));
        }
        {
            let name = remote.name.clone();
            let url = remote.url.clone().unwrap_or_default();
            menu = menu.item(act(repo.clone(), "Edit URL…", move |s, w, cx| {
                let name = name.clone();
                let url = url.clone();
                s.form("Edit remote URL", &[("URL", &url)], &["Save"],
                    move |v, _| Git::RemoteSetUrl { name: name.clone(), url: v[0].clone() }, w, cx);
            }));
        }
        if let Some(url) = remote.url.clone() {
            menu = menu.item(copy_item(repo.clone(), "Copy URL", url));
        }
        menu = menu.separator();
        let name = remote.name.clone();
        menu.item(act(repo, "Remove Remote…", move |s, w, cx| {
            s.run("Remove remote", Git::RemoteRemove { name: name.clone() }, w, cx);
        }))
    }

    pub(super) fn stash_menu(&self, menu: PopupMenu, stash: refs::StashInfo, repo: Entity<Self>) -> PopupMenu {
        let index = stash.index as u64;
        let mut menu = menu.min_w(px(220.));
        menu = menu.item(act(repo.clone(), "Apply", move |s, w, cx| s.run("Apply stash", Git::StashApply { index }, w, cx)));
        menu = menu.item(act(repo.clone(), "Pop", move |s, w, cx| s.run("Pop stash", Git::StashPop { index }, w, cx)));
        menu = menu.item(act(repo.clone(), "Create Branch from Stash…", move |s, w, cx| {
            s.form("Branch from stash", &[("Branch name", "")], &["Create"],
                move |v, _| Git::StashBranch { name: v[0].clone(), index }, w, cx);
        }));
        menu = menu.separator();
        menu.item(act(repo, "Drop…", move |s, w, cx| s.run("Drop stash", Git::StashDrop { index }, w, cx)))
    }

    pub(super) fn worktree_menu(&self, menu: PopupMenu, tree: worktree::WorktreeInfo, repo: Entity<Self>) -> PopupMenu {
        self.worktree_row_menu(menu, tree, repo)
    }

    pub(super) fn wip_file_menu(&self, menu: PopupMenu, file: status::FileEntry, staged: bool, workdir: String, repo: Entity<Self>) -> PopupMenu {
        let files: Vec<String> = std::iter::once(file.path.clone()).chain(file.old_path.clone()).collect();
        let mut menu = menu.min_w(px(200.));
        if staged {
            let files = files.clone();
            menu = menu.item(act(repo.clone(), "Unstage", move |s, w, cx| s.run("Unstage", Git::Unstage { files: files.clone() }, w, cx)));
        } else {
            let files = files.clone();
            menu = menu.item(act(repo.clone(), "Stage", move |s, w, cx| s.run("Stage", Git::Stage { files: files.clone() }, w, cx)));
            let path = file.path.clone();
            menu = menu.item(act(repo.clone(), "Discard Changes…", move |s, w, cx| {
                s.run("Discard", Git::Discard { files: vec![path.clone()] }, w, cx);
            }));
        }
        menu = menu.separator();
        if file.status != "untracked" && file.status != "added" {
            let path = file.path.clone();
            menu = menu.item(act(repo.clone(), "Blame", move |s, w, cx| s.blame(path.clone(), w, cx)));
            let path = file.path.clone();
            menu = menu.item(act(repo.clone(), "File History", move |s, w, cx| s.file_history(path.clone(), w, cx)));
        }
        let abs = std::path::Path::new(&workdir).join(&file.path).to_string_lossy().into_owned();
        {
            let abs = abs.clone();
            menu = menu.item(click_item("Open File", move |_, _, _| open_path(abs.clone())));
        }
        {
            let abs = abs.clone();
            menu = menu.item(click_item("Reveal", move |_, _, _| reveal(abs.clone())));
        }
        menu.item(copy_item(repo.clone(), "Copy Path", file.path))
    }

    pub(super) fn commit_file_menu(&self, menu: PopupMenu, path: String, workdir: String, repo: Entity<Self>) -> PopupMenu {
        let mut menu = menu.min_w(px(200.));
        {
            let path = path.clone();
            menu = menu.item(act(repo.clone(), "Blame", move |s, w, cx| s.blame(path.clone(), w, cx)));
        }
        {
            let path = path.clone();
            menu = menu.item(act(repo.clone(), "File History", move |s, w, cx| s.file_history(path.clone(), w, cx)));
        }
        let abs = std::path::Path::new(&workdir).join(&path).to_string_lossy().into_owned();
        {
            let abs = abs.clone();
            menu = menu.item(click_item("Open File", move |_, _, _| open_path(abs.clone())));
        }
        menu.item(copy_item(repo.clone(), "Copy Path", path))
    }

    pub(super) fn column_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        let layout = self.layout.clone();
        let mut menu = menu.min_w(px(220.));
        menu = menu.item(act(repo.clone(), "Graph", |s, _, _| {
            s.layout.show_graph = !s.layout.show_graph; crate::columns::save(&s.layout);
        }).checked(layout.show_graph));
        menu = menu.item(act(repo.clone(), "Branch / Tag", |s, _, _| {
            s.layout.show_refs = !s.layout.show_refs; crate::columns::save(&s.layout);
        }).checked(layout.show_refs));
        menu = menu.item(act(repo.clone(), "Commit Message", |_, _, _| {}).checked(true).disabled(true));
        menu = menu.item(act(repo.clone(), "Author", |s, _, _| {
            s.layout.show_author = !s.layout.show_author; crate::columns::save(&s.layout);
        }).checked(layout.show_author));
        menu = menu.item(act(repo.clone(), "Date", |s, _, _| {
            s.layout.show_date = !s.layout.show_date; crate::columns::save(&s.layout);
        }).checked(layout.show_date));
        menu = menu.item(act(repo.clone(), "SHA", |s, _, _| {
            s.layout.show_sha = !s.layout.show_sha; crate::columns::save(&s.layout);
        }).checked(layout.show_sha));
        menu = menu.separator();
        menu = menu.item(act(repo.clone(), "Compact Graph", |s, _, _| {
            s.compact = !s.compact;
            s.layout.compact = s.compact;
            crate::columns::save(&s.layout);
            crate::prefs::update(|p| p.compact = s.compact);
        }).checked(self.compact));
        menu = menu.separator();
        menu.item(act(repo, "Reset Columns", |s, _, _| {
            s.layout.reset(false);
            s.compact = false;
            crate::columns::save(&s.layout);
            crate::prefs::update(|p| p.compact = false);
        }))
    }

    pub(super) fn back_and_open(&mut self, path: String, cx: &mut Context<Self>) {
        cx.emit(OpenTab(path));
    }

    fn tag_target(&self) -> String {
        self.selected_id.clone().unwrap_or_else(|| "HEAD".into())
    }

    pub(crate) fn repository_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        let undo = self.journal.as_ref().and_then(|j| j.undo_label()).map(|l| format!("Undo {l}")).unwrap_or_else(|| "Undo Git Action".into());
        let redo = self.journal.as_ref().and_then(|j| j.redo_label()).map(|l| format!("Redo {l}")).unwrap_or_else(|| "Redo Git Action".into());
        let can_undo = self.journal.as_ref().and_then(|j| j.undo_label()).is_some();
        let can_redo = self.journal.as_ref().and_then(|j| j.redo_label()).is_some();
        let can_pr = self.forge.as_ref().and_then(|f| f.authenticated) == Some(true);
        let can_lfs = self.data.as_ref().and_then(|d| d.lfs.as_ref()).is_some_and(|l| l.installed);
        menu.min_w(px(280.))
            .item(act_item(repo.clone(), undo, Some("Ctrl+Alt+Z"), !can_undo, |s, w, cx| s.undo(false, w, cx)))
            .item(act_item(repo.clone(), redo, Some("Ctrl+Alt+Shift+Z"), !can_redo, |s, w, cx| s.undo(true, w, cx)))
            .item(act_item(repo.clone(), "Show Reflog…", None, false, |s, w, cx| s.reflog("HEAD".into(), w, cx)))
            .separator()
            .item(act_item(repo.clone(), "Refresh", Some("Ctrl+R"), false, |s, w, cx| s.refresh(w, cx)))
            .separator()
            .item(act_item(repo.clone(), "Fetch All", Some("Ctrl+Shift+F"), false, |s, w, cx| {
                s.run("Fetch", Git::Fetch { remote: None, prune: crate::prefs::prune() }, w, cx);
            }))
            .item(act_item(repo.clone(), "Pull", Some("Ctrl+Shift+P"), false, |s, w, cx| {
                s.run("Pull", Git::Pull { mode: "merge".into() }, w, cx);
            }))
            .item(act_item(repo.clone(), "Push", Some("Ctrl+Shift+U"), false, |s, w, cx| {
                s.run("Push", Git::Push { force: false, skip_lease: false }, w, cx);
            }))
            .separator()
            .item(act_item(repo.clone(), "New Branch…", Some("Ctrl+Shift+B"), false, |s, w, cx| s.new_branch("HEAD", w, cx)))
            .item(act_item(repo.clone(), "New Worktree…", Some("Ctrl+Alt+W"), false, |s, w, cx| s.add_tree(w, cx)))
            .item(act_item(repo.clone(), "Prune Stale Worktrees", None, false, |s, w, cx| {
                s.run("Prune", Git::WorktreePrune { dry_run: false }, w, cx);
            }))
            .item(act_item(repo.clone(), "Create Pull Request…", None, !can_pr, |s, w, cx| s.create_pr_form(w, cx)))
            .item(act_item(repo.clone(), "Stash…", Some("Ctrl+Shift+S"), false, |s, w, cx| s.stash(w, cx)))
            .item(act_item(repo.clone(), "Pop Latest Stash", None, false, |s, w, cx| {
                if s.data.as_ref().is_some_and(|d| d.refs.stashes.is_empty()) {
                    s.show_toast("No stashes", w, cx);
                } else {
                    s.run("Pop stash", Git::StashPop { index: 0 }, w, cx);
                }
            }))
            .separator()
            .item(act_item(repo.clone(), "Stage All", Some("Ctrl+Shift+A"), false, |s, w, cx| {
                s.run("Stage all", Git::StageAll, w, cx);
            }))
            .item(act_item(repo.clone(), "Unstage All", Some("Ctrl+Alt+U"), false, |s, w, cx| {
                s.run("Unstage all", Git::UnstageAll, w, cx);
            }))
            .item(act_item(repo.clone(), "Show Working Changes", Some("Ctrl+0"), false, |s, w, _| s.changes(w)))
            .item(act_item(repo.clone(), "Focus Commit Message", Some("Ctrl+Shift+M"), false, |s, w, cx| {
                s.changes(w);
                s.summary.update(cx, |state, cx| state.focus(w, cx));
            }))
            .item(act_item(repo.clone(), "Filter Sidebar", Some("Ctrl+Alt+F"), false, |s, w, cx| {
                s.sidebar = true;
                s.sidebar_filter.update(cx, |state, cx| state.focus(w, cx));
            }))
            .separator()
            .item(act_item(repo.clone(), "Add Submodule…", None, false, |s, w, cx| {
                s.form("Add Submodule", &[("URL", ""), ("Path", "")], &["Add"],
                    |v, _| Git::SubmoduleAdd { url: v[0].clone(), sub: v[1].clone() }, w, cx);
            }))
            .item(act_item(repo, "Track Files with Git LFS…", None, !can_lfs, |s, w, cx| {
                s.form("Track Files with Git LFS", &[("Pattern", "")], &["Track"],
                    |v, _| Git::LfsTrack { pattern: v[0].clone() }, w, cx);
            }))
    }

    pub(crate) fn edit_menu(&self, menu: PopupMenu, _repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(220.))
            .item(menu_item("Cut", Some("Ctrl+X"), false, |_, w, cx| {
                w.dispatch_action(Box::new(gpui_component::input::Cut), cx);
            }))
            .item(menu_item("Copy", Some("Ctrl+C"), false, |_, w, cx| {
                w.dispatch_action(Box::new(gpui_component::input::Copy), cx);
            }))
            .item(menu_item("Paste", Some("Ctrl+V"), false, |_, w, cx| {
                w.dispatch_action(Box::new(gpui_component::input::Paste), cx);
            }))
            .separator()
            .item(menu_item("Select All", Some("Ctrl+A"), false, |_, w, cx| {
                w.dispatch_action(Box::new(gpui_component::input::SelectAll), cx);
            }))
    }

    pub(crate) fn view_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(220.))
            .item(act_item(repo.clone(), "Toggle Sidebar", Some("Ctrl+J"), false, |s, _, _| s.sidebar = !s.sidebar))
            .item(act_item(repo.clone(), "Show Working Changes", Some("Ctrl+0"), false, |s, w, _| s.changes(w)))
            .item(act_item(repo.clone(), "Jump to HEAD", Some("Ctrl+H"), false, |s, w, cx| s.jump_to_head(w, cx)))
            .item(act_item(repo, "Compare…", None, false, |s, w, cx| s.compare_form(w, cx)))
    }

    pub(super) fn pr_menu(&self, menu: PopupMenu, pr: leviathan_core::forge::PullRequest, repo: Entity<Self>) -> PopupMenu {
        let number = pr.number as u64;
        let url = pr.url.clone();
        let mut menu = menu.min_w(px(200.))
            .item(act(repo.clone(), "Check Out", move |s, w, cx| {
                s.run("Checkout request", Git::PrCheckout { number }, w, cx);
            }));
        if url.starts_with("https://") || url.starts_with("http://") {
            let open = url.clone();
            menu = menu.item(click_item("Open in Browser", move |_, _, cx| cx.open_url(&open)));
        }
        menu.item(copy_item(repo, "Copy URL", url))
    }

    pub(super) fn branch_bar_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(220.))
            .item(act(repo.clone(), "New Branch…", |s, w, cx| s.new_branch("HEAD", w, cx)))
            .item(act(repo, "Create Tag…", |s, w, cx| s.new_tag("HEAD", w, cx)))
    }

    pub(super) fn commit_more_menu(&self, menu: PopupMenu, id: String, message: String, repo: Entity<Self>) -> PopupMenu {
        let checkout = id.clone();
        let tag = id.clone();
        let soft = id.clone();
        let mixed = id.clone();
        let hard = id.clone();
        menu.min_w(px(200.))
            .item(act(repo.clone(), "Check Out (detached)", move |s, w, cx| {
                s.run("Checkout", Git::Checkout { target: checkout.clone(), remote: false, auto_stash: true }, w, cx);
            }))
            .item(act(repo.clone(), "Create Tag…", move |s, w, cx| s.new_tag(&tag, w, cx)))
            .separator()
            .item(act(repo.clone(), "Reset Soft", move |s, w, cx| {
                s.run("Reset", Git::Reset { target: soft.clone(), mode: "soft".into() }, w, cx);
            }))
            .item(act(repo.clone(), "Reset Mixed", move |s, w, cx| {
                s.run("Reset", Git::Reset { target: mixed.clone(), mode: "mixed".into() }, w, cx);
            }))
            .item(act(repo.clone(), "Reset Hard…", move |s, w, cx| {
                s.run("Reset", Git::Reset { target: hard.clone(), mode: "hard".into() }, w, cx);
            }))
            .separator()
            .item(copy_item(repo.clone(), "Copy SHA", id))
            .item(copy_item(repo.clone(), "Copy Message", message))
    }

    pub(super) fn commit_options_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        let gpg = self.data.as_ref().and_then(|d| d.status.gpg_sign).unwrap_or(false);
        menu.min_w(px(260.))
            .item(act(repo.clone(), "Skip Git Hooks (--no-verify)", |s, _, _| s.no_verify = !s.no_verify).checked(self.no_verify))
            .separator()
            .item(act(repo.clone(), format!("Signing: Git Config Default ({})", if gpg { "On" } else { "Off" }), |s, _, _| s.sign = None).checked(self.sign.is_none()))
            .item(act(repo.clone(), "Sign Commit (-S)", |s, _, _| s.sign = Some(true)).checked(self.sign == Some(true)))
            .item(act(repo, "Do Not Sign (--no-gpg-sign)", |s, _, _| s.sign = Some(false)).checked(self.sign == Some(false)))
    }

    pub(super) fn commit_bar_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        let target = self.tag_target();
        menu.min_w(px(220.))
            .item(act(repo, "Create Tag…", move |s, w, cx| s.new_tag(&target, w, cx)))
    }

    pub(super) fn pull_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(240.))
            .item(act(repo.clone(), "Pull (merge if needed)", |s, w, cx| {
                s.run("Pull", Git::Pull { mode: "merge".into() }, w, cx);
            }))
            .item(act(repo.clone(), "Pull (fast-forward only)", |s, w, cx| {
                s.run("Pull", Git::Pull { mode: "ff-only".into() }, w, cx);
            }))
            .item(act(repo, "Pull (rebase)", |s, w, cx| {
                s.run("Pull", Git::Pull { mode: "rebase".into() }, w, cx);
            }))
    }

    pub(super) fn push_rejected_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(220.))
            .item(act(repo.clone(), "Force Push (with lease)", |s, w, cx| {
                s.push_rejected = None;
                s.run("Force push", Git::Push { force: true, skip_lease: false }, w, cx);
            }))
            .item(act(repo.clone(), "Force Push (--force)", |s, w, cx| {
                s.push_rejected = None;
                s.run("Force push", Git::Push { force: true, skip_lease: true }, w, cx);
            }))
            .separator()
            .item(act(repo.clone(), "Pull Instead", |s, w, cx| {
                s.run("Pull", Git::Pull { mode: "merge".into() }, w, cx);
            }))
            .item(act(repo, "Dismiss", |s, _, _| {
                s.push_rejected = None;
                s.push_stale_lease = false;
            }))
    }

    pub(super) fn push_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(240.))
            .item(act(repo.clone(), "Push", |s, w, cx| {
                s.run("Push", Git::Push { force: false, skip_lease: false }, w, cx);
            }))
            .item(act(repo.clone(), "Force Push (with lease)", |s, w, cx| {
                s.run("Force push", Git::Push { force: true, skip_lease: false }, w, cx);
            }))
            .item(act(repo, "Force Push (--force)", |s, w, cx| {
                s.run("Force push", Git::Push { force: true, skip_lease: true }, w, cx);
            }))
    }

    pub(super) fn stash_bar_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(220.))
            .item(act(repo.clone(), "Stash with message…", |s, w, cx| s.stash(w, cx)))
            .item(act(repo, "Pop latest stash", |s, w, cx| {
                if s.data.as_ref().is_some_and(|d| !d.refs.stashes.is_empty()) {
                    s.run("Pop stash", Git::StashPop { index: 0 }, w, cx);
                }
            }))
    }

    pub(super) fn worktrees_bar_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(220.))
            .item(act(repo.clone(), "Add Worktree…", |s, w, cx| s.add_tree(w, cx)))
            .item(act(repo.clone(), "Preview Prune", |s, w, cx| {
                s.run("Preview prune", Git::WorktreePrune { dry_run: true }, w, cx);
            }))
            .item(act(repo, "Prune", |s, w, cx| {
                s.run("Prune", Git::WorktreePrune { dry_run: false }, w, cx);
            }))
    }

    pub(crate) fn help_menu(&self, menu: PopupMenu, repo: Entity<Self>) -> PopupMenu {
        menu.min_w(px(220.))
            .item(act(repo.clone(), "Keyboard Shortcuts", |s, w, _| s.menu(Menu::Help, w)))
            .separator()
            .item(act(repo.clone(), "Check for Updates…", |_, _, cx| cx.emit(crate::repo::CheckForUpdates)))
            .item(act(repo, "About Leviathan", |_, _, cx| cx.emit(crate::repo::OpenAbout)))
    }
}

pub(super) fn with_menu<E, F>(element: E, build: F) -> gpui_component::menu::ContextMenu<E>
where
    E: ParentElement + Styled + IntoElement + 'static,
    F: Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
{
    element.context_menu(build)
}

pub(super) fn pills_for(row: &graph::GraphRow) -> Vec<GraphPill> {
    group_pills(&row.refs)
}
