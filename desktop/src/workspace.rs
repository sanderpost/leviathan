use crate::{prefs, repo::{CheckForUpdates, OpenAbout, OpenSettings, OpenTab, Repo}, theme::{Accent, ThemeKind}, ui::*, update::{self, Available}};
use gpui::{prelude::*, *};
use gpui_component::{input::{Input, InputState}, IconNamed};
use leviathan_core::{error::Result, ops};
use std::{fs, path::PathBuf};

pub struct Workspace {
    tabs: Vec<Entity<Repo>>,
    active: Option<usize>,
    recent: Vec<String>,
    path: Entity<InputState>,
    remote: Entity<InputState>,
    branch: Entity<InputState>,
    focus: FocusHandle,
    opening: bool,
    error: Option<String>,
    settings_open: bool,
    switcher_open: bool,
    about_open: bool,
    update_status: Option<String>,
    update_offer: Option<Available>,
    update_busy: bool,
}

struct DragTab(usize);
impl Render for DragTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        label("Move tab", ACCENT()).px_2().py_1().bg(rgb(PANEL())).rounded_md()
    }
}

fn clone_dest(url: &str, path: &str) -> String {
    let dest = std::path::Path::new(path);
    if dest.is_dir() {
        let name = url.rsplit(['/', ':']).next().unwrap_or("repo");
        let name = name.strip_suffix(".git").unwrap_or(name);
        dest.join(if name.is_empty() { "repo" } else { name }).to_string_lossy().into_owned()
    } else {
        path.to_string()
    }
}

fn settings() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Leviathan").join("desktop"))
}

fn load(file: &str) -> Vec<String> {
    settings().and_then(|d| fs::read_to_string(d.join(file)).ok())
        .unwrap_or_default().lines().map(str::to_owned).collect()
}

pub(crate) enum Open {
    Discover(String),
    Init(String, String),
    Clone(String, String),
}

impl Open {
    pub(crate) fn run(self) -> Result<ops::RepoInfo> {
        match self {
            Self::Discover(path) => ops::open_repo(&path),
            Self::Init(path, branch) => ops::init_repo(&path, Some(&branch)),
            Self::Clone(url, path) => {
                let dest = std::path::absolute(path)?;
                ops::clone(&url, &dest.to_string_lossy())
            }
        }
    }
}

impl Workspace {
    pub fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(w);
        let mut this = Self {
            tabs: vec![], active: None, recent: load("recent"), focus,
            path: input(cx, w, "Local repository or destination folder", "", 1),
            remote: input(cx, w, "HTTPS, SSH or local URL", "", 1),
            branch: input(cx, w, "Initial branch", "main", 1),
            opening: false, error: None, settings_open: false, switcher_open: false,
            about_open: false, update_status: None, update_offer: None, update_busy: false,
        };
        if prefs::get().auto_updates && update::due_for_check(prefs::get().last_update_check) {
            this.check_for_updates(false, w, cx);
        }
        let mut paths = std::env::args().skip(1).filter(|p| !p.starts_with('-')).collect::<Vec<_>>();
        let default_branch = prefs::get().default_branch_name;
        if !default_branch.is_empty() {
            this.branch.update(cx, |s, cx| s.set_value(default_branch, w, cx));
        }
        if paths.is_empty() && prefs::get().remember_tabs { paths = load("tabs"); }
        if !paths.is_empty() {
            this.open(paths.into_iter().map(Open::Discover).collect(), w, cx);
        }
        this.start_automation(w, cx);
        this
    }

    fn start_automation(&self, w: &Window, cx: &mut Context<Self>) {
        if !cfg!(debug_assertions) { return; }
        let Ok(dir) = std::env::var("LEVIATHAN_AUTOMATION") else { return };
        let dir = std::path::PathBuf::from(dir);
        let _ = fs::create_dir_all(&dir);
        cx.spawn_in(w, async move |view, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(60)).await;
                let command_path = dir.join("command");
                let Ok(command) = fs::read_to_string(&command_path) else { continue };
                let _ = fs::remove_file(&command_path);
                let command = command.trim().to_string();
                if command.is_empty() { continue; }
                let result = view.update_in(cx, |this, w, cx| this.automate(&command, w, cx))
                    .unwrap_or_else(|_| "err window closed".into());
                let tmp = dir.join("result.tmp");
                let _ = fs::write(&tmp, result);
                let _ = fs::rename(&tmp, dir.join("result"));
            }
        }).detach();
    }

    fn automate(&mut self, command: &str, w: &mut Window, cx: &mut Context<Self>) -> String {
        let mut parts = command.splitn(2, ' ');
        let verb = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("").trim();
        match verb {
            "tabs" => {
                let names = self.tabs.iter().map(|t| t.read(cx).info.path.clone()).collect::<Vec<_>>().join("|");
                format!("ok tabs={} active={} settings={} about={} switcher={} error={}", names, self.active.unwrap_or(999), self.settings_open as u8, self.about_open as u8, self.switcher_open as u8, self.error.clone().unwrap_or_default())
            }
            "tab-select" => {
                if let Ok(i) = rest.parse::<usize>() { self.select(Some(i), w, cx); }
                format!("ok active={}", self.active.unwrap_or(999))
            }
            "tab-close" => {
                if let Some(i) = self.active { self.close(i, w, cx); }
                format!("ok tabs={}", self.tabs.len())
            }
            "tab-close-others" => {
                if let Some(i) = self.active { self.close_others(i, w, cx); }
                format!("ok tabs={}", self.tabs.len())
            }
            "tab-reorder" => {
                let mut n = rest.split_whitespace();
                if let (Some(from), Some(to)) = (n.next().and_then(|s| s.parse().ok()), n.next().and_then(|s| s.parse().ok())) {
                    self.reorder_tab(from, to, w, cx);
                }
                "ok reorder".into()
            }
            "switcher" => { self.switcher_open = !self.switcher_open; cx.notify(); format!("ok switcher={}", self.switcher_open as u8) }
            "settings" => { self.settings_open = true; cx.notify(); "ok settings".into() }
            "about" => { self.about_open = true; cx.notify(); "ok about".into() }
            "updates" => { self.check_for_updates(true, w, cx); "ok updates".into() }
            "open" => { self.open(vec![Open::Discover(rest.into())], w, cx); "ok open".into() }
            "init" => {
                let mut n = rest.splitn(2, ' ');
                let path = n.next().unwrap_or("").to_string();
                let branch = n.next().unwrap_or("main").to_string();
                self.open(vec![Open::Init(path, branch)], w, cx);
                "ok init".into()
            }
            "clone" => {
                let mut n = rest.splitn(2, ' ');
                let url = n.next().unwrap_or("").to_string();
                let dest = n.next().unwrap_or("").to_string();
                self.open(vec![Open::Clone(url, dest)], w, cx);
                "ok clone".into()
            }
            "recent-remove" => {
                self.recent.retain(|p| p != rest);
                self.save(cx);
                format!("ok recents={}", self.recent.len())
            }
            _ => {
                let Some(i) = self.active else { return "err no repository tab".into() };
                self.tabs[i].update(cx, |repo, cx| repo.automate(command, w, cx))
            }
        }
    }

    fn save(&self, cx: &App) {
        let Some(dir) = settings() else { return };
        if fs::create_dir_all(&dir).is_err() { return; }
        let mut tabs = self.tabs.iter().map(|t| t.read(cx).info.path.as_str()).collect::<Vec<_>>();
        if let Some(i) = self.active { let active = tabs.remove(i); tabs.push(active); }
        if prefs::get().remember_tabs {
            let _ = fs::write(dir.join("tabs"), tabs.join("\n"));
        } else {
            let _ = fs::remove_file(dir.join("tabs"));
        }
        let _ = fs::write(dir.join("recent"), self.recent.join("\n"));
    }

    fn select(&mut self, i: Option<usize>, w: &mut Window, cx: &mut Context<Self>) {
        self.active = i;
        if let Some(i) = i {
            let repo = self.tabs[i].read(cx);
            repo.focus.focus(w);
            w.set_window_title(&format!("{} — Leviathan", repo.info.path));
        } else {
            self.focus.focus(w);
            w.set_window_title("Leviathan");
        }
        self.save(cx);
        cx.notify();
    }

    fn cycle_tab(&mut self, delta: isize, w: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() { return; }
        let current = self.active.unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(self.tabs.len() as isize) as usize;
        self.select(Some(next), w, cx);
    }

    fn apply_theme(&self, cx: &mut App) {
        let kind = prefs::get().theme.resolved();
        gpui_component::Theme::change(if kind.is_dark() { gpui_component::ThemeMode::Dark } else { gpui_component::ThemeMode::Light }, None, cx);
        let theme = gpui_component::Theme::global_mut(cx);
        theme.font_family = ui_font().into();
        theme.mono_font_family = mono_font().into();
        theme.font_size = px(13.);
        theme.mono_font_size = px(12.);
        theme.radius = px(4.);
    }

    fn settings_sheet(&self, cx: &Context<Self>) -> impl IntoElement {
        let prefs = prefs::get();
        let mut themes = row().gap_1().flex_wrap();
        for kind in ThemeKind::ALL {
            let on = prefs.theme == kind;
            themes = themes.child(button(cx, kind.title(), move |this, _, cx| {
                prefs::update(|p| p.theme = kind);
                this.apply_theme(cx);
            }).when(on, |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))));
        }
        let mut fetch = row().gap_1();
        for minutes in [0, 1, 5, 15, 30, 60] {
            let on = prefs.auto_fetch_minutes == minutes;
            let title = if minutes == 0 { "Off".into() } else { format!("{minutes} min") };
            fetch = fetch.child(button(cx, title, move |_, _, _| prefs::update(|p| p.auto_fetch_minutes = minutes))
                .when(on, |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))));
        }
        let mut accents = row().gap_1().flex_wrap();
        for accent in Accent::ALL {
            let on = prefs.accent == accent;
            accents = accents.child(button(cx, accent.title(), move |this, _, cx| {
                prefs::update(|p| p.accent = accent);
                this.apply_theme(cx);
            }).when(on, |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))));
        }
        let toggle = |cx: &Context<Self>, on: bool, label_on: &'static str, label_off: &'static str, f: fn(&mut crate::prefs::Prefs)| {
            button(cx, if on { label_on } else { label_off }, move |_, _, _| prefs::update(f))
                .when(on, |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT())))
        };
        div().id("settings-overlay").absolute().inset_0().flex().items_center().justify_center().occlude().bg(gpui::rgba(0x00000088))
            .child(col().id("settings-sheet").w(px(560.)).max_h(px(640.)).overflow_y_scroll().p_5().gap_3().rounded_lg().bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
                .child(plain("Settings", TEXT()).text_xl().font_weight(FontWeight::SEMIBOLD))
                .child(heading("GENERAL"))
                .child(heading("AUTO-FETCH"))
                .child(fetch)
                .child(row().gap_2().flex_wrap()
                    .child(toggle(cx, prefs.auto_prune, "Auto-prune: on", "Auto-prune: off", |p| p.auto_prune = !p.auto_prune))
                    .child(toggle(cx, prefs.auto_update_submodules, "Keep submodules up to date: on", "Keep submodules up to date: off", |p| p.auto_update_submodules = !p.auto_update_submodules))
                    .child(toggle(cx, prefs.delete_orig, "Delete .orig after merge: on", "Delete .orig after merge: off", |p| p.delete_orig = !p.delete_orig))
                    .child(toggle(cx, prefs.remember_tabs, "Remember tabs: on", "Remember tabs: off", |p| p.remember_tabs = !p.remember_tabs)))
                .child(row().gap_2().flex_wrap()
                    .child(toggle(cx, prefs.show_all_commits, "Show all commits: on", "Show all commits: off", |p| p.show_all_commits = !p.show_all_commits))
                    .child(toggle(cx, prefs.lazy_load, "Lazy load commits: on", "Lazy load commits: off", |p| p.lazy_load = !p.lazy_load))
                    .child(button(cx, format!("Initial commits: {}", prefs.initial_commits), |_, _, _| {
                        prefs::update(|p| p.initial_commits = match p.initial_commits { 500 => 1000, 1000 => 2000, 2000 => 5000, _ => 500 });
                    })))
                .child(plain(if prefs.default_branch_name.is_empty() {
                    "Default branch name: git default (click to cycle main / master / trunk)".to_string()
                } else {
                    format!("Default branch name: {}", prefs.default_branch_name)
                }, DIM()).text_xs())
                .child(button(cx, "Cycle default branch name", |this, w, cx| {
                    prefs::update(|p| p.default_branch_name = match p.default_branch_name.as_str() {
                        "" => "main".into(),
                        "main" => "master".into(),
                        "master" => "trunk".into(),
                        _ => String::new(),
                    });
                    let name = prefs::get().default_branch_name;
                    this.branch.update(cx, |s, cx| s.set_value(if name.is_empty() { "main".into() } else { name }, w, cx));
                }))
                .child(heading("APPEARANCE"))
                .child(themes)
                .child(heading("ACCENT"))
                .child(accents)
                .child(row().gap_2()
                    .child(button(cx, if prefs.avatars { "Author avatars: on" } else { "Author avatars: off" }, |_, _, _| {
                        prefs::update(|p| p.avatars = !p.avatars);
                        crate::avatars::reset();
                    }))
                    .child(button(cx, if prefs.highlight { "Syntax highlighting: on" } else { "Syntax highlighting: off" }, |this, _, cx| {
                        prefs::update(|p| p.highlight = !p.highlight);
                        let on = prefs::get().highlight;
                        for tab in &this.tabs { tab.update(cx, |repo, cx| { repo.highlight = on; cx.notify(); }); }
                    }))
                    .child(button(cx, if prefs.compact { "Compact graph: on" } else { "Compact graph: off" }, |this, _, cx| {
                        prefs::update(|p| p.compact = !p.compact);
                        let on = prefs::get().compact;
                        for tab in &this.tabs { tab.update(cx, |repo, cx| { repo.compact = on; cx.notify(); }); }
                    })))
                .child(plain("Avatars come from GitHub for no-reply emails or Gravatar, and are cached on this computer.", DIM()).text_xs())
                .child(plain("Pull requests use the GitHub CLI (gh) or GitLab CLI (glab) and their existing login. Leviathan never stores tokens.", DIM()).text_xs())
                .child(row().gap_2().flex_wrap()
                    .child(button(cx, if prefs.auto_updates { "Automatically check for updates: on" } else { "Automatically check for updates: off" }, |_, _, _| {
                        prefs::update(|p| p.auto_updates = !p.auto_updates);
                    }))
                    .child(button(cx, "Check for Updates…", |this, w, cx| this.check_for_updates(true, w, cx)))
                    .child(button(cx, "About Leviathan", |this, _, cx| { this.about_open = true; cx.notify(); })))
                .child(row().child(button(cx, "Close", |this, _, _| this.settings_open = false))))
    }

    fn reorder_tab(&mut self, from: usize, to: usize, w: &mut Window, cx: &mut Context<Self>) {
        if from == to || from >= self.tabs.len() || to >= self.tabs.len() { return; }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if let Some(active) = self.active {
            self.active = Some(if active == from { to } else if from < active && to >= active { active - 1 } else if from > active && to <= active { active + 1 } else { active });
        }
        self.save(cx);
        if let Some(i) = self.active { self.select(Some(i), w, cx); }
    }

    fn tab_switcher(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut list = col().id("tab-switcher").absolute().top(px(TAB_HEIGHT)).right(px(40.)).w(px(320.)).max_h(px(360.)).overflow_y_scroll()
            .p_2().gap_1().bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg().rounded_md();
        list = list.child(heading("OPEN TABS"));
        for (i, tab) in self.tabs.iter().enumerate() {
            let repo = tab.read(cx);
            let title = format!("{}. {}{}", i + 1, repo.info.name, repo.data_branch().map(|b| format!(" ({b})")).unwrap_or_default());
            list = list.child(button(cx, title, move |this, w, cx| {
                this.switcher_open = false;
                this.select(Some(i), w, cx);
            }));
        }
        let open: Vec<_> = self.tabs.iter().map(|t| t.read(cx).info.path.clone()).collect();
        let recents: Vec<_> = self.recent.iter().filter(|p| !open.contains(p)).take(10).cloned().collect();
        if !recents.is_empty() {
            list = list.child(heading("RECENT REPOSITORIES"));
            for path in recents {
                let name = file_name(&path).to_string();
                list = list.child(button(cx, name, move |this, w, cx| {
                    this.switcher_open = false;
                    this.open(vec![Open::Discover(path.clone())], w, cx);
                }));
            }
        }
        list
    }

    fn close_others(&mut self, keep: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.iter().enumerate().any(|(i, tab)| i != keep && tab.read(cx).busy.is_some()) {
            self.error = Some("Wait for the Git operation to finish before closing tabs.".into());
            return;
        }
        let kept = self.tabs[keep].clone();
        self.tabs = vec![kept];
        self.select(Some(0), w, cx);
    }

    fn check_for_updates(&mut self, manual: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.update_busy { return; }
        self.update_busy = true;
        if manual { self.update_status = Some("Checking for updates…".into()); }
        let task = cx.background_executor().spawn(async move { update::check() });
        cx.spawn_in(w, async move |view, cx| {
            let result = task.await;
            let _ = view.update_in(cx, |this, _, cx| {
                this.update_busy = false;
                prefs::update(|p| p.last_update_check = update::now_secs());
                match result {
                    Ok(Some(offer)) => { this.update_offer = Some(offer); this.update_status = None; }
                    Ok(None) if manual => this.update_status = Some("Leviathan is up to date.".into()),
                    Ok(None) => this.update_status = None,
                    Err(err) if manual => this.update_status = Some(err),
                    Err(_) => this.update_status = None,
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn about_sheet(&self, cx: &Context<Self>) -> impl IntoElement {
        div().id("about-overlay").absolute().inset_0().flex().items_center().justify_center().occlude().bg(gpui::rgba(0x00000088))
            .child(col().w(px(360.)).p_5().gap_2().rounded_lg().bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
                .child(plain("Leviathan", TEXT()).text_xl().font_weight(FontWeight::SEMIBOLD))
                .child(plain(format!("Version {}", update::current_version()), DIM()).text_sm())
                .child(plain("Built by Rico & Sander", DIM()).text_sm())
                .child(row().child(button(cx, "Close", |this, _, cx| { this.about_open = false; cx.notify(); }))))
    }

    fn update_sheet(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        if let Some(offer) = &self.update_offer {
            let notes = offer.notes.clone();
            let version = offer.version.clone();
            return Some(div().id("update-offer-overlay").absolute().inset_0().flex().items_center().justify_center().occlude().bg(gpui::rgba(0x00000088))
                .child(col().w(px(460.)).p_5().gap_2().rounded_lg().bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
                    .child(plain("Update available", TEXT()).text_xl().font_weight(FontWeight::SEMIBOLD))
                    .child(plain(format!("Leviathan {version} is ready to install."), DIM()).text_sm())
                    .child(plain(notes, TEXT()).text_sm())
                    .child(row().gap_2()
                        .child(button(cx, "Later", |this, _, cx| { this.update_offer = None; cx.notify(); }))
                        .child(button(cx, "Install and Restart", |this, _, cx| {
                            let Some(offer) = this.update_offer.take() else { return };
                            if let Err(err) = update::download_and_restart(&offer) {
                                this.update_status = Some(err);
                            }
                            cx.notify();
                        })))));
        }
        self.update_status.as_ref().map(|status| {
            div().id("update-status-overlay").absolute().inset_0().flex().items_center().justify_center().occlude().bg(gpui::rgba(0x00000088))
                .child(col().w(px(420.)).p_5().gap_2().rounded_lg().bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
                    .child(plain(status.clone(), TEXT()).text_sm())
                    .child(row().child(button(cx, "Close", |this, _, cx| { this.update_status = None; cx.notify(); }))))
        })
    }

    fn close(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.tabs[i].read(cx).busy.is_some() {
            self.error = Some("Wait for the Git operation to finish before closing this tab.".into());
            return;
        }
        self.tabs.remove(i);
        self.select(self.active.and_then(|a| {
            let next = if a > i { a - 1 } else { a };
            self.tabs.len().checked_sub(1).map(|last| next.min(last))
        }), w, cx);
    }

    fn open(&mut self, paths: Vec<Open>, w: &mut Window, cx: &mut Context<Self>) {
        if self.opening { return; }
        self.opening = true;
        self.error = None;
        let task = cx.background_executor().spawn(async move {
            paths.into_iter().map(Open::run).collect::<Vec<_>>()
        });
        cx.spawn_in(w, async move |view, cx| {
            let results = task.await;
            let _ = view.update_in(cx, |this, w, cx| {
                this.opening = false;
                let mut active = this.active;
                for result in results {
                    let info = match result {
                        Ok(info) => info,
                        Err(err) => { this.error = Some(err.0); continue; }
                    };
                    this.recent.retain(|p| p != &info.path);
                    this.recent.insert(0, info.path.clone());
                    this.recent.truncate(15);
                    if let Some(i) = this.tabs.iter().position(|t| t.read(cx).info.path == info.path) {
                        active = Some(i);
                    } else {
                        let tab = cx.new(|cx| Repo::new(info, w, cx));
                        cx.subscribe_in(&tab, w, |this, _, event: &OpenTab, w, cx| {
                            this.open(vec![Open::Discover(event.0.clone())], w, cx);
                        }).detach();
                        cx.subscribe(&tab, |this, _, _: &OpenSettings, cx| {
                            this.settings_open = true;
                            cx.notify();
                        }).detach();
                        cx.subscribe(&tab, |this, _, _: &OpenAbout, cx| {
                            this.about_open = true;
                            cx.notify();
                        }).detach();
                        cx.subscribe_in(&tab, w, |this, _, _: &CheckForUpdates, w, cx| {
                            this.check_for_updates(true, w, cx);
                        }).detach();
                        active = Some(this.tabs.len());
                        this.tabs.push(tab);
                    }
                }
                this.select(active, w, cx);
            });
        }).detach();
        cx.notify();
    }

    fn browse(&self, open: bool, w: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false, directories: true, multiple: open,
            prompt: Some(if open { "Open repository" } else { "Use folder" }.into()),
        });
        cx.spawn_in(w, async move |view, cx| {
            let result = paths.await;
            let _ = view.update_in(cx, |this, w, cx| {
                match result {
                    Ok(Ok(Some(paths))) if open => {
                        this.open(paths.into_iter().map(|p| Open::Discover(p.to_string_lossy().into())).collect(), w, cx);
                    }
                    Ok(Ok(Some(paths))) => if let Some(path) = paths.first() {
                        this.path.update(cx, |s, cx| s.set_value(path.to_string_lossy().into_owned(), w, cx));
                    },
                    Ok(Err(e)) => this.error = Some(format!("Folder picker unavailable: {e}. Enter the path manually.")),
                    _ => return,
                }
                cx.notify();
            });
        }).detach();
    }

    fn welcome(&self, cx: &Context<Self>) -> Div {
        let mut recent = col().id("recent").overflow_y_scroll().flex_1();
        if self.recent.is_empty() {
            recent = recent.child(label("Repositories you open appear here.", DIM()).px_5().py_2());
        }
        for (i, path) in self.recent.iter().enumerate() {
            let path = path.clone();
            let name = file_name(&path).to_string();
            recent = recent.child(row().id(i).flex_none().px_4().py_2().gap_2().cursor_pointer()
                .hover(|s| s.bg(rgb(HOVER())))
                .child(icon("icons/folder.svg", 16., lane(0)))
                .child(col().flex_1().child(label(name, TEXT()).font_weight(FontWeight::MEDIUM))
                    .child(label(path.clone(), DIM()).text_xs()))
                .child(button(cx, "New tab", {
                    let path = path.clone();
                    move |this, w, cx| this.open(vec![Open::Discover(path.clone())], w, cx)
                }))
                .child(button(cx, "Reveal", {
                    let path = path.clone();
                    move |_, _, _| crate::repo::menus_reveal(&path)
                }))
                .child(icon_button_sm(cx, ("recent-x", i), gpui_component::IconName::Close.path(), "Remove from recents", move |this, _, cx| {
                    this.recent.remove(i);
                    this.save(cx);
                }))
                .on_click(cx.listener(move |this, _, w, cx| this.open(vec![Open::Discover(path.clone())], w, cx))));
        }

        let action = |icon_path: &'static str, title: &'static str, subtitle: &'static str, click: fn(&mut Workspace, &mut Window, &mut Context<Workspace>)| {
            row().id(title).w(px(360.)).px_3().py_3().gap_3().rounded_lg().cursor_pointer()
                .hover(|s| s.bg(rgb(HOVER())))
                .child(icon(icon_path, 22., ACCENT()))
                .child(col().child(label(title, TEXT()).font_weight(FontWeight::SEMIBOLD)).child(label(subtitle, DIM()).text_sm()))
                .on_click(cx.listener(move |this, _, w, cx| click(this, w, cx)))
        };

        div().flex().flex_1().min_h_0().bg(rgb(SURFACE()))
            .child(col().flex_1().justify_center().px_12().gap_3()
                .child(div().text_color(rgb(TEXT())).text_3xl().font_weight(FontWeight::BOLD).child("Leviathan"))
                .child(label("A fast, native Git client.", DIM()).text_lg())
                .child(action("icons/folder.svg", "Open a repository", "Browse to a folder on this computer", |this, w, cx| this.browse(true, w, cx)))
                .child(col().w(px(360.)).gap_2().mt_2()
                    .child(label("CLONE", DIM()).text_xs().font_weight(FontWeight::SEMIBOLD))
                    .child(Input::new(&self.remote))
                    .child(row().child(Input::new(&self.path).flex_1())
                        .child(button(cx, "Browse…", |this, w, cx| this.browse(false, w, cx)))
                        .child(button(cx, "Clone", |this, w, cx| this.submit(1, w, cx))))
                    .child(row().child(Input::new(&self.branch).flex_1())
                        .child(button(cx, "Initialize", |this, w, cx| this.submit(2, w, cx)))
                        .child(button(cx, "Open path", |this, w, cx| this.submit(0, w, cx))))))
            .child(div().w(px(1.)).bg(rgb(LINE())))
            .child(col().w(px(380.)).bg(rgb(PANEL()))
                .child(label("Recent", TEXT()).font_weight(FontWeight::SEMIBOLD).px_5().py_4())
                .child(recent))
    }

    fn submit(&mut self, kind: usize, w: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.read(cx).value().trim().to_owned();
        let url = self.remote.read(cx).value().trim().to_owned();
        if path.is_empty() || (kind == 1 && url.is_empty()) {
            self.error = Some("Enter the local folder and, for cloning, a remote URL.".into());
            return;
        }
        self.open(vec![match kind {
            1 => Open::Clone(url.clone(), clone_dest(&url, &path)),
            2 => Open::Init(path, self.branch.read(cx).value().to_string()),
            _ => Open::Discover(path),
        }], w, cx);
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tabs = row().id("tabs").overflow_x_scroll().flex_1().h_full();
        for (i, tab) in self.tabs.iter().enumerate() {
            let active = self.active == Some(i);
            let repo = tab.read(cx);
            let name = repo.info.name.clone();
            let branch = repo.data_branch();
            let worktree = repo.info.is_worktree == Some(true);
            tabs = tabs.child(row().id(i).flex_none().h_full().px_2p5().gap_1p5().min_w(px(110.)).max_w(px(220.))
                .cursor_pointer()
                .when(active, |s| s.bg(rgb(SURFACE())))
                .when(!active, |s| s.hover(|s| s.bg(rgb(HOVER()))))
                .border_r_1().border_color(rgb(LINE()))
                .on_drag(DragTab(i), |drag, _, _, cx| cx.new(|_| DragTab(drag.0)))
                .drag_over::<DragTab>(|s, _, _, _| s.bg(rgb(ACTIVE())))
                .on_drop(cx.listener(move |this, drag: &DragTab, w, cx| this.reorder_tab(drag.0, i, w, cx)))
                .child(icon(if worktree { "icons/folder.svg" } else { "icons/git-branch.svg" }, 11., if active { ACCENT() } else { DIM() }))
                .child(label(name, if active { TEXT() } else { DIM() }).text_xs().when(active, |s| s.font_weight(FontWeight::SEMIBOLD)))
                .when(active, |s| s.when_some(branch, |s, b| s.child(label(b, MUTED()).text_xs().max_w(px(90.)))))
                .child(icon_button_sm(cx, ("close-tab", i), "icons/x.svg", "Close tab", move |this, w, cx| this.close(i, w, cx)))
                .when(active && self.tabs.len() > 1, |s| s.child(icon_button_sm(cx, ("close-others", i), "icons/x.svg", "Close other tabs", move |this, w, cx| this.close_others(i, w, cx))))
                .when_some(self.tabs[i].read(cx).info.path.clone().into(), |s, path: String| {
                    s.child(icon_button_sm(cx, ("reveal-tab", i), "icons/folder.svg", "Reveal repository", move |_, _, _| crate::repo::menus_reveal(&path)))
                })
                .on_click(cx.listener(move |this, _, w, cx| this.select(Some(i), w, cx)))
                .when(active, |s| s.border_t_2().border_color(rgb(ACCENT()))));
        }
        col().relative().size_full().track_focus(&self.focus).bg(rgb(SURFACE())).text_color(rgb(TEXT())).text_sm().font_family(ui_font())
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, w, cx| {
                if !ev.keystroke.modifiers.secondary() { return; }
                match ev.keystroke.key.as_str() {
                    "o" => this.browse(true, w, cx),
                    "t" => this.select(None, w, cx),
                    "w" if !ev.keystroke.modifiers.alt => if let Some(i) = this.active { this.close(i, w, cx); }
                        else if !this.tabs.is_empty() { this.select(Some(0), w, cx); } else { w.remove_window(); },
                    "," => this.settings_open = true,
                    "q" => cx.quit(),
                    "[" if ev.keystroke.modifiers.shift => this.cycle_tab(-1, w, cx),
                    "]" if ev.keystroke.modifiers.shift => this.cycle_tab(1, w, cx),
                    n if n.len() == 1 && n.chars().next().is_some_and(|c| c.is_ascii_digit() && c != '0') => {
                        let i = n.parse::<usize>().unwrap_or(1).saturating_sub(1);
                        if i < this.tabs.len() { this.select(Some(i), w, cx); }
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(row().flex_none().h(px(TAB_HEIGHT)).bg(rgb(PANEL())).border_b_1().border_color(rgb(LINE()))
                .child(icon_button(cx, "open-folder", "icons/folder.svg", "Open repository", |this, w, cx| this.browse(true, w, cx)))
                .child(div().w(px(1.)).h(px(16.)).bg(rgb(LINE())))
                .child(tabs)
                .child(div().w(px(1.)).h(px(16.)).bg(rgb(LINE())))
                .child(icon_button(cx, "add-tab", "icons/plus.svg", "New tab", |this, w, cx| this.select(None, w, cx)))
                .child(icon_button(cx, "tab-switcher", "icons/git-branch.svg", "Switch repository tab", |this, _, _| this.switcher_open = !this.switcher_open))
                .child(icon_button(cx, "settings", "icons/settings.svg", "Settings", |this, _, _| this.settings_open = true)))
            .when(self.switcher_open, |s| s.child(self.tab_switcher(cx)))
            .when(self.opening, |s| s.child(label("Opening repositories…", ACCENT()).px_3().py_1()))
            .when_some(self.error.clone(), |s, e| s.child(bar().child(label(e, RED()).flex_1())
                .child(button(cx, "Dismiss", |this, _, _| this.error = None))))
            .child(match self.active {
                Some(i) => self.tabs[i].clone().into_any_element(),
                None => self.welcome(cx).into_any_element(),
            })
            .when(self.settings_open, |s| s.child(self.settings_sheet(cx)))
            .when(self.about_open, |s| s.child(self.about_sheet(cx)))
            .when_some(self.update_sheet(cx), |s, sheet| s.child(sheet))
    }
}
