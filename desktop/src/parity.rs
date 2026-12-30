//! Guard that the GPUI client still exposes the macOS action labels.
//! A missing label means a user-facing capability drifted.

#[cfg(test)]
mod tests {
    const DESKTOP: &str = concat!(
        include_str!("workspace.rs"),
        include_str!("settings.rs"),
        include_str!("prefs.rs"),
        include_str!("theme.rs"),
        include_str!("repo.rs"),
        include_str!("repo/menus.rs"),
        include_str!("repo/history.rs"),
        include_str!("repo/changes.rs"),
        include_str!("repo/tools.rs"),
        include_str!("repo/reflog.rs"),
        include_str!("repo/actions.rs"),
        include_str!("repo/tools/editors.rs"),
        include_str!("repo/worktree_menus.rs"),
    );

    const REQUIRED: &[&str] = &[
        "Force Push (--force)",
        "Pop latest stash",
        "Pop Latest Stash",
        "Fetch All",
        "Show Working Changes",
        "Focus Commit Message",
        "Filter Sidebar",
        "Track Files with Git LFS…",
        "Prune Stale Worktrees",
        "New Worktree…",
        "Auto-Fetch Interval",
        "Auto-Prune",
        "Keep submodules up to date",
        "Delete \".orig\" files after merging",
        "Show All Commits in Graph",
        "Lazy Load Commits in Graph",
        "Initial Commits in Graph",
        "Default Branch Name",
        "Remember tabs",
        "Leviathan Settings",
        "Sync with system",
        "Lavender",
        "Stage folder",
        "Unstage folder",
        "Stage File",
        "Swap",
        "Reload",
        "Load More",
        "Compare with HEAD",
        "Switch Back to",
        "Close other tabs",
        "Create Pull Request…",
        "Force Push",
        "Find in diff",
        "Switch repository tab",
        "OPEN TABS",
        "SUBMODULES",
        "GIT LFS",
        "Diff View",
        "Show in Graph",
        "Unreachable",
        "Add and open",
        "Save again to mark the file resolved anyway",
        "Git reported a problem",
        "Copy Message",
    ];

    #[test]
    fn parity_menu_labels_cover_macos_actions() {
        let missing: Vec<_> = REQUIRED.iter().copied().filter(|label| !DESKTOP.contains(label)).collect();
        assert!(missing.is_empty(), "GPUI sources lost macOS parity labels: {missing:?}");
    }

    const SWIFT_REPO: &str = include_str!("../../app/Sources/Leviathan/Views/RepoView.swift");
    const GPUI_TOOLBAR: &str = include_str!("repo/history.rs");

    fn swift_action_bar_labels() -> Vec<&'static str> {
        let start = SWIFT_REPO.find("HStack(spacing: 8)").expect("Swift action group");
        let block = &SWIFT_REPO[start..];
        let end = block.find(".fixedSize()").expect("Swift action group end");
        let block = &block[..end];
        let mut labels = Vec::new();
        for needle in ["Label(\"Undo\"", "Label(\"Redo\"", "Label(\"Fetch\"", "\"Pull\"", "\"Push\"", "Label(\"Branch\"", "Label(\"Stash\"", "Label(\"Pop\"", "Label(forge.noun"] {
            assert!(block.contains(needle), "Swift action bar lost {needle}");
            labels.push(match needle {
                "Label(\"Undo\"" => "Undo",
                "Label(\"Redo\"" => "Redo",
                "Label(\"Fetch\"" => "Fetch",
                "\"Pull\"" => "Pull",
                "\"Push\"" => "Push",
                "Label(\"Branch\"" => "Branch",
                "Label(\"Stash\"" => "Stash",
                "Label(\"Pop\"" => "Pop",
                _ => "Pull Request",
            });
        }
        labels
    }

    #[test]
    fn parity_toolbar_actions_match_swift() {
        let swift = swift_action_bar_labels();
        assert_eq!(swift, ["Undo", "Redo", "Fetch", "Pull", "Push", "Branch", "Stash", "Pop", "Pull Request"]);
        let start = GPUI_TOOLBAR.find("let mut actions").expect("GPUI toolbar actions");
        let block = &GPUI_TOOLBAR[start..];
        let end = block.find("fn matches_filter").expect("GPUI toolbar end");
        let block = &block[..end];
        let mut last = 0;
        for label in ["\"Undo\"", "\"Redo\"", "\"Fetch\"", "pull_btn", "push_btn", "\"Branch\"", "\"Stash\"", "\"Pop\"", "tb-pr"] {
            let at = block[last..].find(label).unwrap_or_else(|| panic!("GPUI toolbar lost {label}"));
            last += at + label.len();
        }
        for extra in ["tb-refresh", "tb-head", "tb-compare", "tb-stash-msg", "Jump to HEAD", "Compare refs"] {
            assert!(!block.contains(extra), "GPUI toolbar still has extra control {extra}");
        }
    }
}
