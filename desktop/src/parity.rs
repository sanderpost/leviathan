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
        "Create pull request",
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
}
