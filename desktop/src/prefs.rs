//! Desktop preferences persisted next to the recent-repo list.
use crate::theme::{set_theme, ThemeKind};
use std::{fs, path::PathBuf, sync::Mutex};

#[derive(Clone, Debug)]
pub struct Prefs {
    pub theme: ThemeKind,
    pub avatars: bool,
    pub highlight: bool,
    pub auto_fetch_minutes: u32,
    pub compact: bool,
    pub auto_updates: bool,
    pub last_update_check: u64,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { theme: ThemeKind::Dark, avatars: true, highlight: true, auto_fetch_minutes: 1, compact: false, auto_updates: true, last_update_check: 0 }
    }
}

static PREFS: Mutex<Prefs> = Mutex::new(Prefs {
    theme: ThemeKind::Dark, avatars: true, highlight: true, auto_fetch_minutes: 1, compact: false, auto_updates: true, last_update_check: 0,
});

fn dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Leviathan").join("desktop"))
}

fn path() -> Option<PathBuf> {
    dir().map(|d| d.join("prefs"))
}

pub fn load() -> Prefs {
    let mut prefs = Prefs::default();
    if let Some(text) = path().and_then(|p| fs::read_to_string(p).ok()) {
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k.trim() {
                "theme" => prefs.theme = ThemeKind::parse(v.trim()),
                "avatars" => prefs.avatars = v.trim() != "0",
                "highlight" => prefs.highlight = v.trim() != "0",
                "auto_fetch" => prefs.auto_fetch_minutes = v.trim().parse().unwrap_or(1).min(60),
                "compact" => prefs.compact = v.trim() == "1",
                "auto_updates" => prefs.auto_updates = v.trim() != "0",
                "last_update_check" => prefs.last_update_check = v.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    set_theme(prefs.theme);
    *PREFS.lock().unwrap() = prefs.clone();
    prefs
}

pub fn get() -> Prefs {
    PREFS.lock().unwrap().clone()
}

pub fn update(f: impl FnOnce(&mut Prefs)) {
    let mut prefs = PREFS.lock().unwrap();
    f(&mut prefs);
    prefs.auto_fetch_minutes = prefs.auto_fetch_minutes.min(60);
    set_theme(prefs.theme);
    if let Some(dir) = dir() {
        let _ = fs::create_dir_all(&dir);
        let body = format!(
            "theme={}\navatars={}\nhighlight={}\nauto_fetch={}\ncompact={}\nauto_updates={}\nlast_update_check={}\n",
            prefs.theme.id(),
            prefs.avatars as u8,
            prefs.highlight as u8,
            prefs.auto_fetch_minutes,
            prefs.compact as u8,
            prefs.auto_updates as u8,
            prefs.last_update_check,
        );
        let _ = fs::write(dir.join("prefs"), body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_prefs_enable_avatars_and_highlight() {
        let p = Prefs::default();
        assert!(p.avatars && p.highlight);
        assert_eq!(p.theme, ThemeKind::Dark);
        assert_eq!(p.auto_fetch_minutes, 1);
    }
}
