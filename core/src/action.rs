//! Typed repository mutations shared by both frontends and the undo journal.
use crate::{
    backup, cli, conflict,
    diff::{self, HunkAction},
    error::Result,
    extras, forge,
    ops::{self, OpOutput},
    rebase::{self, Step as RebaseStep},
    reflog, status, worktree,
};

// Keep the two enums exhaustive without coupling the engine to UniFFI.
#[macro_export]
macro_rules! repository_actions {
    ($declare:ident) => {
        $declare! {
            ReflogRestore { id: String, files: Vec<String> },
            Stage { files: Vec<String> },
            Unstage { files: Vec<String> },
            StageAll,
            UnstageAll,
            Discard { files: Vec<String> },
            DiscardAll,
            HunkStage { file: String, hunk: u64 },
            HunkUnstage { file: String, hunk: u64 },
            HunkDiscard { file: String, hunk: u64 },
            LinesStage { file: String, hunk: u64, lines: Vec<u64> },
            LinesUnstage { file: String, hunk: u64, lines: Vec<u64> },
            LinesDiscard { file: String, hunk: u64, lines: Vec<u64> },
            BackupRestore { backup: String },
            Commit { message: String, amend: bool, no_verify: bool, sign: Option<bool> },
            Checkout { target: String, remote: bool, auto_stash: bool },
            BranchCreate { name: String, start: Option<String>, checkout: bool },
            BranchDelete { name: String, force: bool, remote: Option<String> },
            BranchDeleteBoth { local: String, remote: String, remote_branch: String, force: bool },
            BranchRename { old: String, new: String },
            BranchUpstream { upstream: String, name: String },
            PatchCreate { id: String, dest: String },
            PatchApply { file: String },
            CommitDrop { id: String },
            Merge { target: String, mode: String, delete_orig: bool },
            Rebase { onto: String },
            CherryPick { id: String, no_commit: bool },
            Revert { id: String, no_commit: bool },
            Reset { target: String, mode: String },
            OpContinue { delete_orig: bool },
            OpAbort,
            MergeResume { target: String, message: Option<String> },
            ConflictTake { file: String, side: String, delete_orig: bool },
            StashSave { message: String, untracked: bool },
            StashApply { index: u64 },
            StashPop { index: u64 },
            StashDrop { index: u64 },
            StashBranch { name: String, index: u64 },
            TagCreate { name: String, target: String, message: Option<String> },
            TagDelete { name: String },
            TagDeleteRemote { name: String, remote: String },
            TagDeleteRemotes { name: String, remotes: Vec<String> },
            TagPush { remote: String, name: String },
            Fetch { remote: Option<String>, prune: bool },
            Pull { mode: String },
            Push { force: bool, skip_lease: bool },
            RemoteAdd { name: String, url: String },
            RemoteSetUrl { name: String, url: String },
            RemoteRemove { name: String },
            WorktreeAdd { dest: String, target: Option<String>, new_branch: Option<String>, detach: bool, no_track: bool },
            WorktreeLock { target: String, reason: Option<String> },
            WorktreeUnlock { target: String },
            WorktreePrune { dry_run: bool },
            WorktreeRemove { target: String, force: bool, delete_branch: bool },
            RefSet { name: String, target: String },
            StashStore { message: String, target: String },
            RebaseInteractive { base: Option<String>, steps: Vec<RebaseStep> },
            ConflictSave { file: String, content: String, stage: bool, delete_orig: bool },
            SubmoduleUpdate { sub: Option<String> },
            SubmoduleSync,
            SubmoduleAdd { url: String, sub: String },
            LfsTrack { pattern: String },
            LfsUntrack { pattern: String },
            LfsPull,
            LfsFetch,
            LfsPrune,
            LfsInstall,
            PrCreate { title: String, body: String, base: String, draft: bool },
            PrCheckout { number: u64 },
            UpstreamSync { remote: String, hard: bool, stash: bool },
        }
    };
}

macro_rules! declare_actions {
    ($($variant:ident $({$($field:ident: $ty:ty),*})?,)*) => {
        #[derive(Clone, Debug)]
        pub enum Action { $($variant $({$($field: $ty),*})?,)* }
    };
}
repository_actions!(declare_actions);

fn with_backup(backup: Option<String>) -> OpOutput {
    OpOutput { backup, ..Default::default() }
}

impl Action {
    pub fn run(self, path: &str) -> Result<OpOutput> {
        let repo = git2::Repository::open(path)?;
        let wd = || ops::workdir(&repo);
        let cli_out = |args: &[&str]| -> Result<OpOutput> { Ok(ops::out(cli::git(&wd()?, args)?)) };
        match self {
            Self::ReflogRestore { id, files } => reflog::restore(&repo, &id, &files).map(|_| OpOutput::default()),
            Self::Stage { files } => status::stage(&repo, &files).map(|_| OpOutput::default()),
            Self::Unstage { files } => status::unstage(&repo, &files).map(|_| OpOutput::default()),
            Self::StageAll => status::stage_all(&repo).map(|_| OpOutput::default()),
            Self::UnstageAll => status::unstage_all(&repo).map(|_| OpOutput::default()),
            Self::Discard { files } => status::discard(&repo, &files).map(|id| with_backup(Some(id))),
            Self::DiscardAll => status::discard_all(&repo).map(|id| with_backup(Some(id))),
            Self::HunkStage { file, hunk } => {
                diff::apply_hunk(&repo, &file, hunk as usize, HunkAction::Stage).map(|_| OpOutput::default())
            }
            Self::HunkUnstage { file, hunk } => {
                diff::apply_hunk(&repo, &file, hunk as usize, HunkAction::Unstage).map(|_| OpOutput::default())
            }
            Self::HunkDiscard { file, hunk } => {
                diff::apply_hunk(&repo, &file, hunk as usize, HunkAction::Discard).map(with_backup)
            }
            Self::LinesStage { file, hunk, lines } => {
                let indices: Vec<_> = lines.into_iter().map(|n| n as usize).collect();
                diff::apply_lines(&repo, &file, hunk as usize, &indices, HunkAction::Stage).map(|_| OpOutput::default())
            }
            Self::LinesUnstage { file, hunk, lines } => {
                let indices: Vec<_> = lines.into_iter().map(|n| n as usize).collect();
                diff::apply_lines(&repo, &file, hunk as usize, &indices, HunkAction::Unstage).map(|_| OpOutput::default())
            }
            Self::LinesDiscard { file, hunk, lines } => {
                let indices: Vec<_> = lines.into_iter().map(|n| n as usize).collect();
                diff::apply_lines(&repo, &file, hunk as usize, &indices, HunkAction::Discard).map(with_backup)
            }
            Self::BackupRestore { backup } => backup::restore(&repo, &backup).map(|_| OpOutput::default()),
            Self::Commit { message, amend, no_verify, sign } => {
                ops::commit(&ops::workdir(&repo)?, &message, amend, no_verify, sign)
            }
            Self::Checkout { target, remote, auto_stash } => ops::checkout(&repo, &target, remote, auto_stash),
            Self::BranchCreate { name, start, checkout } => ops::branch_create(&wd()?, &name, start.as_deref(), checkout),
            Self::BranchDelete { name, force, remote } => ops::branch_delete(&wd()?, &name, force, remote.as_deref()),
            Self::BranchDeleteBoth { local, remote, remote_branch, force } => {
                ops::branch_delete_both(&wd()?, &local, &remote, &remote_branch, force)
            }
            Self::BranchRename { old, new } => cli_out(&["branch", "-m", &old, &new]),
            Self::BranchUpstream { upstream, name } => cli_out(&["branch", "--set-upstream-to", &upstream, &name]),
            Self::PatchCreate { id, dest } => ops::create_patch(&wd()?, &id, &dest),
            Self::PatchApply { file } => ops::apply_patch(&wd()?, &file),
            Self::CommitDrop { id } => ops::drop_commit(&repo, &id),
            Self::Merge { target, mode, delete_orig } => {
                let res = ops::merge(&wd()?, &target, &mode)?;
                if delete_orig {
                    ops::delete_orig_files(&repo, None);
                }
                Ok(res)
            }
            Self::Rebase { onto } => cli_out(&["rebase", &onto]),
            Self::CherryPick { id, no_commit } => ops::cherry_pick(&wd()?, &id, no_commit),
            Self::Revert { id, no_commit } => ops::revert(&wd()?, &id, no_commit),
            Self::Reset { target, mode } => ops::reset(&wd()?, &target, &mode),
            Self::OpContinue { delete_orig } => {
                let res = ops::continue_or_abort(&repo, false)?;
                if delete_orig {
                    ops::delete_orig_files(&repo, None);
                }
                Ok(res)
            }
            Self::OpAbort => ops::continue_or_abort(&repo, true),
            Self::MergeResume { target, message } => ops::merge_resume(&repo, &target, message.as_deref()),
            Self::ConflictTake { file, side, delete_orig } => {
                let res = ops::conflict_take(&wd()?, &file, &side)?;
                if delete_orig {
                    ops::delete_orig_files(&repo, Some(&file));
                }
                Ok(res)
            }
            Self::StashSave { message, untracked } => ops::stash_save(&wd()?, &message, untracked),
            Self::StashApply { index } => ops::stash_op(&wd()?, "apply", index as usize),
            Self::StashPop { index } => ops::stash_op(&wd()?, "pop", index as usize),
            Self::StashDrop { index } => ops::stash_op(&wd()?, "drop", index as usize),
            Self::StashBranch { name, index } => ops::stash_branch(&wd()?, &name, index as usize),
            Self::TagCreate { name, target, message } => ops::tag_create(&wd()?, &name, &target, message.as_deref()),
            Self::TagDelete { name } => cli_out(&["tag", "-d", &name]),
            Self::TagDeleteRemote { name, remote } => ops::tag_delete_remote(&wd()?, &name, &remote),
            Self::TagDeleteRemotes { name, remotes } => ops::tag_delete_remotes(&wd()?, &name, &remotes),
            Self::TagPush { remote, name } => cli_out(&["push", &remote, &format!("refs/tags/{}", name)]),
            Self::Fetch { remote, prune } => ops::fetch(&wd()?, remote.as_deref(), prune),
            Self::Pull { mode } => ops::pull(&repo, &mode),
            Self::Push { force, skip_lease } => ops::push(&repo, force, skip_lease),
            Self::RemoteAdd { name, url } => cli_out(&["remote", "add", &name, &url]),
            Self::RemoteSetUrl { name, url } => ops::remote_set_url(&wd()?, &name, &url),
            Self::RemoteRemove { name } => cli_out(&["remote", "remove", &name]),
            Self::WorktreeAdd { dest, target, new_branch, detach, no_track } => {
                worktree::add(&repo, &dest, target.as_deref(), new_branch.as_deref(), detach, no_track)
            }
            Self::WorktreeLock { target, reason } => worktree::lock(&repo, &target, reason.as_deref()),
            Self::WorktreeUnlock { target } => worktree::unlock(&repo, &target),
            Self::WorktreePrune { dry_run } => worktree::prune(&repo, dry_run),
            Self::WorktreeRemove { target, force, delete_branch } => worktree::remove(&repo, &target, force, delete_branch),
            Self::RefSet { name, target } => cli_out(&["update-ref", &name, &target]),
            Self::StashStore { message, target } => cli_out(&["stash", "store", "-m", &message, &target]),
            Self::RebaseInteractive { base, steps } => rebase::run(&repo, base.as_deref(), &steps),
            Self::ConflictSave { file, content, stage, delete_orig } => {
                let res = conflict::save(&repo, &file, &content, stage)?;
                if delete_orig {
                    ops::delete_orig_files(&repo, Some(&file));
                }
                Ok(res)
            }
            Self::SubmoduleUpdate { sub } => extras::submodule_update(&wd()?, sub.as_deref()),
            Self::SubmoduleSync => cli_out(&["submodule", "sync", "--recursive"]),
            Self::SubmoduleAdd { url, sub } => cli_out(&["submodule", "add", "--", &url, &sub]),
            Self::LfsTrack { pattern } => extras::lfs(&wd()?, &["track", &pattern]),
            Self::LfsUntrack { pattern } => extras::lfs(&wd()?, &["untrack", &pattern]),
            Self::LfsPull => extras::lfs(&wd()?, &["pull"]),
            Self::LfsFetch => extras::lfs(&wd()?, &["fetch", "--all"]),
            Self::LfsPrune => extras::lfs(&wd()?, &["prune"]),
            Self::LfsInstall => extras::lfs(&wd()?, &["install", "--local"]),
            Self::PrCreate { title, body, base, draft } => forge::create(&repo, &title, &body, &base, draft),
            Self::PrCheckout { number } => forge::checkout(&repo, number),
            Self::UpstreamSync { remote, hard, stash } => crate::upstream::sync(&repo, &remote, hard, stash),
        }
    }
}
