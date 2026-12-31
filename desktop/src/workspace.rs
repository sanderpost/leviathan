use crate::{prefs, repo::{CheckForUpdates, OpenAbout, OpenSettings, OpenTab, Repo, ShowRepositories}, ui::*, update::{self, Available}};
use gpui::{prelude::*, *};
use gpui_component::{
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    menu::{ContextMenuExt, DropdownMenu, PopupMenu},
    IconNamed,
};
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
    open_error: Option<String>,
    settings_window: Option<AnyWindowHandle>,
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

pub fn apply_component_theme(cx: &mut App) {
    let kind = prefs::get().theme.resolved();
    gpui_component::Theme::change(if kind.is_dark() { gpui_component::ThemeMode::Dark } else { gpui_component::ThemeMode::Light }, None, cx);
    let theme = gpui_component::Theme::global_mut(cx);
    theme.font_family = ui_font().into();
    theme.mono_font_family = mono_font().into();
    theme.font_size = px(13.);
    theme.mono_font_size = px(12.);
    theme.radius = px(4.);
    theme.primary = rgb(ACCENT()).into();
    theme.primary_hover = rgb(ACCENT()).into();
    theme.primary_active = rgb(ACCENT_DIM()).into();
    theme.background = rgb(PANEL()).into();
    theme.foreground = rgb(TEXT()).into();
    theme.border = rgb(LINE()).into();
    theme.group_box = rgb(SURFACE()).into();
    theme.group_box_foreground = rgb(TEXT()).into();
    theme.muted_foreground = rgb(DIM()).into();
    theme.switch = rgb(MUTED()).into();
    theme.switch_thumb = rgb(WHITE).into();
    theme.input = rgb(LINE()).into();
    theme.ring = rgb(ACCENT()).into();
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
            opening: false, error: None, open_error: None, settings_window: None, switcher_open: false,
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
        if std::env::var("LEVIATHAN_VIEW").ok().as_deref() == Some("settings") {
            this.open_settings(cx);
        }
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
                format!("ok tabs={} active={} settings={} about={} switcher={} error={}", names, self.active.unwrap_or(999), self.settings_window.is_some() as u8, self.about_open as u8, self.switcher_open as u8, self.error.clone().unwrap_or_default())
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
            "settings" => { self.open_settings(cx); "ok settings".into() }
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

    pub(crate) fn apply_theme(&self, cx: &mut App) {
        apply_component_theme(cx);
    }

    pub(crate) fn open_settings(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.settings_window {
            if handle.update(cx, |_, window, _| window.activate_window()).is_ok() {
                return;
            }
            self.settings_window = None;
        }
        self.settings_window = crate::settings::open_window(cx.entity().downgrade(), cx);
        cx.notify();
    }

    pub(crate) fn on_settings_changed(&mut self, cx: &mut Context<Self>) {
        self.apply_theme(cx);
        for tab in &self.tabs {
            tab.update(cx, |repo, cx| repo.apply_appearance_prefs(cx));
        }
        self.save(cx);
        cx.notify();
    }

    pub(crate) fn check_for_updates_from_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.check_for_updates(true, w, cx);
    }

    pub(crate) fn open_about(&mut self, cx: &mut Context<Self>) {
        self.about_open = true;
        cx.notify();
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
        let mut list = col().id("tab-switcher").absolute().top(px(MENU_HEIGHT + TAB_HEIGHT)).right(px(40.)).w(px(320.)).max_h(px(360.)).overflow_y_scroll()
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

    fn open_error_alert(&self, message: String, cx: &Context<Self>) -> impl IntoElement {
        div().id("open-error").absolute().inset_0().flex().items_center().justify_center().occlude()
            .bg(gpui::rgba(0x00000088))
            .child(col().w(px(420.)).p_5().gap_3().rounded_lg().bg(rgb(PANEL())).border_1().border_color(rgb(LINE())).shadow_lg()
                .child(plain("Could not open repository", TEXT()).text_lg().font_weight(FontWeight::SEMIBOLD))
                .child(plain(message, DIM()).text_sm())
                .child(row().justify_end().child(button(cx, "OK", |this, _, cx| { this.open_error = None; cx.notify(); }))))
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
        self.open_error = None;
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
                        Err(err) => { this.open_error = Some(err.0); continue; }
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
                            this.open_settings(cx);
                        }).detach();
                        cx.subscribe(&tab, |this, _, _: &OpenAbout, cx| {
                            this.about_open = true;
                            cx.notify();
                        }).detach();
                        cx.subscribe_in(&tab, w, |this, _, _: &CheckForUpdates, w, cx| {
                            this.check_for_updates(true, w, cx);
                        }).detach();
                        cx.subscribe_in(&tab, w, |this, _, _: &ShowRepositories, w, cx| {
                            this.select(None, w, cx);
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

fn tab_menu(menu: PopupMenu, workspace: Entity<Workspace>, index: usize, path: String) -> PopupMenu {
    menu.min_w(px(200.))
        .item(tab_item("Close Tab", {
            let workspace = workspace.clone();
            move |_, w, cx| {
                let workspace = workspace.clone();
                let handle = w.window_handle();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        let _ = workspace.update(cx, |this, cx| this.close(index, window, cx));
                    });
                });
            }
        }))
        .item(tab_item("Close other tabs", {
            let workspace = workspace.clone();
            move |_, w, cx| {
                let workspace = workspace.clone();
                let handle = w.window_handle();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        let _ = workspace.update(cx, |this, cx| this.close_others(index, window, cx));
                    });
                });
            }
        }))
        .separator()
        .item(tab_item("Reveal repository", move |_, _, _| crate::repo::menus_reveal(&path)))
}

fn tab_item(
    label: impl Into<SharedString>,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + Clone + 'static,
) -> gpui_component::menu::PopupMenuItem {
    let label = label.into();
    let mouse = handler.clone();
    let rendered = label.clone();
    gpui_component::menu::PopupMenuItem::element(move |_, _| {
        let mouse = mouse.clone();
        let rendered = rendered.clone();
        div().id(rendered.clone()).w_full().cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                mouse(&ClickEvent::default(), window, cx);
            })
            .child(rendered.clone())
    })
    .on_click(handler)
}

impl Workspace {
    fn menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let workspace = cx.entity();
        let repo = self.active.map(|i| self.tabs[i].clone());
        let file = {
            let workspace = workspace.clone();
            let has_tab = self.active.is_some();
            let tab_count = self.tabs.len();
            Button::new("menu-file").label("File").ghost().compact().dropdown_menu(move |menu, _, _| {
                file_menu(menu, workspace.clone(), has_tab, tab_count)
            })
        };
        let edit = if let Some(repo) = repo.clone() {
            let entity = repo.clone();
            Button::new("menu-edit").label("Edit").ghost().compact().dropdown_menu(move |menu, _, cx| {
                entity.read(cx).edit_menu(menu, entity.clone())
            }).into_any_element()
        } else {
            Button::new("menu-edit").label("Edit").ghost().compact().dropdown_menu(|menu, _, _| {
                menu.min_w(px(220.))
                    .item(crate::repo::menus::menu_item("Cut", Some("Ctrl+X"), false, |_, w, cx| {
                        w.dispatch_action(Box::new(gpui_component::input::Cut), cx);
                    }))
                    .item(crate::repo::menus::menu_item("Copy", Some("Ctrl+C"), false, |_, w, cx| {
                        w.dispatch_action(Box::new(gpui_component::input::Copy), cx);
                    }))
                    .item(crate::repo::menus::menu_item("Paste", Some("Ctrl+V"), false, |_, w, cx| {
                        w.dispatch_action(Box::new(gpui_component::input::Paste), cx);
                    }))
                    .separator()
                    .item(crate::repo::menus::menu_item("Select All", Some("Ctrl+A"), false, |_, w, cx| {
                        w.dispatch_action(Box::new(gpui_component::input::SelectAll), cx);
                    }))
            }).into_any_element()
        };
        let view = if let Some(repo) = repo.clone() {
            let entity = repo.clone();
            Button::new("menu-view").label("View").ghost().compact().dropdown_menu(move |menu, _, cx| {
                entity.read(cx).view_menu(menu, entity.clone())
            }).into_any_element()
        } else {
            Button::new("menu-view").label("View").ghost().compact().dropdown_menu(|menu, _, _| {
                menu.min_w(px(220.))
                    .item(crate::repo::menus::menu_item("Toggle Sidebar", Some("Ctrl+J"), true, |_, _, _| {}))
                    .item(crate::repo::menus::menu_item("Show Working Changes", Some("Ctrl+0"), true, |_, _, _| {}))
            }).into_any_element()
        };
        let repository = if let Some(repo) = repo.clone() {
            let entity = repo.clone();
            Button::new("menu-repository").label("Repository").ghost().compact().dropdown_menu(move |menu, _, cx| {
                entity.read(cx).repository_menu(menu, entity.clone())
            }).into_any_element()
        } else {
            Button::new("menu-repository").label("Repository").ghost().compact().dropdown_menu(|menu, _, _| {
                disabled_repository_menu(menu)
            }).into_any_element()
        };
        let window = {
            let workspace = workspace.clone();
            let tab_count = self.tabs.len();
            Button::new("menu-window").label("Window").ghost().compact().dropdown_menu(move |menu, _, _| {
                window_menu(menu, workspace.clone(), tab_count)
            })
        };
        let help = if let Some(repo) = repo {
            let entity = repo.clone();
            Button::new("menu-help").label("Help").ghost().compact().dropdown_menu(move |menu, _, cx| {
                entity.read(cx).help_menu(menu, entity.clone())
            }).into_any_element()
        } else {
            let workspace = workspace.clone();
            Button::new("menu-help").label("Help").ghost().compact().dropdown_menu(move |menu, _, _| {
                help_menu_workspace(menu, workspace.clone())
            }).into_any_element()
        };
        row().id("menu-bar").flex_none().h(px(MENU_HEIGHT)).px_2().gap_0p5().items_center()
            .bg(rgb(PANEL())).border_b_1().border_color(rgb(LINE()))
            .child(file)
            .child(edit)
            .child(view)
            .child(repository)
            .child(window)
            .child(help)
    }
}

fn workspace_item(
    workspace: Entity<Workspace>,
    label: impl Into<SharedString>,
    shortcut: Option<&'static str>,
    disabled: bool,
    f: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + Clone + 'static,
) -> gpui_component::menu::PopupMenuItem {
    crate::repo::menus::menu_item(label, shortcut, disabled, move |_, w, cx| {
        if disabled { return; }
        let handle = w.window_handle();
        let f = f.clone();
        let workspace = workspace.clone();
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let _ = workspace.update(cx, |this, cx| {
                    f(this, window, cx);
                    cx.notify();
                });
            });
        });
    })
}

fn file_menu(menu: PopupMenu, workspace: Entity<Workspace>, has_tab: bool, tab_count: usize) -> PopupMenu {
    let mut menu = menu.min_w(px(240.))
        .item(workspace_item(workspace.clone(), "New Tab", Some("Ctrl+T"), false, |this, w, cx| this.select(None, w, cx)))
        .item(workspace_item(workspace.clone(), "Open Repository…", Some("Ctrl+O"), false, |this, w, cx| this.browse(true, w, cx)))
        .item(workspace_item(workspace.clone(), "Close Tab", Some("Ctrl+W"), !has_tab, |this, w, cx| {
            if let Some(i) = this.active { this.close(i, w, cx); }
        }))
        .separator()
        .item(workspace_item(workspace.clone(), "Previous Tab", Some("Ctrl+Shift+["), tab_count < 2, |this, w, cx| this.cycle_tab(-1, w, cx)))
        .item(workspace_item(workspace.clone(), "Next Tab", Some("Ctrl+Shift+]"), tab_count < 2, |this, w, cx| this.cycle_tab(1, w, cx)));
    for idx in 0..9 {
        let enabled = idx < tab_count;
        menu = menu.item(workspace_item(workspace.clone(), format!("Tab {}", idx + 1), Some(match idx {
            0 => "Ctrl+1", 1 => "Ctrl+2", 2 => "Ctrl+3", 3 => "Ctrl+4", 4 => "Ctrl+5",
            5 => "Ctrl+6", 6 => "Ctrl+7", 7 => "Ctrl+8", _ => "Ctrl+9",
        }), !enabled, move |this, w, cx| this.select(Some(idx), w, cx)));
    }
    menu.separator()
        .item(workspace_item(workspace.clone(), "Settings…", Some("Ctrl+,"), false, |this, _, cx| this.open_settings(cx)))
        .item(workspace_item(workspace, "Quit", Some("Ctrl+Q"), false, |_, _, cx| cx.quit()))
}

fn window_menu(menu: PopupMenu, workspace: Entity<Workspace>, tab_count: usize) -> PopupMenu {
    menu.min_w(px(220.))
        .item(crate::repo::menus::menu_item("Minimize", None, false, |_, w, _| w.minimize_window()))
        .separator()
        .item(workspace_item(workspace.clone(), "Previous Tab", Some("Ctrl+Shift+["), tab_count < 2, |this, w, cx| this.cycle_tab(-1, w, cx)))
        .item(workspace_item(workspace, "Next Tab", Some("Ctrl+Shift+]"), tab_count < 2, |this, w, cx| this.cycle_tab(1, w, cx)))
}

fn help_menu_workspace(menu: PopupMenu, workspace: Entity<Workspace>) -> PopupMenu {
    menu.min_w(px(220.))
        .item(crate::repo::menus::menu_item("Keyboard Shortcuts", None, true, |_, _, _| {}))
        .separator()
        .item(workspace_item(workspace.clone(), "Check for Updates…", None, false, |this, w, cx| this.check_for_updates(true, w, cx)))
        .item(workspace_item(workspace, "About Leviathan", None, false, |this, _, cx| this.open_about(cx)))
}

fn disabled_repository_menu(menu: PopupMenu) -> PopupMenu {
    menu.min_w(px(280.))
        .item(crate::repo::menus::menu_item("Undo Git Action", Some("Ctrl+Alt+Z"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Redo Git Action", Some("Ctrl+Alt+Shift+Z"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Show Reflog…", None, true, |_, _, _| {}))
        .separator()
        .item(crate::repo::menus::menu_item("Refresh", Some("Ctrl+R"), true, |_, _, _| {}))
        .separator()
        .item(crate::repo::menus::menu_item("Fetch All", Some("Ctrl+Shift+F"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Pull", Some("Ctrl+Shift+P"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Push", Some("Ctrl+Shift+U"), true, |_, _, _| {}))
        .separator()
        .item(crate::repo::menus::menu_item("New Branch…", Some("Ctrl+Shift+B"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("New Worktree…", Some("Ctrl+Alt+W"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Prune Stale Worktrees", None, true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Create Pull Request…", None, true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Stash…", Some("Ctrl+Shift+S"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Pop Latest Stash", None, true, |_, _, _| {}))
        .separator()
        .item(crate::repo::menus::menu_item("Stage All", Some("Ctrl+Shift+A"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Unstage All", Some("Ctrl+Alt+U"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Show Working Changes", Some("Ctrl+0"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Focus Commit Message", Some("Ctrl+Shift+M"), true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Filter Sidebar", Some("Ctrl+Alt+F"), true, |_, _, _| {}))
        .separator()
        .item(crate::repo::menus::menu_item("Add Submodule…", None, true, |_, _, _| {}))
        .item(crate::repo::menus::menu_item("Track Files with Git LFS…", None, true, |_, _, _| {}))
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu_bar = self.menu_bar(cx).into_any_element();
        let mut tabs = row().id("tabs").overflow_x_scroll().flex_1().h_full();
        for (i, tab) in self.tabs.iter().enumerate() {
            let active = self.active == Some(i);
            let repo = tab.read(cx);
            let name = repo.info.name.clone();
            let worktree = repo.info.is_worktree == Some(true);
            let path = repo.info.path.clone();
            let item = row().id(i).flex_none().h_full().px_2p5().gap_1p5().w(px(168.))
                .cursor_pointer()
                .when(active, |s| s.bg(rgb(SURFACE())))
                .when(!active, |s| s.bg(rgb(PANEL())).opacity(0.82).hover(|s| s.bg(rgb(HOVER())).opacity(1.)))
                .border_r_1().border_color(rgb(LINE()))
                .on_drag(DragTab(i), |drag, _, _, cx| cx.new(|_| DragTab(drag.0)))
                .drag_over::<DragTab>(|s, _, _, _| s.bg(rgb(ACTIVE())))
                .on_drop(cx.listener(move |this, drag: &DragTab, w, cx| this.reorder_tab(drag.0, i, w, cx)))
                .child(icon(if worktree { "icons/folder.svg" } else { "icons/git-branch.svg" }, 11., if active { ACCENT() } else { DIM() }))
                .child(label(name, if active { TEXT() } else { DIM() }).text_xs().when(active, |s| s.font_weight(FontWeight::SEMIBOLD)).flex_1())
                .child(icon_button_sm(cx, ("close-tab", i), "icons/x.svg", "Close tab", move |this, w, cx| this.close(i, w, cx)))
                .on_click(cx.listener(move |this, _, w, cx| this.select(Some(i), w, cx)))
                .when(active, |s| s.border_t_2().border_color(rgb(ACCENT())));
            let entity = cx.entity();
            tabs = tabs.child(item.context_menu(move |menu, _, _| tab_menu(menu, entity.clone(), i, path.clone())));
        }
        col().relative().size_full().track_focus(&self.focus).bg(rgb(SURFACE())).text_color(rgb(TEXT())).text_sm().font_family(ui_font())
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, w, cx| {
                if !ev.keystroke.modifiers.secondary() { return; }
                match ev.keystroke.key.as_str() {
                    "o" => this.browse(true, w, cx),
                    "t" => this.select(None, w, cx),
                    "w" if !ev.keystroke.modifiers.alt => if let Some(i) = this.active { this.close(i, w, cx); }
                        else if !this.tabs.is_empty() { this.select(Some(0), w, cx); } else { w.remove_window(); },
                    "," => this.open_settings(cx),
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
            .child(menu_bar)
            .child(row().flex_none().h(px(TAB_HEIGHT)).bg(rgb(PANEL()))
                .child(icon_button(cx, "open-folder", "icons/folder.svg", "Open repository", |this, w, cx| this.browse(true, w, cx)))
                .child(div().w(px(1.)).h(px(16.)).bg(rgb(LINE())))
                .child(tabs)
                .child(div().w(px(1.)).h(px(16.)).bg(rgb(LINE())))
                .child(icon_button(cx, "add-tab", "icons/plus.svg", "New tab", |this, w, cx| this.select(None, w, cx)))
                .child(icon_button(cx, "tab-switcher", "icons/chevron-down.svg", "Switch repository tab", |this, _, _| this.switcher_open = !this.switcher_open))
                .child(icon_button(cx, "settings", "icons/settings.svg", "Settings", |this, _, cx| this.open_settings(cx))))
            .when(self.switcher_open, |s| s.child(self.tab_switcher(cx)))
            .when(self.opening, |s| s.child(label("Opening repositories…", ACCENT()).px_3().py_1()))
            .when_some(self.error.clone(), |s, e| s.child(bar().child(label(e, RED()).flex_1())
                .child(button(cx, "Dismiss", |this, _, _| this.error = None))))
            .child(match self.active {
                Some(i) => self.tabs[i].clone().into_any_element(),
                None => self.welcome(cx).into_any_element(),
            })
            .when(self.about_open, |s| s.child(self.about_sheet(cx)))
            .when_some(self.update_sheet(cx), |s, sheet| s.child(sheet))
            .when_some(self.open_error.clone(), |s, message| s.child(self.open_error_alert(message, cx)))
    }
}
