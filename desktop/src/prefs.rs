//! Desktop preferences persisted next to the recent-repo list.
use crate::theme::{set_accent, set_theme, Accent, ThemeKind};
use std::{fs, path::PathBuf, sync::Mutex};

#[derive(Clone, Debug)]
pub struct Prefs {
    pub theme: ThemeKind,
    pub accent: Accent,
    pub avatars: bool,
    pub highlight: bool,
    pub auto_fetch_minutes: u32,
    pub compact: bool,
    pub auto_prune: bool,
    pub auto_update_submodules: bool,
    pub default_branch_name: String,
    pub delete_orig: bool,
    pub show_all_commits: bool,
    pub initial_commits: usize,
    pub lazy_load: bool,
    pub remember_tabs: bool,
    pub auto_updates: bool,
    pub last_update_check: u64,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark, accent: Accent::Lavender, avatars: true, highlight: true,
            auto_fetch_minutes: 1, compact: false, auto_prune: true, auto_update_submodules: true,
            default_branch_name: String::new(), delete_orig: false, show_all_commits: false,
            initial_commits: 2000, lazy_load: true, remember_tabs: true,
            auto_updates: true, last_update_check: 0,
        }
    }
}

static PREFS: Mutex<Prefs> = Mutex::new(Prefs {
    theme: ThemeKind::Dark, accent: Accent::Lavender, avatars: true, highlight: true,
    auto_fetch_minutes: 1, compact: false, auto_prune: true, auto_update_submodules: true,
    default_branch_name: String::new(), delete_orig: false, show_all_commits: false,
    initial_commits: 2000, lazy_load: true, remember_tabs: true,
    auto_updates: true, last_update_check: 0,
});

fn dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Leviathan").join("desktop"))
}

fn path() -> Option<PathBuf> {
    dir().map(|d| d.join("prefs"))
}

fn flag(value: &str, default: bool) -> bool {
    match value.trim() {
        "1" | "true" => true,
        "0" | "false" => false,
        _ => default,
    }
}

pub fn load() -> Prefs {
    let mut prefs = Prefs::default();
    if let Some(text) = path().and_then(|p| fs::read_to_string(p).ok()) {
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k.trim() {
                "theme" => prefs.theme = ThemeKind::parse(v.trim()),
                "accent" => prefs.accent = Accent::parse(v.trim()),
                "avatars" => prefs.avatars = v.trim() != "0",
                "highlight" => prefs.highlight = v.trim() != "0",
                "auto_fetch" => prefs.auto_fetch_minutes = v.trim().parse().unwrap_or(1).min(60),
                "compact" => prefs.compact = v.trim() == "1",
                "auto_prune" => prefs.auto_prune = flag(v, true),
                "auto_update_submodules" => prefs.auto_update_submodules = flag(v, true),
                "default_branch" => prefs.default_branch_name = v.trim().to_string(),
                "delete_orig" => prefs.delete_orig = flag(v, false),
                "show_all_commits" => prefs.show_all_commits = flag(v, false),
                "initial_commits" => prefs.initial_commits = v.trim().parse().unwrap_or(2000).max(500),
                "lazy_load" => prefs.lazy_load = flag(v, true),
                "remember_tabs" => prefs.remember_tabs = flag(v, true),
                "auto_updates" => prefs.auto_updates = v.trim() != "0",
                "last_update_check" => prefs.last_update_check = v.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    apply(&prefs);
    *PREFS.lock().unwrap() = prefs.clone();
    prefs
}

fn apply(prefs: &Prefs) {
    set_theme(prefs.theme.resolved());
    set_accent(prefs.accent);
}

pub fn get() -> Prefs {
    PREFS.lock().unwrap().clone()
}

pub fn prune() -> bool { get().auto_prune }
pub fn delete_orig() -> bool { get().delete_orig }

pub fn graph_limit(current: usize) -> usize {
    let prefs = get();
    if prefs.show_all_commits { 0 } else { current.max(prefs.initial_commits) }
}

pub fn update(f: impl FnOnce(&mut Prefs)) {
    let mut prefs = PREFS.lock().unwrap();
    f(&mut prefs);
    prefs.auto_fetch_minutes = prefs.auto_fetch_minutes.min(60);
    prefs.initial_commits = prefs.initial_commits.max(500);
    apply(&prefs);
    if let Some(dir) = dir() {
        let _ = fs::create_dir_all(&dir);
        let body = format!(
            "theme={}\naccent={}\navatars={}\nhighlight={}\nauto_fetch={}\ncompact={}\nauto_prune={}\nauto_update_submodules={}\ndefault_branch={}\ndelete_orig={}\nshow_all_commits={}\ninitial_commits={}\nlazy_load={}\nremember_tabs={}\nauto_updates={}\nlast_update_check={}\n",
            prefs.theme.id(),
            prefs.accent.id(),
            prefs.avatars as u8,
            prefs.highlight as u8,
            prefs.auto_fetch_minutes,
            prefs.compact as u8,
            prefs.auto_prune as u8,
            prefs.auto_update_submodules as u8,
            prefs.default_branch_name,
            prefs.delete_orig as u8,
            prefs.show_all_commits as u8,
            prefs.initial_commits,
            prefs.lazy_load as u8,
            prefs.remember_tabs as u8,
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
        assert!(p.avatars && p.highlight && p.auto_prune && p.auto_update_submodules && p.lazy_load && p.remember_tabs && p.auto_updates);
        assert_eq!(p.theme, ThemeKind::Dark);
        assert_eq!(p.auto_fetch_minutes, 1);
        assert_eq!(p.initial_commits, 2000);
        assert!(!p.delete_orig && !p.show_all_commits);
        assert_eq!(p.last_update_check, 0);
    }

    #[test]
    fn graph_limit_honours_show_all_and_minimum() {
        let mut prefs = Prefs::default();
        prefs.show_all_commits = true;
        *PREFS.lock().unwrap() = prefs.clone();
        assert_eq!(graph_limit(2000), 0);
        prefs.show_all_commits = false;
        prefs.initial_commits = 500;
        *PREFS.lock().unwrap() = prefs;
        assert_eq!(graph_limit(200), 500);
        *PREFS.lock().unwrap() = Prefs::default();
    }
}
