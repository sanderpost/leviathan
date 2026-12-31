//! Typed Git engine shared by Swift (via UniFFI) and the Rust desktop client.
pub mod action;
pub mod backup;
pub mod cli;
pub mod conflict;
pub mod diff;
pub mod extras;
pub mod forge;
pub mod highlight;
pub mod rebase;
pub mod error;
pub mod graph;
pub mod graph_layout;
pub mod insight;
pub mod journal;
pub mod ops;
pub mod refs;
pub mod reflog;
pub mod status;
pub mod upstream;
pub mod worktree;

pub fn open(path: &str) -> error::Result<git2::Repository> {
    Ok(git2::Repository::open(path)?)
}
