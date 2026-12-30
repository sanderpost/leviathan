//! Velopack updates for the Windows and Linux desktop clients.
use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
use velopack::{sources::AutoSource, UpdateCheck, UpdateInfo, UpdateManager, VelopackApp};

const REPO: &str = "https://github.com/sanderpost/leviathan";
const PUBLIC_KEY: &str = include_str!("../../packaging/update-signing.pub");

pub fn start() {
    VelopackApp::build().run();
}

pub fn current_version() -> String {
    manager().ok().map(|m| m.get_current_version().to_string()).unwrap_or_else(|| env!("CARGO_PKG_VERSION").into())
}

pub struct Available {
    pub version: String,
    pub notes: String,
    info: UpdateInfo,
}

pub fn check() -> Result<Option<Available>, String> {
    verify_feed_signature()?;
    let manager = manager()?;
    match manager.check_for_updates().map_err(|e| e.to_string())? {
        UpdateCheck::UpdateAvailable(info) => {
            let asset = &info.TargetFullRelease;
            let notes = if asset.NotesMarkdown.trim().is_empty() {
                "No release notes were published for this version.".into()
            } else {
                asset.NotesMarkdown.clone()
            };
            Ok(Some(Available { version: asset.Version.clone(), notes, info: *info }))
        }
        UpdateCheck::NoUpdateAvailable | UpdateCheck::RemoteIsEmpty => Ok(None),
    }
}

pub fn download_and_restart(available: &Available) -> Result<(), String> {
    let manager = manager()?;
    manager.download_updates(&available.info, None).map_err(|e| e.to_string())?;
    manager.apply_updates_and_restart(&available.info).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn due_for_check(last: u64) -> bool {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    now.saturating_sub(last) >= 24 * 60 * 60
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn manager() -> Result<UpdateManager, String> {
    let source = if let Ok(feed) = std::env::var("LEVIATHAN_UPDATE_FEED") {
        AutoSource::new(&feed)
    } else {
        AutoSource::new(REPO)
    };
    UpdateManager::new(source, None, None).map_err(|e| e.to_string())
}

fn verify_feed_signature() -> Result<(), String> {
    let key = PUBLIC_KEY.trim();
    if key.is_empty() || key.starts_with('#') {
        return Ok(());
    }
    let feed = feed_path()?;
    let sig = feed.with_extension("json.sig");
    if !sig.is_file() {
        return Err(format!("Update feed signature is missing: {}", sig.display()));
    }
    let status = std::process::Command::new("minisign")
        .args(["-V", "-P", key, "-m"])
        .arg(&feed)
        .arg("-x")
        .arg(&sig)
        .status()
        .map_err(|e| format!("Could not run minisign to verify the update feed: {e}"))?;
    if status.success() { Ok(()) } else { Err("Update feed signature is not valid.".into()) }
}

fn feed_path() -> Result<PathBuf, String> {
    let channel = if cfg!(windows) { "win" } else { "linux" };
    if let Ok(feed) = std::env::var("LEVIATHAN_UPDATE_FEED") {
        let dir = PathBuf::from(feed);
        let path = dir.join(format!("releases.{channel}.json"));
        if path.is_file() { return Ok(path); }
        return Err(format!("No releases.{channel}.json in {}", dir.display()));
    }
    let dir = std::env::temp_dir().join("leviathan-update-feed");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("releases.{channel}.json");
    let url = format!("https://github.com/sanderpost/leviathan/releases/latest/download/{name}");
    let body = ureq::get(&url).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let path = dir.join(&name);
    fs::write(&path, body).map_err(|e| e.to_string())?;
    let sig_url = format!("{url}.sig");
    if let Ok(resp) = ureq::get(&sig_url).call() {
        let sig = resp.into_string().map_err(|e| e.to_string())?;
        fs::write(path.with_extension("json.sig"), sig).map_err(|e| e.to_string())?;
    }
    Ok(path)
}
