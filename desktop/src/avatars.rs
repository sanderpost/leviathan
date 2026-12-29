//! Author avatars from GitHub (noreply addresses) or Gravatar, cached on disk.
use md5::{Digest, Md5};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{LazyLock, Mutex},
    time::Duration,
};

#[derive(Default)]
struct Store {
    paths: HashMap<String, PathBuf>,
    missing: HashSet<String>,
    pending: HashSet<String>,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::default()));

fn cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("Leviathan").join("avatars"))
}

fn key(email: &str) -> String {
    email.trim().to_lowercase()
}

pub fn url_for(email: &str) -> Option<String> {
    let email = key(email);
    if email.is_empty() { return None; }
    if let Some(local) = email.strip_suffix("@users.noreply.github.com") {
        let parts: Vec<_> = local.split('+').collect();
        if parts.len() == 2 && parts[0].chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("https://avatars.githubusercontent.com/u/{}?s=64", parts[0]));
        }
        return Some(format!("https://github.com/{local}.png?size=64"));
    }
    let hash = Md5::digest(email.as_bytes());
    Some(format!("https://www.gravatar.com/avatar/{hash:x}?s=64&d=404"))
}

fn cache_path(email: &str) -> Option<PathBuf> {
    let dir = cache_dir()?;
    let hash = Md5::digest(key(email).as_bytes());
    Some(dir.join(format!("{hash:x}")))
}

/// Return a cached avatar path if one is already on disk. Callers should
/// request a fetch when this returns `None` and avatars are enabled.
pub fn cached(email: &str) -> Option<PathBuf> {
    let key = key(email);
    if key.is_empty() { return None; }
    {
        let store = STORE.lock().unwrap();
        if let Some(path) = store.paths.get(&key) { return Some(path.clone()); }
        if store.missing.contains(&key) { return None; }
    }
    let path = cache_path(&key)?;
    if path.is_file() {
        STORE.lock().unwrap().paths.insert(key, path.clone());
        return Some(path);
    }
    None
}

pub fn take_pending(email: &str) -> bool {
    let key = key(email);
    if key.is_empty() { return false; }
    let mut store = STORE.lock().unwrap();
    if store.paths.contains_key(&key) || store.missing.contains(&key) || store.pending.contains(&key) {
        return false;
    }
    store.pending.insert(key);
    true
}

pub fn store_result(email: &str, bytes: Option<Vec<u8>>) {
    let key = key(email);
    let mut store = STORE.lock().unwrap();
    store.pending.remove(&key);
    let Some(bytes) = bytes.filter(|b| !b.is_empty()) else {
        store.missing.insert(key);
        return;
    };
    let Some(path) = cache_path(&key) else {
        store.missing.insert(key);
        return;
    };
    if let Some(dir) = path.parent() { let _ = fs::create_dir_all(dir); }
    if fs::write(&path, bytes).is_ok() {
        store.paths.insert(key, path);
    } else {
        store.missing.insert(key);
    }
}

pub fn fetch(email: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let url = url_for(email)?;
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build();
    let response = agent.get(&url).call().ok()?;
    if response.status() != 200 { return None; }
    let mut bytes = Vec::new();
    response.into_reader().take(512 * 1024).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

pub fn reset() {
    *STORE.lock().unwrap() = Store::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_noreply_uses_user_id_or_login() {
        assert_eq!(
            url_for("12345+octocat@users.noreply.github.com").as_deref(),
            Some("https://avatars.githubusercontent.com/u/12345?s=64")
        );
        assert_eq!(
            url_for("octocat@users.noreply.github.com").as_deref(),
            Some("https://github.com/octocat.png?size=64")
        );
    }

    #[test]
    fn gravatar_hashes_normalized_email() {
        let url = url_for(" Test@Example.ORG ").unwrap();
        assert!(url.starts_with("https://www.gravatar.com/avatar/"));
        assert!(url.ends_with("?s=64&d=404"));
        assert_eq!(url, url_for("test@example.org").unwrap());
    }
}
