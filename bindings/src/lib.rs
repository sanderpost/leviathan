//! Swift adapter. The desktop client depends only on leviathan-core.
use leviathan_core as engine;
use engine::{conflict, diff, extras, forge, graph, graph_layout, insight, ops, rebase, reflog, refs, status, upstream, worktree};
use std::sync::{Arc, Mutex};

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum GitError {
    #[error("{message}")]
    Failed { message: String },
}

impl From<engine::error::Error> for GitError {
    fn from(e: engine::error::Error) -> Self {
        Self::Failed { message: e.0 }
    }
}

mod records;
use records::*;

#[uniffi::export]
fn read_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[derive(uniffi::Enum)]
pub enum GraphHeaderMode {
    Label,
    Icon,
}

impl From<graph_layout::HeaderMode> for GraphHeaderMode {
    fn from(mode: graph_layout::HeaderMode) -> Self {
        match mode {
            graph_layout::HeaderMode::Label => Self::Label,
            graph_layout::HeaderMode::Icon => Self::Icon,
        }
    }
}

#[derive(uniffi::Record)]
pub struct GraphColumnCollapseInput {
    pub available: f32,
    pub gear: f32,
    pub refs: f32,
    pub graph: f32,
    pub author: f32,
    pub message: f32,
    pub date: f32,
    pub sha: f32,
    pub show_refs: bool,
    pub show_graph: bool,
    pub show_author: bool,
    pub show_date: bool,
    pub show_sha: bool,
}

#[derive(uniffi::Record)]
pub struct GraphColumnCollapse {
    pub refs: f32,
    pub graph: f32,
    pub author: f32,
    pub message: f32,
    pub date: f32,
    pub sha: f32,
    pub date_compact: bool,
    pub author_header: GraphHeaderMode,
    pub message_header: GraphHeaderMode,
    pub date_header: GraphHeaderMode,
}

#[uniffi::export]
fn collapse_graph_columns(input: GraphColumnCollapseInput) -> GraphColumnCollapse {
    let out = graph_layout::collapse_graph_columns(graph_layout::GraphColumnCollapseInput {
        available: input.available,
        gear: input.gear,
        refs: input.refs,
        graph: input.graph,
        author: input.author,
        message: input.message,
        date: input.date,
        sha: input.sha,
        show_refs: input.show_refs,
        show_graph: input.show_graph,
        show_author: input.show_author,
        show_date: input.show_date,
        show_sha: input.show_sha,
    });
    GraphColumnCollapse {
        refs: out.refs,
        graph: out.graph,
        author: out.author,
        message: out.message,
        date: out.date,
        sha: out.sha,
        date_compact: out.date_compact,
        author_header: out.author_header.into(),
        message_header: out.message_header.into(),
        date_header: out.date_header.into(),
    }
}

#[uniffi::export]
fn read_repo_open(path: String) -> Result<RepoInfo, GitError> {
    Ok(ops::open_repo(&path)?.into())
}

#[uniffi::export]
fn read_repo_init(path: String, default_branch: Option<String>) -> Result<RepoInfo, GitError> {
    Ok(ops::init_repo(&path, default_branch.as_deref())?.into())
}

#[uniffi::export]
fn read_repo_clone(url: String, dest: String) -> Result<RepoInfo, GitError> {
    Ok(ops::clone(&url, &dest)?.into())
}

#[uniffi::export]
fn read_graph(path: String, limit: u64, include_refs: Vec<String>, exclude_refs: Vec<String>, pin_ref: Option<String>) -> Result<GraphResult, GitError> {
    Ok(graph::graph(&mut engine::open(&path)?, limit as usize, &include_refs, &exclude_refs, pin_ref.as_deref())?.into())
}

#[uniffi::export]
fn read_status(path: String) -> Result<StatusInfo, GitError> {
    Ok(status::status(&engine::open(&path)?)?.into())
}

#[uniffi::export]
fn read_refs(path: String) -> Result<RefsInfo, GitError> {
    Ok(refs::refs(&mut engine::open(&path)?)?.into())
}

#[uniffi::export]
fn read_upstream_sync(path: String, remote: String) -> Result<UpstreamSyncPlan, GitError> {
    Ok(upstream::plan(&engine::open(&path)?, &remote)?.into())
}

#[uniffi::export]
fn read_reflog(path: String, ref_name: String, limit: u64) -> Result<ReflogResult, GitError> {
    Ok(reflog::entries(&engine::open(&path)?, &ref_name, limit as usize)?.into())
}

#[uniffi::export]
fn read_reflog_files(path: String, id: String) -> Result<Vec<String>, GitError> {
    Ok(reflog::files(&engine::open(&path)?, &id)?)
}

#[uniffi::export]
fn read_commit_detail(path: String, id: String) -> Result<CommitDetail, GitError> {
    Ok(diff::commit_detail(&engine::open(&path)?, &id)?.into())
}

#[uniffi::export]
fn read_diff_commit(path: String, id: String, file: String, highlight: bool, ignore_whitespace: bool, full_file: bool) -> Result<FileDiff, GitError> {
    Ok(diff::commit_file_diff(&engine::open(&path)?, &id, &file, highlight, ignore_whitespace, full_file)?.into())
}

#[uniffi::export]
fn read_diff_workdir(path: String, file: String, staged: bool, highlight: bool, ignore_whitespace: bool, full_file: bool) -> Result<FileDiff, GitError> {
    Ok(diff::workdir_diff(&engine::open(&path)?, &file, staged, highlight, ignore_whitespace, full_file)?.into())
}

#[uniffi::export]
fn read_compare(path: String, from: String, to: String, ignore_whitespace: bool) -> Result<CompareResult, GitError> {
    Ok(diff::compare(&engine::open(&path)?, &from, &to, ignore_whitespace)?.into())
}

#[uniffi::export]
fn read_diff_compare(path: String, from: String, to: String, file: String, highlight: bool, ignore_whitespace: bool, full_file: bool) -> Result<FileDiff, GitError> {
    Ok(diff::compare_file_diff(&engine::open(&path)?, &from, &to, &file, highlight, ignore_whitespace, full_file)?.into())
}

#[uniffi::export]
fn read_tag_remotes(path: String, name: String) -> Result<TagRemotesResult, GitError> {
    Ok(ops::tag_remotes(&engine::open(&path)?, &name)?.into())
}

#[uniffi::export]
fn read_worktree_list(path: String) -> Result<WorktreeList, GitError> {
    Ok(worktree::list(&engine::open(&path)?)?.into())
}

#[uniffi::export]
fn read_blame(path: String, file: String, highlight: bool) -> Result<BlameResult, GitError> {
    Ok(insight::blame(&engine::open(&path)?, &file, highlight)?.into())
}

#[uniffi::export]
fn read_rebase_plan(path: String, base: Option<String>) -> Result<RebasePlan, GitError> {
    Ok(rebase::plan(&engine::open(&path)?, base.as_deref())?.into())
}

#[uniffi::export]
fn read_conflict_get(path: String, file: String) -> Result<ConflictFile, GitError> {
    Ok(conflict::get(&engine::open(&path)?, &file)?.into())
}

#[uniffi::export]
fn read_submodules(path: String) -> Result<SubmoduleList, GitError> {
    Ok(extras::submodules(&engine::open(&path)?)?.into())
}

#[uniffi::export]
fn read_lfs_info(path: String) -> Result<LfsInfo, GitError> {
    Ok(extras::lfs_info(&ops::workdir(&engine::open(&path)?)?)?.into())
}

#[uniffi::export]
fn read_forge_status(path: String) -> Result<ForgeStatus, GitError> {
    Ok(forge::status(&engine::open(&path)?)?.into())
}

#[uniffi::export]
fn read_pr_list(path: String) -> Result<PullRequestList, GitError> {
    Ok(forge::list(&engine::open(&path)?)?.into())
}

#[uniffi::export]
fn read_pr_default_base(path: String) -> Result<DefaultBase, GitError> {
    Ok(forge::default_base(&engine::open(&path)?)?.into())
}

#[uniffi::export]
fn read_file_history(path: String, file: String, limit: u64) -> Result<HistoryResult, GitError> {
    Ok(insight::file_history(&ops::workdir(&engine::open(&path)?)?, &file, limit as usize)?.into())
}

#[uniffi::export]
fn read_search(path: String, query: String, max_scan: u64) -> Result<SearchResult, GitError> {
    Ok(insight::search(&engine::open(&path)?, &query, max_scan as usize)?.into())
}

#[derive(uniffi::Record)]
pub struct RebaseStep {
    action: String,
    id: String,
    message: Option<String>,
}

macro_rules! into_core {
    (steps, $value:ident) => { $value.into_iter().map(|s| rebase::Step { action: s.action, id: s.id, message: s.message }).collect() };
    ($_field:ident, $value:ident) => { $value };
}

macro_rules! swift_actions {
    ($($variant:ident $({$($field:ident: $ty:ty),*})?,)*) => {
        #[derive(uniffi::Enum)]
        pub enum GitAction { $($variant $({$($field: $ty),*})?,)* }
        impl From<GitAction> for engine::action::Action {
            fn from(action: GitAction) -> Self {
                match action {
                    $(GitAction::$variant $({$($field),*})? => Self::$variant $({$($field: into_core!($field, $field)),*})?,)*
                }
            }
        }
    };
}
engine::repository_actions!(swift_actions);

#[derive(uniffi::Object)]
pub struct GitJournal(Mutex<engine::journal::Journal>);

#[uniffi::export]
impl GitJournal {
    #[uniffi::constructor]
    pub fn new(path: String) -> Arc<Self> {
        Arc::new(Self(Mutex::new(engine::journal::Journal::new(path))))
    }

    pub fn run(&self, action: GitAction, label: String, undo: Vec<GitAction>) -> Result<OpOutput, GitError> {
        Ok(self.0.lock().unwrap().run(action.into(), label, undo.into_iter().map(Into::into).collect())?.into())
    }

    pub fn undo(&self) -> Result<OpOutput, GitError> {
        Ok(self.0.lock().unwrap().undo()?.into())
    }

    pub fn redo(&self) -> Result<OpOutput, GitError> {
        Ok(self.0.lock().unwrap().redo()?.into())
    }

    pub fn undo_label(&self) -> Option<String> {
        self.0.lock().unwrap().undo_label().map(str::to_owned)
    }

    pub fn redo_label(&self) -> Option<String> {
        self.0.lock().unwrap().redo_label().map(str::to_owned)
    }
}
