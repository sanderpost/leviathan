//! Native right-click menus matching the macOS Leviathan actions.
use super::*;
use crate::pills::{group_pills, GraphPill};
use tools::optional;
use gpui_component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};

fn act(
    repo: Entity<Repo>,
    label: impl Into<SharedString>,
    f: impl Fn(&mut Repo, &mut Window, &mut Context<Repo>) + Clone + 'static,
) -> PopupMenuItem {
    PopupMenuItem::new(label).on_click(move |_, w, cx| {
        let handle = w.window_handle();
        let f = f.clone();
        let repo = repo.clone();
        let _ = handle.update(cx, |_, window, cx| {
            let _ = repo.update(cx, |this, cx| {
                f(this, window, cx);
                cx.notify();
            });
        });
    })
}

fn copy_item(label: &'static str, text: String) -> PopupMenuItem {
    PopupMenuItem::new(label).on_click(move |_, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
    })
}

fn reveal(path: String) {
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
    fn find_branch(&self, name: &str) -> Option<refs::BranchInfo> {
        self.data.as_ref().and_then(|d| {
            d.refs.local.iter().chain(d.refs.remote.iter())
                .find(|b| b.name == name || b.full_name == name)
                .cloned()
        })
    }

    pub(super) fn commit_menu(&self, menu: PopupMenu, id: String, repo: Entity<Self>) -> PopupMenu {
        let Some(row) = self.data.as_ref().and_then(|d| d.graph.rows.iter().find(|r| r.id == id)) else {
            return menu.item(copy_item("Copy SHA", id));
        };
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
                menu = menu.item(act(repo.clone(), format!("Open Worktree for {name}"), move |s, _, cx| {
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
                s.run("Merge", Git::Merge { target: merge.clone(), mode: "default".into(), delete_orig: false }, w, cx);
            }));
            for (title, mode) in [("Fast-Forward Only (--ff-only)", "ff-only"), ("Create Merge Commit (--no-ff)", "no-ff"), ("Squash Merge (--squash)", "squash")] {
                let name = name.clone();
                menu = menu.item(act(repo.clone(), format!("Merge {name}: {title}"), move |s, w, cx| {
                    s.run("Merge", Git::Merge { target: name.clone(), mode: mode.into(), delete_orig: false }, w, cx);
                }));
            }
            let onto = name.clone();
            menu = menu.item(act(repo.clone(), format!("Rebase {current} onto {name}"), move |s, w, cx| {
                s.run("Rebase", Git::Rebase { onto: onto.clone() }, w, cx);
            }));
        }
        if head.as_deref() == Some(id.as_str()) {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Edit Commit Message…", move |s, w, cx| {
                s.inspect(id.clone(), false, w, cx);
                s.amend = true;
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
        for (title, mode) in [
            ("Reset Soft: keep all changes staged", "soft"),
            ("Reset Mixed: keep working copy, unstage", "mixed"),
            ("Reset Hard: discard all changes", "hard"),
        ] {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), format!("{title}"), move |s, w, cx| {
                s.run("Reset", Git::Reset { target: id.clone(), mode: mode.into() }, w, cx);
            }));
        }
        if !locals.is_empty() || !remotes.is_empty() {
            menu = menu.separator();
            for r in &locals {
                if let Some(info) = self.find_branch(&r.name) && info.worktree_path.is_none() {
                    let name = info.name.clone();
                    let remote = info.remote.clone();
                    menu = menu.item(act(repo.clone(), format!("Delete {name}…"), move |s, w, cx| {
                        s.run("Delete branch", Git::BranchDelete { name: name.clone(), remote: remote.clone(), force: false }, w, cx);
                    }));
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
        menu = menu.item(act(repo.clone(), "Apply Patch…", |s, w, cx| {
            s.form("Apply patch", &[("Patch path", "")], &["Apply patch"],
                |v, _| Git::PatchApply { file: v[0].clone() }, w, cx);
        }));
        menu = menu.separator();
        menu = menu.item(copy_item("Copy SHA", id.clone()));
        menu = menu.item(copy_item("Copy Message", summary));
        menu = menu.separator();
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Create Tag Here…", move |s, w, cx| s.new_tag(&id, w, cx)));
        }
        {
            let id = id.clone();
            menu = menu.item(act(repo.clone(), "Create Annotated Tag Here…", move |s, w, cx| s.new_tag(&id, w, cx)));
        }
        menu
    }

    pub(super) fn pill_menu(&self, menu: PopupMenu, pill: GraphPill, commit: String, repo: Entity<Self>) -> PopupMenu {
        if pill.tag {
            if let Some(tag) = self.data.as_ref().and_then(|d| d.refs.tags.iter().find(|t| t.name == pill.name).cloned()) {
                return self.tag_menu(menu, tag, repo);
            }
        }
        let current = self.data.as_ref().and_then(|d| d.status.branch.clone()).unwrap_or_else(|| "HEAD".into());
        let local = pill.local.then(|| self.find_branch(&pill.name)).flatten();
        let remote = pill.remote_name.as_ref().and_then(|n| self.find_branch(n));
        let target = local.as_ref().map(|b| b.name.clone())
            .or_else(|| remote.as_ref().map(|b| b.name.clone()))
            .unwrap_or_else(|| pill.display.clone());
        let is_head = local.as_ref().is_some_and(|b| b.is_head);
        let mut menu = menu.min_w(px(240.));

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
            menu = menu.separator();
        } else {
            if let Some(path) = pill.worktree_path.clone() {
                let label = crate::theme::file_name(&path).to_string();
                menu = menu.item(act(repo.clone(), format!("Open Worktree ({label})"), move |s, _, cx| {
                    s.back_and_open(path.clone(), cx);
                }));
            } else if let Some(info) = local.clone().or(remote.clone()) {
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
                s.run("Merge", Git::Merge { target: merge.clone(), mode: "default".into(), delete_orig: false }, w, cx);
            }));
            for (title, mode) in [("Fast-Forward Only (--ff-only)", "ff-only"), ("Create Merge Commit (--no-ff)", "no-ff"), ("Squash Merge (--squash)", "squash")] {
                let target = target.clone();
                menu = menu.item(act(repo.clone(), format!("Merge: {title}"), move |s, w, cx| {
                    s.run("Merge", Git::Merge { target: target.clone(), mode: mode.into(), delete_orig: false }, w, cx);
                }));
            }
            let onto = target.clone();
            menu = menu.item(act(repo.clone(), format!("Rebase {current} onto {target}"), move |s, w, cx| {
                s.run("Rebase", Git::Rebase { onto: onto.clone() }, w, cx);
            }));
            menu = menu.separator();
        }

        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Create Branch Here…", move |s, w, cx| s.new_branch(&commit, w, cx)));
        }
        if pill.worktree_path.is_none() && !is_head {
            let target = target.clone();
            menu = menu.item(act(repo.clone(), "Create Worktree Here…", move |s, w, cx| s.add_tree_from(&target, w, cx)));
        }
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
        if let Some(info) = local.clone() && !info.is_head && info.worktree_path.is_none() {
            let name = info.name.clone();
            menu = menu.item(act(repo.clone(), format!("Delete {name}…"), move |s, w, cx| {
                s.run("Delete branch", Git::BranchDelete { name: name.clone(), remote: None, force: false }, w, cx);
            }));
        }
        if let Some(info) = remote.clone() {
            let name = info.name.clone();
            let remote_name = info.remote.clone();
            menu = menu.item(act(repo.clone(), format!("Delete {name}…"), move |s, w, cx| {
                s.run("Delete branch", Git::BranchDelete { name: name.clone(), remote: remote_name.clone(), force: false }, w, cx);
            }));
        }
        if let (Some(local), Some(remote)) = (local.clone(), remote.clone()) && !local.is_head && local.worktree_path.is_none() {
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
        menu = menu.separator();
        menu = menu.item(copy_item("Copy Branch Name", target));
        menu = menu.item(copy_item("Copy Commit SHA", commit.clone()));
        if let Some(row) = self.data.as_ref().and_then(|d| d.graph.rows.iter().find(|r| r.id == commit)) {
            menu = menu.item(copy_item("Copy Commit Message", row.summary.clone()));
        }
        menu = menu.separator();
        {
            let commit = commit.clone();
            menu = menu.item(act(repo.clone(), "Create Tag Here…", move |s, w, cx| s.new_tag(&commit, w, cx)));
        }
        menu
    }

    pub(super) fn branch_context_menu(&self, menu: PopupMenu, b: refs::BranchInfo, repo: Entity<Self>) -> PopupMenu {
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
                s.run("Merge", Git::Merge { target: name.clone(), mode: "default".into(), delete_orig: false }, w, cx);
            }));
            for (title, mode) in [("Fast-Forward Only (--ff-only)", "ff-only"), ("Create Merge Commit (--no-ff)", "no-ff"), ("Squash Merge (--squash)", "squash")] {
                let name = b.name.clone();
                menu = menu.item(act(repo.clone(), format!("Merge: {title}"), move |s, w, cx| {
                    s.run("Merge", Git::Merge { target: name.clone(), mode: mode.into(), delete_orig: false }, w, cx);
                }));
            }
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
        for title in ["Solo in Graph", "Hide in Graph", "Pin to Left"] {
            let name = b.full_name.clone();
            menu = menu.item(act(repo.clone(), title, move |s, w, cx| {
                match title {
                    "Solo in Graph" => { s.filter.exclude.clear(); s.filter.include = vec![name.clone()]; }
                    "Hide in Graph" => { s.filter.include.clear(); s.filter.exclude.push(name.clone()); }
                    _ => s.filter.pin = Some(name.clone()),
                }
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
            let name = b.name.clone();
            let upstream = b.upstream.clone().unwrap_or_else(|| format!("origin/{name}"));
            menu = menu.item(act(repo.clone(), "Set Upstream…", move |s, w, cx| {
                let name = name.clone();
                let upstream = upstream.clone();
                s.form("Set upstream", &[("Remote branch", &upstream)], &["Set upstream"],
                    move |v, _| Git::BranchUpstream { name: name.clone(), upstream: v[0].clone() }, w, cx);
            }));
        }
        menu = menu.item(copy_item("Copy Branch Name", b.name.clone()));
        if !b.is_head {
            menu = menu.separator();
            let name = b.name.clone();
            let remote = b.remote.clone();
            menu = menu.item(act(repo.clone(), if b.remote.is_some() { format!("Delete {} on Remote…", b.name) } else { format!("Delete {}…", b.name) }, move |s, w, cx| {
                s.run("Delete branch", Git::BranchDelete { name: name.clone(), remote: remote.clone(), force: false }, w, cx);
            }));
            if b.remote.is_none() {
                if let Some(upstream) = &b.upstream && let Some((remote, _)) = upstream.split_once('/') {
                    let local = b.name.clone();
                    let remote = remote.to_string();
                    let remote_branch = upstream.clone();
                    menu = menu.item(act(repo.clone(), format!("Delete {} and {upstream}…", b.name), move |s, w, cx| {
                        s.run("Delete branches", Git::BranchDeleteBoth {
                            local: local.clone(), remote: remote.clone(), remote_branch: remote_branch.clone(), force: false,
                        }, w, cx);
                    }));
                }
            }
        }
        menu
    }

    pub(super) fn tag_menu(&self, menu: PopupMenu, tag: refs::TagInfo, repo: Entity<Self>) -> PopupMenu {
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
        if remotes.len() == 1 {
            let name = tag.name.clone();
            let remote = remotes[0].name.clone();
            menu = menu.item(act(repo.clone(), "Push Tag", move |s, w, cx| {
                s.run("Push tag", Git::TagPush { name: name.clone(), remote: remote.clone() }, w, cx);
            }));
        } else {
            for remote in &remotes {
                let name = tag.name.clone();
                let remote_name = remote.name.clone();
                menu = menu.item(act(repo.clone(), format!("Push Tag to {}", remote.name), move |s, w, cx| {
                    s.run("Push tag", Git::TagPush { name: name.clone(), remote: remote_name.clone() }, w, cx);
                }));
            }
        }
        menu = menu.item(copy_item("Copy Name", tag.name.clone()));
        menu = menu.separator();
        {
            let name = tag.name.clone();
            menu = menu.item(act(repo.clone(), "Delete Tag Locally…", move |s, w, cx| {
                s.run("Delete tag", Git::TagDelete { name: name.clone() }, w, cx);
            }));
        }
        for remote in remotes {
            let name = tag.name.clone();
            let remote_name = remote.name.clone();
            menu = menu.item(act(repo.clone(), format!("Delete Tag from {}…", remote.name), move |s, w, cx| {
                s.run("Delete remote tag", Git::TagDeleteRemote { name: name.clone(), remote: remote_name.clone() }, w, cx);
            }));
        }
        menu
    }

    pub(super) fn remote_menu(&self, menu: PopupMenu, remote: refs::RemoteInfo, repo: Entity<Self>) -> PopupMenu {
        let mut menu = menu.min_w(px(200.));
        {
            let name = remote.name.clone();
            menu = menu.item(act(repo.clone(), format!("Fetch {}", remote.name), move |s, w, cx| {
                s.run("Fetch", Git::Fetch { remote: Some(name.clone()), prune: true }, w, cx);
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
            menu = menu.item(copy_item("Copy URL", url));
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
        let mut menu = menu.min_w(px(240.));
        if !tree.is_current && !tree.prunable && !tree.bare {
            let path = tree.path.clone();
            menu = menu.item(act(repo.clone(), "Open in New Tab", move |s, _, cx| s.back_and_open(path.clone(), cx)));
        }
        if let Some(head) = tree.head.clone() {
            menu = menu.item(act(repo.clone(), "Show Commit in Graph", move |s, w, cx| s.inspect(head.clone(), false, w, cx)));
        }
        {
            let path = tree.path.clone();
            menu = menu.item(PopupMenuItem::new("Reveal").on_click(move |_, _, _| reveal(path.clone())));
        }
        menu = menu.item(copy_item("Copy Path", tree.path.clone()));
        if !tree.is_main {
            menu = menu.separator();
            if tree.locked {
                let target = tree.path.clone();
                menu = menu.item(act(repo.clone(), "Unlock Worktree", move |s, w, cx| {
                    s.run("Unlock", Git::WorktreeUnlock { target: target.clone() }, w, cx);
                }));
            } else {
                let target = tree.path.clone();
                menu = menu.item(act(repo.clone(), "Lock Worktree…", move |s, w, cx| {
                    let target = target.clone();
                    s.form("Lock worktree", &[("Reason (optional)", "")], &["Lock"],
                        move |v, _| Git::WorktreeLock { target: target.clone(), reason: optional(&v[0]) }, w, cx);
                }));
            }
            if tree.prunable {
                menu = menu.item(act(repo.clone(), "Prune Stale Worktrees", |s, w, cx| {
                    s.run("Prune", Git::WorktreePrune { dry_run: false }, w, cx);
                }));
            }
            if !tree.is_current {
                menu = menu.separator();
                let target = tree.path.clone();
                menu = menu.item(act(repo.clone(), "Remove Worktree…", move |s, w, cx| {
                    s.run("Remove worktree", Git::WorktreeRemove { target: target.clone(), force: false, delete_branch: false }, w, cx);
                }));
                if tree.branch_short.is_some() {
                    let target = tree.path.clone();
                    menu = menu.item(act(repo, "Remove Worktree & Delete Branch…", move |s, w, cx| {
                        s.run("Remove worktree", Git::WorktreeRemove { target: target.clone(), force: false, delete_branch: true }, w, cx);
                    }));
                }
            }
        }
        menu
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
            menu = menu.item(PopupMenuItem::new("Open File").on_click(move |_, _, _| open_path(abs.clone())));
        }
        {
            let abs = abs.clone();
            menu = menu.item(PopupMenuItem::new("Reveal").on_click(move |_, _, _| reveal(abs.clone())));
        }
        menu.item(copy_item("Copy Path", file.path))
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
            menu = menu.item(PopupMenuItem::new("Open File").on_click(move |_, _, _| open_path(abs.clone())));
        }
        menu.item(copy_item("Copy Path", path))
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

    fn back_and_open(&mut self, path: String, cx: &mut Context<Self>) {
        cx.emit(OpenTab(path));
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
