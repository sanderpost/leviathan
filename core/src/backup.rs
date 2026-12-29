//! Copies of working-tree files taken before destructive actions (discard), so
//! that they can be undone. Stored in the user's application data directory.
use crate::error::{Error, Result};
use git2::Repository;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn root() -> PathBuf {
    backup_root(|key| std::env::var_os(key).filter(|p| !p.is_empty()).map(PathBuf::from))
}

fn backup_root(get: impl Fn(&str) -> Option<PathBuf>) -> PathBuf {
    if let Some(dir) = get("LEVIATHAN_BACKUP_DIR") {
        return dir;
    }
    #[cfg(target_os = "macos")]
    let data = get("HOME").map(|home| home.join("Library/Application Support/Leviathan"));
    #[cfg(windows)]
    let data = get("LOCALAPPDATA").or_else(|| get("APPDATA"))
        .or_else(|| get("USERPROFILE").map(|home| home.join("AppData/Local")))
        .map(|dir| dir.join("Leviathan"));
    #[cfg(not(any(target_os = "macos", windows)))]
    let data = get("XDG_DATA_HOME").filter(|dir| dir.is_absolute())
        .or_else(|| get("HOME").map(|home| home.join(".local/share")))
        .map(|dir| dir.join("leviathan"));
    data.unwrap_or_else(|| std::env::temp_dir().join("Leviathan")).join("backups")
}

fn copy_recursive(src: &Path, dst: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(src)?;
    if meta.is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_recursive(&e.path(), &dst.join(e.file_name()))?;
        }
    } else {
        if let Some(p) = dst.parent() {
            fs::create_dir_all(p)?;
        }
        fs::copy(src, dst)?;
    }
    Ok(())
}

/// Saves the current working-tree versions of `files`; returns the backup id.
pub fn save(repo: &Repository, files: &[String]) -> Result<String> {
    let wd = repo.workdir().ok_or_else(|| Error::msg("bare repository"))?;
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("{nanos}-{}", std::process::id());
    let dir = root().join(&id);
    fs::create_dir_all(dir.join("files"))?;
    let mut manifest = String::new();
    for f in files {
        let src = wd.join(f);
        if fs::symlink_metadata(&src).is_ok() {
            copy_recursive(&src, &dir.join("files").join(f))?;
            manifest.push_str(f);
            manifest.push('\n');
        }
    }
    fs::write(dir.join("manifest"), manifest)?;
    fs::write(dir.join("workdir"), wd.to_string_lossy().as_bytes())?;
    prune_old();
    Ok(id)
}

pub fn restore(repo: &Repository, id: &str) -> Result<()> {
    if id.is_empty() || id.bytes().any(|b| !b.is_ascii_digit() && b != b'-') {
        return Err(Error::msg("invalid backup id"));
    }
    let wd = repo.workdir().ok_or_else(|| Error::msg("bare repository"))?;
    let dir = root().join(id);
    let manifest = fs::read_to_string(dir.join("manifest")).map_err(|_| Error::msg("backup no longer exists"))?;
    for f in manifest.lines().filter(|l| !l.is_empty()) {
        copy_recursive(&dir.join("files").join(f), &wd.join(f))?;
    }
    Ok(())
}

/// Keeps backups for a week.
fn prune_old() {
    let Ok(entries) = fs::read_dir(root()) else { return };
    let week = std::time::Duration::from_secs(7 * 24 * 3600);
    for e in entries.flatten() {
        if let Ok(age) = e.metadata().and_then(|m| m.modified()).map(|m| m.elapsed().unwrap_or_default()) {
            if age > week {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_directory_uses_override_then_platform_data() {
        let custom = backup_root(|key| (key == "LEVIATHAN_BACKUP_DIR").then(|| PathBuf::from("override")));
        assert_eq!(custom, Path::new("override"));
        let data = backup_root(|key| match key {
            "HOME" => Some("/home/user".into()),
            "XDG_DATA_HOME" => Some("/data".into()),
            "LOCALAPPDATA" => Some(r"C:\Data".into()),
            _ => None,
        });
        #[cfg(target_os = "macos")]
        assert_eq!(data, Path::new("/home/user/Library/Application Support/Leviathan/backups"));
        #[cfg(windows)]
        assert_eq!(data, Path::new(r"C:\Data\Leviathan\backups"));
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            assert_eq!(data, Path::new("/data/leviathan/backups"));
            let fallback = backup_root(|key| (key == "HOME").then(|| PathBuf::from("/home/user")));
            assert_eq!(fallback, Path::new("/home/user/.local/share/leviathan/backups"));
        }
    }
}
