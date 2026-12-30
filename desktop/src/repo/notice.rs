//! Success toasts and git error alerts matching the macOS RepoView.

/// How a finished Git operation should report itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Feedback {
    /// Explicit user action: toast successes (except fetch) and alert on errors.
    User,
    /// Follow-up work such as auto submodule update: no toast, log errors.
    Silent,
    /// Auto-fetch: no toast, log errors.
    Background,
}

pub(super) fn is_fetch_label(label: &str) -> bool {
    matches!(label, "Fetch" | "Fetch all" | "Fetch All" | "fetch")
}

/// Success toast text for a user action. Fetch never toasts.
pub(super) fn success_toast_text(label: &str, output: &str) -> Option<String> {
    if is_fetch_label(label) {
        return None;
    }
    let text = output.trim();
    if text.is_empty() {
        Some(format!("{label} complete"))
    } else {
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(2);
        Some(lines[start..].join("\n"))
    }
}

pub(super) fn undo_toast(redo: bool, undo_label: &str) -> String {
    let name = undo_label
        .strip_prefix("Undo ")
        .or_else(|| undo_label.strip_prefix("Redo "))
        .unwrap_or(undo_label);
    format!("{} {}", if redo { "Redid" } else { "Undid" }, name.to_lowercase())
}

pub(super) fn push_toast(force: bool, branch: &str) -> String {
    if force {
        format!("Force pushed {branch}")
    } else if branch.is_empty() {
        "Pushed".into()
    } else {
        format!("Pushed {branch}")
    }
}

pub(super) fn copy_toast(text: &str) -> String {
    let shown = if text.len() > 12 { &text[..10] } else { text };
    format!("Copied {shown}")
}

pub(super) fn checkout_stash_toast(target: &str, reapplied: bool) -> String {
    if reapplied {
        format!("Checked out {target} (stashed & reapplied local changes)")
    } else {
        format!("Checked out {target} — local changes conflicted on reapply and were kept in Stashes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_never_sets_a_success_toast() {
        assert_eq!(success_toast_text("Fetch", "fetch complete"), None);
        assert_eq!(success_toast_text("Fetch", ""), None);
        assert_eq!(success_toast_text("fetch", "Already up to date."), None);
        assert_eq!(success_toast_text("Fetch All", "Fetched all remotes"), None);
        assert!(success_toast_text("Push", "").is_some());
        assert!(success_toast_text("Stash", "Saved working directory").is_some());
    }

    #[test]
    fn user_success_toasts_match_macos_copy() {
        assert_eq!(undo_toast(false, "Undo Commit"), "Undid commit");
        assert_eq!(undo_toast(true, "Redo Commit"), "Redid commit");
        assert_eq!(push_toast(false, "main"), "Pushed main");
        assert_eq!(push_toast(true, "main"), "Force pushed main");
        assert_eq!(copy_toast("abcdef1234567890"), "Copied abcdef1234");
        assert_eq!(copy_toast("short"), "Copied short");
    }
}
