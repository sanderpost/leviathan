//! Author avatars from GitHub (noreply addresses) or Gravatar, cached on disk.
//! Missing avatars are cached too, and generated placeholders are rejected so
//! the graph can fall back to initials.
use md5::{Digest, Md5};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{LazyLock, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// GitHub serves this same PNG for accounts that never uploaded a photo.
const GITHUB_DEFAULT_MD5: &str = "2785b1bedaed3962692a1850a4c50faa";
const MISSING_TTL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Default)]
struct Store {
    paths: HashMap<String, PathBuf>,
    missing: HashSet<String>,
    pending: HashSet<String>,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::default()));

fn cache_dir() -> Option<PathBuf> {
    // v2 ignores earlier caches that stored Gravatar identicons and bot placeholders.
    dirs::cache_dir().map(|d| d.join("Leviathan").join("avatars").join("v2"))
}

fn key(email: &str) -> String {
    email.trim().to_lowercase()
}

pub fn is_bot(author: &str, email: &str) -> bool {
    let author = author.trim().to_ascii_lowercase();
    let email = key(email);
    let local = email.split('@').next().unwrap_or("");
    author.contains("[bot]")
        || author.ends_with("-bot")
        || author.ends_with(" bot")
        || local.contains("[bot]")
        || local.ends_with("-bot")
        || local.ends_with("[bot]")
}

pub fn url_for(email: &str) -> Option<String> {
    let email = key(email);
    if email.is_empty() || is_bot("", &email) { return None; }
    if let Some(local) = email.strip_suffix("@users.noreply.github.com") {
        let parts: Vec<_> = local.split('+').collect();
        if parts.len() == 2 && parts[0].chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("https://avatars.githubusercontent.com/u/{}?s=128", parts[0]));
        }
        return Some(format!("https://github.com/{local}.png?size=128"));
    }
    let hash = Md5::digest(email.as_bytes());
    // d=404 makes Gravatar return nothing when the address has no real photo,
    // instead of an identicon.
    Some(format!("https://www.gravatar.com/avatar/{hash:x}?s=128&d=404"))
}

fn cache_path(email: &str) -> Option<PathBuf> {
    let dir = cache_dir()?;
    let hash = Md5::digest(key(email).as_bytes());
    Some(dir.join(format!("{hash:x}")))
}

fn missing_path(email: &str) -> Option<PathBuf> {
    Some(cache_path(email)?.with_extension("none"))
}

fn fresh_missing(path: &PathBuf) -> bool {
    let Ok(text) = fs::read_to_string(path) else { return false };
    let Ok(stamp) = text.trim().parse::<u64>() else { return false };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    now.saturating_sub(stamp) < MISSING_TTL.as_secs()
}

fn is_image(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"GIF8")
        || bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")
}

fn is_placeholder(bytes: &[u8]) -> bool {
    let hash = Md5::digest(bytes);
    format!("{hash:x}") == GITHUB_DEFAULT_MD5
}

fn remember_missing(store: &mut Store, key: String) {
    if let Some(path) = missing_path(&key) {
        if let Some(dir) = path.parent() { let _ = fs::create_dir_all(dir); }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = fs::write(path, now.to_string());
    }
    if let Some(path) = cache_path(&key) { let _ = fs::remove_file(path); }
    store.paths.remove(&key);
    store.missing.insert(key);
}

/// Return a cached avatar path if one is already on disk. Callers should
/// request a fetch when this returns `None` and avatars are enabled.
pub fn cached(email: &str) -> Option<PathBuf> {
    let key = key(email);
    if key.is_empty() || is_bot("", &key) { return None; }
    {
        let store = STORE.lock().unwrap();
        if let Some(path) = store.paths.get(&key) { return Some(path.clone()); }
        if store.missing.contains(&key) { return None; }
    }
    if missing_path(&key).is_some_and(|path| fresh_missing(&path)) {
        STORE.lock().unwrap().missing.insert(key);
        return None;
    }
    let path = cache_path(&key)?;
    if path.is_file() {
        let bytes = fs::read(&path).unwrap_or_default();
        if is_image(&bytes) && !is_placeholder(&bytes) {
            STORE.lock().unwrap().paths.insert(key, path.clone());
            return Some(path);
        }
        let _ = fs::remove_file(&path);
    }
    None
}

pub fn take_pending(email: &str) -> bool {
    let key = key(email);
    if key.is_empty() || is_bot("", &key) { return false; }
    if missing_path(&key).is_some_and(|path| fresh_missing(&path)) {
        STORE.lock().unwrap().missing.insert(key);
        return false;
    }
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
    let Some(bytes) = bytes.filter(|b| is_image(b) && !is_placeholder(b)) else {
        remember_missing(&mut store, key);
        return;
    };
    let Some(path) = cache_path(&key) else {
        remember_missing(&mut store, key);
        return;
    };
    if let Some(dir) = path.parent() { let _ = fs::create_dir_all(dir); }
    if fs::write(&path, bytes).is_ok() {
        if let Some(missing) = missing_path(&key) { let _ = fs::remove_file(missing); }
        store.missing.remove(&key);
        store.paths.insert(key, path);
    } else {
        remember_missing(&mut store, key);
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
    if !is_image(&bytes) || is_placeholder(&bytes) { return None; }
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
            Some("https://avatars.githubusercontent.com/u/12345?s=128")
        );
        assert_eq!(
            url_for("octocat@users.noreply.github.com").as_deref(),
            Some("https://github.com/octocat.png?size=128")
        );
    }

    #[test]
    fn gravatar_asks_for_a_missing_avatar_instead_of_a_placeholder() {
        let url = url_for(" Test@Example.ORG ").unwrap();
        assert!(url.starts_with("https://www.gravatar.com/avatar/"));
        assert!(url.ends_with("?s=128&d=404"));
        assert_eq!(url, url_for("test@example.org").unwrap());
    }

    #[test]
    fn bots_do_not_get_a_remote_avatar_url() {
        assert!(is_bot("semantic-release-bot", "semantic-release-bot@users.noreply.github.com"));
        assert!(is_bot("dependabot[bot]", "49699333+dependabot[bot]@users.noreply.github.com"));
        assert!(!is_bot("Octocat", "octocat@users.noreply.github.com"));
        assert!(url_for("semantic-release-bot@users.noreply.github.com").is_none());
    }

    #[test]
    fn placeholders_and_non_images_are_rejected() {
        assert!(!is_image(b"not an image"));
        assert!(is_image(b"\x89PNG\r\n\x1a\nrest"));
        assert!(!is_placeholder(b"\x89PNG\r\n\x1a\nrest"));
    }
}
