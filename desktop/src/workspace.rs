use crate::{repo::{OpenTab, Repo}, ui::*};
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
            opening: false, error: None,
        };
        let mut paths = std::env::args().skip(1).filter(|p| !p.starts_with('-')).collect::<Vec<_>>();
        if paths.is_empty() { paths = load("tabs"); }
        if !paths.is_empty() {
            this.open(paths.into_iter().map(Open::Discover).collect(), w, cx);
        }
        this
    }

    fn save(&self, cx: &App) {
        let Some(dir) = settings() else { return };
        if fs::create_dir_all(&dir).is_err() { return; }
        let mut tabs = self.tabs.iter().map(|t| t.read(cx).info.path.as_str()).collect::<Vec<_>>();
        if let Some(i) = self.active { let active = tabs.remove(i); tabs.push(active); }
        let _ = fs::write(dir.join("tabs"), tabs.join("\n"));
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
                    this.recent.truncate(25);
                    if let Some(i) = this.tabs.iter().position(|t| t.read(cx).info.path == info.path) {
                        active = Some(i);
                    } else {
                        let tab = cx.new(|cx| Repo::new(info, w, cx));
                        cx.subscribe_in(&tab, w, |this, _, event: &OpenTab, w, cx| {
                            this.open(vec![Open::Discover(event.0.clone())], w, cx);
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
        let mut recent = col().id("recent").overflow_y_scroll().flex_1().gap_1();
        for (i, path) in self.recent.iter().enumerate() {
            let path = path.clone();
            recent = recent.child(row().id(i).flex_none()
                .child(label(path.clone(), TEXT).flex_1().cursor_pointer().id("open")
                    .hover(|s| s.text_color(rgb(BLUE)))
                    .on_click(cx.listener(move |this, _, w, cx| this.open(vec![Open::Discover(path.clone())], w, cx))))
                .child(button(cx, "×", move |this, _, cx| {
                    this.recent.remove(i);
                    this.save(cx);
                })));
        }
        col().items_center().flex_1().p_8().child(col().w(px(640.)).h_full().gap_3()
            .child(label("Leviathan", TEXT).text_3xl().font_weight(FontWeight::BOLD))
            .child(label("REPOSITORY  /  DESTINATION", DIM).text_xs())
            .child(row().child(Input::new(&self.path))
                .child(button(cx, "Browse…", |this, w, cx| this.browse(false, w, cx)))
                .child(button(cx, "Open", |this, w, cx| this.submit(0, w, cx)).text_color(rgb(BLUE))))
            .child(row().child(Input::new(&self.remote))
                .child(button(cx, "Clone here", |this, w, cx| this.submit(1, w, cx))))
            .child(row().child(Input::new(&self.branch))
                .child(button(cx, "Initialize here", |this, w, cx| this.submit(2, w, cx))))
            .child(heading("RECENT REPOSITORIES")).child(recent))
    }

    fn submit(&mut self, kind: usize, w: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.read(cx).value().trim().to_owned();
        let url = self.remote.read(cx).value().trim().to_owned();
        if path.is_empty() || (kind == 1 && url.is_empty()) {
            self.error = Some("Enter the local folder and, for cloning, a remote URL.".into());
            return;
        }
        self.open(vec![match kind {
            1 => Open::Clone(url, path),
            2 => Open::Init(path, self.branch.read(cx).value().to_string()),
            _ => Open::Discover(path),
        }], w, cx);
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tabs = row().id("tabs").overflow_x_scroll().flex_1();
        for (i, tab) in self.tabs.iter().enumerate() {
            let active = self.active == Some(i);
            tabs = tabs.child(row().id(i).flex_none().rounded_md()
                .when(active, |s| s.bg(rgb(ACTIVE)))
                .child(button(cx, tab.read(cx).info.name.clone(), move |this, w, cx| this.select(Some(i), w, cx))
                    .bg(transparent_black()).when(active, |s| s.text_color(rgb(BLUE))))
                .child(icon_button_sm(cx, ("close-tab", i), gpui_component::IconName::Close.path(), "Close tab", move |this, w, cx| this.close(i, w, cx))));
        }
        col().size_full().track_focus(&self.focus).bg(rgb(BG)).text_color(rgb(TEXT)).text_sm()
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, w, cx| {
                if !ev.keystroke.modifiers.secondary() { return; }
                match ev.keystroke.key.as_str() {
                    "o" => this.browse(true, w, cx),
                    "t" => this.select(None, w, cx),
                    "w" => if let Some(i) = this.active { this.close(i, w, cx); }
                        else if !this.tabs.is_empty() { this.select(Some(0), w, cx); } else { w.remove_window(); },
                    "q" => cx.quit(),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(bar().child(label("LEVIATHAN", BLUE).font_weight(FontWeight::BOLD).mx_2())
                .child(tabs).child(icon_text_button(cx, "add-repo", gpui_component::IconName::Plus.path(), "Repository", "Open, clone, or initialize a repository", |this, w, cx| this.select(None, w, cx))))
            .when(self.opening, |s| s.child(label("Opening repositories…", BLUE).p_2()))
            .when_some(self.error.clone(), |s, e| s.child(bar().child(label(e, RED).flex_1())
                .child(button(cx, "Dismiss", |this, _, _| this.error = None))))
            .child(match self.active {
                Some(i) => self.tabs[i].clone().into_any_element(),
                None => self.welcome(cx).into_any_element(),
            })
    }
}
