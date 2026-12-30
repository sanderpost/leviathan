//! Worktree-related context-menu items matching the macOS Leviathan menus.
use super::menus::{act, copy_item, reveal};
use super::*;
use crate::pills::GraphPill;
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use tools::optional;

/// Platform label for revealing a path, matching Finder / Explorer / file managers.
pub(super) fn reveal_label() -> &'static str {
    #[cfg(target_os = "macos")]
    { "Reveal in Finder" }
    #[cfg(target_os = "windows")]
    { "Show in Explorer" }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    { "Open Containing Folder" }
}

/// Linked (non-main) worktree that has `full_name` checked out, matching `RepoStore.worktree(forBranch:)`.
pub(super) fn linked_worktree_for_branch<'a>(
    trees: &'a [worktree::WorktreeInfo],
    full_name: &str,
) -> Option<&'a worktree::WorktreeInfo> {
    trees.iter().find(|wt| !wt.is_main && wt.branch.as_deref() == Some(full_name))
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MenuBit {
    Item(String),
    Separator,
    Submenu { label: String, items: Vec<String> },
}

#[cfg(test)]
pub(super) fn worktree_row_bits(tree: &worktree::WorktreeInfo) -> Vec<MenuBit> {
    let mut bits = Vec::new();
    if !tree.is_current && !tree.prunable && !tree.bare {
        bits.push(MenuBit::Item("Open in New Tab".into()));
    }
    if tree.head.is_some() {
        bits.push(MenuBit::Item("Show Commit in Graph".into()));
    }
    if !tree.prunable {
        bits.push(MenuBit::Item(reveal_label().into()));
    }
    bits.push(MenuBit::Item("Copy Path".into()));
    if !tree.is_main {
        bits.push(MenuBit::Separator);
        bits.push(MenuBit::Item(if tree.locked { "Unlock Worktree".into() } else { "Lock Worktree…".into() }));
        if tree.prunable {
            bits.push(MenuBit::Item("Prune Stale Worktrees".into()));
        }
        bits.push(MenuBit::Separator);
        bits.push(MenuBit::Item("Remove Worktree…".into()));
        if tree.branch_short.is_some() {
            bits.push(MenuBit::Item("Remove Worktree & Delete Branch…".into()));
        }
    }
    bits
}

#[cfg(test)]
pub(super) fn detached_pill_bits(name: &str) -> Vec<MenuBit> {
    vec![
        MenuBit::Item(format!("Open Worktree ({name})")),
        MenuBit::Item(reveal_label().into()),
        MenuBit::Separator,
        MenuBit::Item("Remove Worktree…".into()),
    ]
}

#[cfg(test)]
pub(super) fn pill_create_worktree_bits(
    worktree_path: Option<&str>,
    is_head_branch: bool,
    target_name: &str,
    short_id: &str,
) -> Vec<MenuBit> {
    if worktree_path.is_none() && !is_head_branch {
        vec![MenuBit::Submenu {
            label: "Create Worktree From".into(),
            items: vec![target_name.to_string(), format!("Commit {short_id}")],
        }]
    } else {
        vec![MenuBit::Item("Create Worktree Here…".into())]
    }
}

#[cfg(test)]
pub(super) fn linked_remove_bits(worktree_name: &str, branch: &str) -> Vec<MenuBit> {
    vec![
        MenuBit::Item(format!("Remove Worktree ({worktree_name})…")),
        MenuBit::Item(format!("Remove Worktree & Delete {branch}…")),
    ]
}

fn remove_worktree_item(
    repo: Entity<Repo>,
    label: String,
    target: String,
    delete_branch: bool,
) -> PopupMenuItem {
    act(repo, label, move |s, w, cx| {
        s.run(
            "Remove worktree",
            Git::WorktreeRemove { target: target.clone(), force: false, delete_branch },
            w,
            cx,
        );
    })
}

impl Repo {
    pub(super) fn worktree_row_menu(
        &self,
        menu: PopupMenu,
        tree: worktree::WorktreeInfo,
        repo: Entity<Self>,
    ) -> PopupMenu {
        let mut menu = menu.min_w(px(240.));
        if !tree.is_current && !tree.prunable && !tree.bare {
            let path = tree.path.clone();
            menu = menu.item(act(repo.clone(), "Open in New Tab", move |s, _, cx| s.back_and_open(path.clone(), cx)));
        }
        if let Some(head) = tree.head.clone() {
            menu = menu.item(act(repo.clone(), "Show Commit in Graph", move |s, w, cx| s.inspect(head.clone(), false, w, cx)));
        }
        if !tree.prunable {
            let path = tree.path.clone();
            menu = menu.item(PopupMenuItem::new(reveal_label()).on_click(move |_, _, _| reveal(path.clone())));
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
            menu = menu.separator();
            menu = menu.item(remove_worktree_item(repo.clone(), "Remove Worktree…".into(), tree.path.clone(), false));
            if tree.branch_short.is_some() {
                menu = menu.item(remove_worktree_item(repo, "Remove Worktree & Delete Branch…".into(), tree.path.clone(), true));
            }
        }
        menu
    }
}

impl MenuModel {
    pub(super) fn detached_worktree_pill_menu(
        &self,
        menu: PopupMenu,
        pill: &GraphPill,
        repo: Entity<Repo>,
    ) -> PopupMenu {
        let name = pill.worktree_name.clone().unwrap_or_else(|| pill.display.clone());
        let path = pill.worktree_path.clone().unwrap_or_default();
        let mut menu = menu.min_w(px(240.));
        {
            let path = path.clone();
            menu = menu.item(act(repo.clone(), format!("Open Worktree ({name})"), move |s, _, cx| {
                s.back_and_open(path.clone(), cx);
            }));
        }
        {
            let path = path.clone();
            menu = menu.item(PopupMenuItem::new(reveal_label()).on_click(move |_, _, _| reveal(path.clone())));
        }
        menu = menu.separator();
        menu.item(remove_worktree_item(repo, "Remove Worktree…".into(), path, false))
    }

    /// Sidebar or graph branch: remove items when the branch is checked out in a linked worktree.
    /// Returns true when the remove items were added (caller should skip Delete).
    pub(super) fn append_linked_worktree_remove(
        &self,
        menu: PopupMenu,
        full_name: &str,
        branch_name: &str,
        repo: Entity<Repo>,
    ) -> (PopupMenu, bool) {
        let trees = self.data.as_ref().map(|d| d.trees.as_slice()).unwrap_or(&[]);
        append_linked_worktree_remove_for(menu, trees, full_name, branch_name, repo)
    }
}

/// Graph pill: Mac `Create Worktree From` submenu, or `Create Worktree Here…`.
pub(super) fn append_pill_create_worktree(
    menu: PopupMenu,
    pill: &GraphPill,
    target_name: &str,
    commit: &str,
    short_id: &str,
    is_head_branch: bool,
    repo: Entity<Repo>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    if pill.worktree_path.is_none() && !is_head_branch {
        let branch = target_name.to_string();
        let commit_id = commit.to_string();
        let commit_label = format!("Commit {short_id}");
        let repo_branch = repo.clone();
        let repo_commit = repo;
        menu.submenu("Create Worktree From", window, cx, move |menu, _, _| {
            let branch = branch.clone();
            let commit_id = commit_id.clone();
            menu.item(act(repo_branch.clone(), branch.clone(), move |s, w, cx| s.add_tree_from(&branch, w, cx)))
                .item(act(repo_commit.clone(), commit_label.clone(), move |s, w, cx| s.add_tree_from(&commit_id, w, cx)))
        })
    } else {
        let commit = commit.to_string();
        menu.item(act(repo, "Create Worktree Here…", move |s, w, cx| s.add_tree_from(&commit, w, cx)))
    }
}

pub(super) fn append_linked_worktree_remove_for(
    mut menu: PopupMenu,
    trees: &[worktree::WorktreeInfo],
    full_name: &str,
    branch_name: &str,
    repo: Entity<Repo>,
) -> (PopupMenu, bool) {
    let Some(wt) = linked_worktree_for_branch(trees, full_name) else {
        return (menu, false);
    };
    menu = menu.item(remove_worktree_item(
        repo.clone(),
        format!("Remove Worktree ({})…", wt.name),
        wt.path.clone(),
        false,
    ));
    menu = menu.item(remove_worktree_item(
        repo,
        format!("Remove Worktree & Delete {branch_name}…"),
        wt.path.clone(),
        true,
    ));
    (menu, true)
}

#[cfg(test)]
mod tests {
    use super::{
        detached_pill_bits, linked_remove_bits, linked_worktree_for_branch, pill_create_worktree_bits,
        reveal_label, worktree_row_bits, MenuBit,
    };
    use leviathan_core::worktree;

    fn tree(main: bool, current: bool, prunable: bool, locked: bool, branch: Option<&str>) -> worktree::WorktreeInfo {
        worktree::WorktreeInfo {
            path: "/tmp/wt".into(),
            name: "wt".into(),
            head: Some("abc".into()),
            branch: branch.map(|b| format!("refs/heads/{b}")),
            branch_short: branch.map(str::to_string),
            detached: branch.is_none(),
            bare: false,
            is_main: main,
            is_current: current,
            locked,
            lock_reason: None,
            prunable,
            prunable_reason: None,
            main_path: "/tmp/repo".into(),
        }
    }

    fn labels(bits: &[MenuBit]) -> Vec<String> {
        bits.iter().map(|b| match b {
            MenuBit::Item(s) => s.clone(),
            MenuBit::Separator => "—".into(),
            MenuBit::Submenu { label, items } => format!("{label}:{}", items.join("|")),
        }).collect()
    }

    #[test]
    fn worktree_row_matches_mac_including_current_linked() {
        let bits = worktree_row_bits(&tree(false, true, false, false, Some("feat")));
        assert_eq!(labels(&bits), vec![
            "Show Commit in Graph",
            reveal_label(),
            "Copy Path",
            "—",
            "Lock Worktree…",
            "—",
            "Remove Worktree…",
            "Remove Worktree & Delete Branch…",
        ]);
    }

    #[test]
    fn prunable_worktree_hides_reveal_and_offers_prune() {
        let bits = worktree_row_bits(&tree(false, false, true, false, Some("feat")));
        assert!(!labels(&bits).iter().any(|s| s == reveal_label()));
        assert!(labels(&bits).contains(&"Prune Stale Worktrees".into()));
        assert!(labels(&bits).contains(&"Remove Worktree…".into()));
    }

    #[test]
    fn main_worktree_has_no_remove() {
        let bits = worktree_row_bits(&tree(true, true, false, false, Some("main")));
        assert_eq!(labels(&bits), vec!["Show Commit in Graph", reveal_label(), "Copy Path"]);
    }

    #[test]
    fn detached_pill_menu_matches_mac() {
        assert_eq!(labels(&detached_pill_bits("spike")), vec![
            "Open Worktree (spike)",
            reveal_label(),
            "—",
            "Remove Worktree…",
        ]);
    }

    #[test]
    fn graph_pill_create_worktree_submenu_or_here() {
        assert_eq!(
            pill_create_worktree_bits(None, false, "feat", "abc1234"),
            vec![MenuBit::Submenu {
                label: "Create Worktree From".into(),
                items: vec!["feat".into(), "Commit abc1234".into()],
            }]
        );
        assert_eq!(
            pill_create_worktree_bits(None, true, "main", "abc1234"),
            vec![MenuBit::Item("Create Worktree Here…".into())]
        );
        assert_eq!(
            pill_create_worktree_bits(Some("/tmp/wt"), false, "feat", "abc1234"),
            vec![MenuBit::Item("Create Worktree Here…".into())]
        );
    }

    #[test]
    fn linked_worktree_lookup_skips_main() {
        let trees = vec![
            tree(true, true, false, false, Some("main")),
            tree(false, false, false, false, Some("feat")),
        ];
        assert!(linked_worktree_for_branch(&trees, "refs/heads/main").is_none());
        assert_eq!(linked_worktree_for_branch(&trees, "refs/heads/feat").unwrap().name, "wt");
        assert_eq!(labels(&linked_remove_bits("feat-wt", "feat")), vec![
            "Remove Worktree (feat-wt)…",
            "Remove Worktree & Delete feat…",
        ]);
    }
}
