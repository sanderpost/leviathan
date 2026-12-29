//! Own the Swift ABI here. Convert platform-sized counters to fixed widths,
//! moving strings and vectors out of the engine rather than serializing to JSON.
use leviathan_core as engine;

trait Lower<T> {
    fn lower(self) -> T;
}

macro_rules! scalar {
    ($($t:ty),*) => { $(
        impl Lower<$t> for $t {
            fn lower(self) -> $t { self }
        }
    )* };
}
scalar!(String, bool, i64);
impl Lower<u64> for usize {
    fn lower(self) -> u64 { self as u64 }
}
impl Lower<u64> for u32 {
    fn lower(self) -> u64 { self.into() }
}
impl<T: Lower<U>, U> Lower<Vec<U>> for Vec<T> {
    fn lower(self) -> Vec<U> { self.into_iter().map(Lower::lower).collect() }
}
impl<T: Lower<U>, U> Lower<Option<U>> for Option<T> {
    fn lower(self) -> Option<U> { self.map(Lower::lower) }
}

macro_rules! record {
    ($module:ident::$name:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        #[derive(uniffi::Record)]
        pub struct $name { $(pub $field: $ty),* }
        impl From<engine::$module::$name> for $name {
            fn from(src: engine::$module::$name) -> Self {
                Self { $($field: src.$field.lower()),* }
            }
        }
        impl Lower<$name> for engine::$module::$name {
            fn lower(self) -> $name { self.into() }
        }
    };
}

record!(graph::GraphResult { rows: Vec<GraphRow>, max_width: u64, has_more: bool });
record!(graph::GraphRow {
    id: String, short_id: String, summary: String, author: String, email: String, time: i64,
    parents: Vec<String>, refs: Vec<RefLabel>, column: u64, color: u64,
    top: Vec<Edge>, bottom: Vec<Edge>, width: u64, stash_index: Option<u64>,
});
record!(graph::Edge { from: u64, to: u64, color: u64, dashed: bool });
record!(graph::RefLabel { name: String, kind: String, is_current: bool, worktree_path: Option<String> });
record!(ops::RepoInfo { path: String, name: String, common_git_dir: Option<String>, is_worktree: Option<bool> });
record!(ops::OpOutput {
    output: String, backup: Option<String>, url: Option<String>, parents: Option<Vec<String>>, path: Option<String>,
    stashed: Option<bool>, reapplied: Option<bool>, stash_error: Option<String>,
});
record!(ops::TagRemotesResult { remotes: Vec<String> });
record!(status::FileEntry { path: String, old_path: Option<String>, status: String });
record!(status::StatusInfo {
    staged: Vec<FileEntry>, unstaged: Vec<FileEntry>, conflicted: Vec<FileEntry>, state: String,
    branch: Option<String>, head_id: Option<String>, upstream: Option<String>, ahead: u64, behind: u64,
    prepared_message: Option<String>, gpg_sign: Option<bool>,
});
record!(refs::BranchInfo {
    name: String, full_name: String, target: String, is_head: bool, upstream: Option<String>,
    ahead: u64, behind: u64, remote: Option<String>, worktree_path: Option<String>,
});
record!(refs::TagInfo { name: String, target: String, oid: String });
record!(refs::StashInfo { index: u64, message: String, target: String });
record!(refs::RemoteInfo { name: String, url: Option<String> });
record!(upstream::LostCommit { id: String, short_id: String, summary: String });
record!(upstream::UpstreamSyncPlan {
    remote: String, local: Option<String>, relation: String, checked_out: bool, dirty: bool, lost: Vec<LostCommit>,
});
record!(refs::RefsInfo {
    local: Vec<BranchInfo>, remote: Vec<BranchInfo>, tags: Vec<TagInfo>, stashes: Vec<StashInfo>,
    remotes: Vec<RemoteInfo>, detached: bool,
});
record!(reflog::ReflogEntry {
    index: u64, target: String, previous: Option<String>, message: String, actor: String,
    timestamp: i64, available: bool, unreachable: bool,
});
record!(reflog::ReflogResult { entries: Vec<ReflogEntry>, total: u64 });
record!(diff::FileStat { path: String, old_path: Option<String>, status: String, additions: u64, deletions: u64 });
record!(diff::CommitDetail {
    id: String, short_id: String, summary: String, message: String, author: String, email: String, time: i64,
    committer: String, committer_email: String, commit_time: i64, parents: Vec<String>, files: Vec<FileStat>,
});
record!(diff::CompareResult {
    from_id: String, from_short_id: String, from_summary: String, to_id: String, to_short_id: String,
    to_summary: String, files: Vec<FileStat>,
});
record!(diff::DiffLine {
    origin: String, old_no: Option<u64>, new_no: Option<u64>, content: String, spans: Option<Vec<SyntaxSpan>>,
});
record!(diff::Hunk { header: String, lines: Vec<DiffLine> });
record!(diff::FileDiff {
    path: String, old_path: Option<String>, status: String, binary: bool, hunks: Vec<Hunk>,
    additions: u64, deletions: u64, truncated: bool,
});

#[derive(uniffi::Record)]
pub struct SyntaxSpan {
    category: u8,
    text: String,
}
impl Lower<SyntaxSpan> for engine::highlight::SyntaxSpan {
    fn lower(self) -> SyntaxSpan { SyntaxSpan { category: self.cat, text: self.text } }
}

record!(insight::BlameHunk {
    id: String, short_id: String, author: String, time: i64, summary: String, start_line: u64, line_count: u64,
});
record!(insight::BlameResult { lines: Vec<String>, hunks: Vec<BlameHunk>, spans: Option<Vec<Vec<SyntaxSpan>>> });
record!(insight::HistoryEntry { id: String, short_id: String, author: String, email: String, time: i64, summary: String });
record!(insight::HistoryResult { entries: Vec<HistoryEntry> });
record!(insight::SearchResult { ids: Vec<String> });
record!(rebase::RebaseCommit { id: String, short_id: String, summary: String, message: String, author: String, time: i64 });
record!(rebase::RebasePlan { commits: Vec<RebaseCommit> });

#[derive(uniffi::Enum)]
pub enum ConflictSegment {
    Common { lines: Vec<String> },
    Conflict { ours: Vec<String>, base: Option<Vec<String>>, theirs: Vec<String>, ours_label: String, theirs_label: String },
}
impl Lower<ConflictSegment> for engine::conflict::Segment {
    fn lower(self) -> ConflictSegment {
        use engine::conflict::Segment;
        match self {
            Segment::Common { lines } => ConflictSegment::Common { lines },
            Segment::Conflict { ours, base, theirs, ours_label, theirs_label } =>
                ConflictSegment::Conflict { ours, base, theirs, ours_label, theirs_label },
        }
    }
}
record!(conflict::ConflictFile {
    segments: Vec<ConflictSegment>, trailing_newline: bool, conflicts: u64,
    ours_commit: Option<String>, ours_branch: Option<String>, theirs_commit: Option<String>, theirs_branch: Option<String>,
});
record!(extras::Submodule {
    name: String, path: String, url: Option<String>, branch: Option<String>, head_id: Option<String>,
    workdir_id: Option<String>, state: String,
});
record!(extras::SubmoduleList { submodules: Vec<Submodule> });
record!(extras::LfsFile { oid: String, downloaded: bool, path: String });
record!(extras::LfsInfo { installed: bool, patterns: Vec<String>, files: Vec<LfsFile> });
record!(forge::ForgeStatus {
    provider: Option<String>, cli: Option<String>, installed: Option<bool>, authenticated: Option<bool>, remote_url: Option<String>,
});
record!(forge::PullRequest {
    number: u64, title: String, author: Option<String>, head: String, base: String, draft: bool,
    url: String, updated_at: Option<String>, review: Option<String>, cross: Option<bool>,
});
record!(forge::PullRequestList { prs: Vec<PullRequest> });
record!(forge::DefaultBase { base: String });
record!(worktree::WorktreeInfo {
    path: String, name: String, head: Option<String>, branch: Option<String>, branch_short: Option<String>,
    detached: bool, bare: bool, is_main: bool, is_current: bool, locked: bool, lock_reason: Option<String>,
    prunable: bool, prunable_reason: Option<String>, main_path: String,
});
record!(worktree::WorktreeList { worktrees: Vec<WorktreeInfo>, common_git_dir: Option<String>, is_linked: bool });
