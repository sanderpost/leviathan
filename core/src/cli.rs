//! Thin wrapper around external tools: the user's `git` binary (network and
//! history-rewriting commands, so credential helpers, SSH agents, hooks and
//! signing behave exactly like in the terminal) plus `gh` / `glab` / `git-lfs`.
use crate::error::{Error, Result};
use std::env;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Honor PATH first, with fallbacks for GUI launches outside a login shell.
pub fn find_tool(name: &str) -> Option<String> {
    env::split_paths(&augmented_path())
        .filter(|d| !d.as_os_str().is_empty())
        .find_map(|d| executable(d.join(name)))
        .and_then(|p| p.into_os_string().into_string().ok())
}

#[cfg(unix)]
fn executable(path: PathBuf) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let meta = path.metadata().ok()?;
    (meta.is_file() && meta.permissions().mode() & 0o111 != 0).then_some(path)
}

#[cfg(windows)]
fn executable(path: PathBuf) -> Option<PathBuf> {
    let extensions = env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    for ext in extensions.split(';').filter(|ext| ext.starts_with('.') && !ext.contains(['/', '\\'])) {
        let mut candidate = path.as_os_str().to_owned();
        if !path.to_string_lossy().to_ascii_lowercase().ends_with(&ext.to_ascii_lowercase()) {
            candidate.push(ext);
        }
        let candidate = PathBuf::from(candidate);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn git_bin() -> String {
    if let Ok(p) = std::env::var("LEVIATHAN_GIT") {
        return p;
    }
    find_tool("git").unwrap_or_else(|| "git".to_string())
}

fn augmented_path() -> OsString {
    let base = env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<_> = env::split_paths(&base).filter(|p| !p.as_os_str().is_empty()).collect();
    #[cfg(unix)]
    {
        if let Some(home) = env::var_os("HOME").filter(|h| !h.is_empty()) {
            dirs.push(PathBuf::from(home).join(".local/bin"));
        }
        #[cfg(target_os = "macos")]
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.extend(["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(PathBuf::from));
    }
    #[cfg(windows)]
    if let Some(root) = env::var_os("ProgramFiles") {
        let root = PathBuf::from(root);
        dirs.extend(["Git/cmd", "GitHub CLI", "glab"].map(|p| root.join(p)));
    }
    env::join_paths(dirs).unwrap_or(base)
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
}

/// Runs a program; non-zero exit becomes an error carrying stderr (or stdout).
pub fn exec(bin: &str, cwd: &Path, args: &[&str], stdin: Option<&str>, envs: &[(&str, &str)]) -> Result<Output> {
    let mut cmd = Command::new(bin);
    cmd.current_dir(cwd)
        .args(args)
        .env("PATH", augmented_path())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", ":")
        .env("GIT_SEQUENCE_EDITOR", ":")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .env("CLICOLOR", "0")
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().map_err(|e| Error::msg(format!("failed to launch {bin}: {e}")))?;
    if let Some(input) = stdin {
        if let Some(mut si) = child.stdin.take() {
            si.write_all(input.as_bytes())?;
        }
    }
    let out = child.wait_with_output()?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if out.status.success() {
        Ok(Output { stdout, stderr })
    } else {
        let msg = [stderr.trim(), stdout.trim()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("\n");
        let name = Path::new(bin).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        Err(Error(if msg.is_empty() { format!("{name} {} failed", args.join(" ")) } else { msg }))
    }
}

fn merged(o: Output) -> String {
    let mut s = o.stdout;
    if !o.stderr.trim().is_empty() {
        if !s.is_empty() && !s.ends_with('\n') {
            s.push('\n');
        }
        s.push_str(&o.stderr);
    }
    s
}

pub fn git(cwd: &Path, args: &[&str]) -> Result<String> {
    run(cwd, args, None)
}

pub fn run(cwd: &Path, args: &[&str], stdin: Option<&str>) -> Result<String> {
    exec(&git_bin(), cwd, args, stdin, &[]).map(merged)
}

pub fn git_env(cwd: &Path, args: &[&str], envs: &[(&str, &str)]) -> Result<String> {
    exec(&git_bin(), cwd, args, None, envs).map(merged)
}

/// stdout only, for commands whose output is parsed.
pub fn git_stdout(cwd: &Path, args: &[&str]) -> Result<String> {
    exec(&git_bin(), cwd, args, None, &[]).map(|o| o.stdout)
}

/// Use Git's slash-separated paths, without Windows canonicalization prefixes.
pub(crate) fn git_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    #[cfg(windows)]
    {
        let s = s.replace('\\', "/");
        if let Some(unc) = s.strip_prefix("//?/UNC/") {
            return format!("//{unc}");
        }
        s.strip_prefix("//?/").unwrap_or(&s).to_string()
    }
    #[cfg(not(windows))]
    s.into_owned()
}

/// Quotes a value for the POSIX shell (used for GIT_SEQUENCE_EDITOR / exec lines).
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn ignores_non_executable_files() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tool");
        std::fs::write(&path, "").unwrap();
        assert!(executable(path.clone()).is_none());
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(executable(path.clone()), Some(path));
    }

    #[cfg(windows)]
    #[test]
    fn resolves_exe_and_normalizes_verbatim_paths() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("some tool");
        std::fs::write(path.with_extension("exe"), "").unwrap();
        assert!(executable(path).unwrap().is_file());
        assert_eq!(git_path(Path::new(r"\\?\C:\a b\c")), "C:/a b/c");
        assert_eq!(git_path(Path::new(r"\\?\UNC\server\share\repo")), "//server/share/repo");
    }
}
