//! Interactive rebase driven by a prepared todo list (no editor round-trips).
use crate::bail;
use crate::cli::{git_env, git_path, shell_quote};
use crate::error::Result;
use crate::ops::OpOutput;
use git2::{Oid, Repository, Sort};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct RebaseCommit {
    pub id: String,
    pub short_id: String,
    pub summary: String,
    pub message: String,
    pub author: String,
    pub time: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct RebasePlan {
    pub commits: Vec<RebaseCommit>,
}

/// Commits that an interactive rebase onto `base` would replay, oldest first.
/// `base == None` means rebase from the root commit.
pub fn plan(repo: &Repository, base: Option<&str>) -> Result<RebasePlan> {
    let mut walk = repo.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::REVERSE)?;
    walk.push_head()?;
    if let Some(b) = base {
        walk.hide(repo.revparse_single(b)?.peel_to_commit()?.id())?;
    }
    let mut commits = Vec::new();
    for oid in walk {
        let c = repo.find_commit(oid?)?;
        if c.parent_count() > 1 {
            bail!("the range contains merge commits ({}); interactive rebase of merges isn't supported", &c.id().to_string()[..7]);
        }
        let id = c.id().to_string();
        commits.push(RebaseCommit {
            short_id: id[..7].to_string(),
            id,
            summary: c.summary().unwrap_or("").to_string(),
            message: c.message().unwrap_or("").trim_end().to_string(),
            author: c.author().name().unwrap_or("").to_string(),
            time: c.time().seconds(),
        });
        if commits.len() > 500 {
            bail!("more than 500 commits to rebase; pick a more recent base");
        }
    }
    if commits.is_empty() {
        bail!("nothing to rebase: HEAD has no commits after the chosen base");
    }
    Ok(RebasePlan { commits })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Step {
    pub action: String,
    pub id: String,
    pub message: Option<String>,
}

// Git (including Git for Windows) appends the destination as a shell argument.
// Use shell builtins so an external `cp` is not required on PATH.
fn sequence_editor(todo_path: &Path) -> String {
    format!(
        r#"edit_todo() {{ while IFS= read -r line; do printf '%s\n' "$line" || return 1; done < {} > "$1"; }}; edit_todo"#,
        shell_quote(&git_path(todo_path))
    )
}

pub fn run(repo: &Repository, base: Option<&str>, steps: &[Step]) -> Result<OpOutput> {
    let wd = crate::ops::workdir(repo)?;
    if steps.iter().all(|s| s.action == "drop") {
        bail!("all commits are dropped; use reset instead");
    }
    if let Some(first) = steps.iter().find(|s| s.action != "drop") {
        if first.action == "squash" || first.action == "fixup" {
            bail!("the oldest kept commit can't be squashed: there is nothing before it to squash into");
        }
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("leviathan-rebase-{nanos}"));
    fs::create_dir_all(&dir)?;

    let mut todo = String::new();
    for (i, s) in steps.iter().enumerate() {
        Oid::from_str(&s.id)?;
        let action = match s.action.as_str() {
            "pick" | "reword" | "squash" | "fixup" | "drop" | "edit" => s.action.as_str(),
            other => bail!("unknown rebase action '{other}'"),
        };
        // reword is a pick followed by an amend with the new message.
        let verb = if action == "reword" { "pick" } else { action };
        todo.push_str(&format!("{verb} {}\n", s.id));
        if let Some(msg) = s.message.as_ref().filter(|m| !m.trim().is_empty()) {
            if matches!(action, "reword" | "squash" | "fixup") {
                let file = dir.join(format!("msg-{i}"));
                fs::write(&file, msg)?;
                todo.push_str(&format!(
                    "exec git commit --amend --allow-empty --no-verify --cleanup=strip -F {}\n",
                    shell_quote(&git_path(&file))
                ));
            }
        }
    }
    let todo_path = dir.join("git-rebase-todo");
    fs::write(&todo_path, &todo)?;
    let editor = sequence_editor(&todo_path);

    let mut args = vec!["rebase", "-i", "--autostash"];
    match base {
        Some(b) => args.push(b),
        None => args.push("--root"),
    }
    let out = git_env(&wd, &args, &[("GIT_SEQUENCE_EDITOR", editor.as_str())])?;
    Ok(crate::ops::out(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_editor_preserves_quoted_paths_and_todo() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("user's todo");
        let dest = dir.path().join("todo destination");
        let todo = "pick 1234567\nexec git commit -F 'a $file'\n";
        fs::write(&src, todo).unwrap();
        // Exercise Git's own shell and argument passing without starting a rebase.
        let alias = format!("alias.edit-todo=!{}", sequence_editor(&src));
        crate::cli::git(dir.path(), &["-c", &alias, "edit-todo", &git_path(&dest)]).unwrap();
        assert_eq!(fs::read_to_string(dest).unwrap(), todo);
    }
}
