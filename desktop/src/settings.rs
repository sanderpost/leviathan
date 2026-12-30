//! Settings window matching the macOS SwiftUI grouped form.
use crate::{
    prefs,
    theme::{Accent, ThemeKind, DIM, PANEL, TEXT},
    ui::*,
    workspace::Workspace,
};
use gpui::{prelude::*, *};
use gpui_component::{
    button::{Button, ButtonVariants},
    divider::Divider,
    group_box::{GroupBox, GroupBoxVariants},
    input::{Input, InputEvent, InputState, MaskPattern, NumberInput, NumberInputEvent, StepAction},
    scroll::ScrollableElement,
    select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState},
    switch::Switch,
    Disableable, IndexPath, Sizable,
};

#[derive(Clone)]
struct ThemeChoice(ThemeKind);

impl SelectItem for ThemeChoice {
    type Value = ThemeKind;

    fn title(&self) -> SharedString {
        self.0.title().into()
    }

    fn value(&self) -> &Self::Value {
        &self.0
    }
}

pub struct SettingsView {
    workspace: WeakEntity<Workspace>,
    focus: FocusHandle,
    auto_fetch: Entity<InputState>,
    initial_commits: Entity<InputState>,
    default_branch: Entity<InputState>,
    theme: Entity<SelectState<SearchableVec<ThemeChoice>>>,
    scroll: ScrollHandle,
}

impl SettingsView {
    pub fn new(workspace: WeakEntity<Workspace>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = prefs::get();
        let auto_fetch = cx.new(|cx| {
            InputState::new(w, cx)
                .mask_pattern(MaskPattern::Number { separator: None, fraction: Some(0) })
                .default_value(prefs.auto_fetch_minutes.to_string())
        });
        let initial_commits = cx.new(|cx| {
            InputState::new(w, cx)
                .mask_pattern(MaskPattern::Number { separator: None, fraction: Some(0) })
                .default_value(prefs.initial_commits.to_string())
        });
        let default_branch = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("main")
                .default_value(prefs.default_branch_name.clone())
        });
        let theme_ix = ThemeKind::ALL.iter().position(|kind| *kind == prefs.theme).unwrap_or(0);
        let theme = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(ThemeKind::ALL.into_iter().map(ThemeChoice).collect::<Vec<_>>()),
                Some(IndexPath::new(theme_ix)),
                w,
                cx,
            )
        });

        cx.subscribe_in(&auto_fetch, w, |this, input, event: &NumberInputEvent, w, cx| {
            let NumberInputEvent::Step(action) = event;
            this.step_number(&input, *action, 0, 60, w, cx);
        }).detach();
        cx.subscribe_in(&auto_fetch, w, |this, input, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::Change | InputEvent::Blur | InputEvent::PressEnter { .. }) {
                this.commit_auto_fetch(&input, w, cx);
            }
        }).detach();
        cx.subscribe_in(&initial_commits, w, |this, input, event: &NumberInputEvent, w, cx| {
            let NumberInputEvent::Step(action) = event;
            this.step_number(&input, *action, 500, 1_000_000, w, cx);
        }).detach();
        cx.subscribe_in(&initial_commits, w, |this, input, event: &InputEvent, w, cx| {
            match event {
                InputEvent::Change => this.commit_initial_commits(&input, false, w, cx),
                InputEvent::Blur | InputEvent::PressEnter { .. } => this.commit_initial_commits(&input, true, w, cx),
                _ => {}
            }
        }).detach();
        cx.subscribe_in(&default_branch, w, |this, input, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change | InputEvent::Blur | InputEvent::PressEnter { .. }) {
                let name = input.read(cx).value().trim().to_string();
                prefs::update(|p| p.default_branch_name = name);
                this.notify_workspace(cx);
            }
        }).detach();
        cx.subscribe_in(&theme, w, |this, _, event: &SelectEvent<SearchableVec<ThemeChoice>>, _, cx| {
            if let SelectEvent::Confirm(Some(kind)) = event {
                prefs::update(|p| p.theme = *kind);
                this.notify_workspace(cx);
            }
        }).detach();

        let focus = cx.focus_handle();
        focus.focus(w);
        Self {
            workspace, focus, auto_fetch, initial_commits, default_branch, theme,
            scroll: ScrollHandle::new(),
        }
    }

    fn notify_workspace(&self, cx: &mut App) {
        if let Some(workspace) = self.workspace.upgrade() {
            workspace.update(cx, |workspace, cx| workspace.on_settings_changed(cx));
        }
        cx.refresh_windows();
    }

    fn step_number(
        &self, input: &Entity<InputState>, action: StepAction, min: i64, max: i64,
        w: &mut Window, cx: &mut Context<Self>,
    ) {
        let current = input.read(cx).value().parse::<i64>().unwrap_or(min);
        let next = match action {
            StepAction::Increment => current.saturating_add(1),
            StepAction::Decrement => current.saturating_sub(1),
        }.clamp(min, max);
        input.update(cx, |state, cx| state.set_value(next.to_string(), w, cx));
    }

    fn commit_auto_fetch(&self, input: &Entity<InputState>, w: &mut Window, cx: &mut Context<Self>) {
        let raw = input.read(cx).value().to_string();
        let Ok(value) = raw.parse::<u32>() else { return };
        let clamped = value.min(60);
        if clamped != prefs::get().auto_fetch_minutes {
            prefs::update(|p| p.auto_fetch_minutes = clamped);
            self.notify_workspace(cx);
        }
        if clamped != value {
            input.update(cx, |state, cx| state.set_value(clamped.to_string(), w, cx));
        }
        cx.notify();
    }

    fn commit_initial_commits(&self, input: &Entity<InputState>, clamp: bool, w: &mut Window, cx: &mut Context<Self>) {
        let raw = input.read(cx).value().to_string();
        let Ok(value) = raw.parse::<usize>() else { return };
        if value >= 500 {
            if value != prefs::get().initial_commits {
                prefs::update(|p| p.initial_commits = value);
                self.notify_workspace(cx);
            }
        } else if clamp {
            prefs::update(|p| p.initial_commits = 500);
            input.update(cx, |state, cx| state.set_value("500", w, cx));
            self.notify_workspace(cx);
        }
        cx.notify();
    }

    fn toggle(cx: &mut Context<Self>, id: &'static str, on: bool, disabled: bool, set: fn(bool)) -> Switch {
        Switch::new(id).checked(on).disabled(disabled).on_click({
            let view = cx.entity().downgrade();
            move |checked, _, cx| {
                set(*checked);
                if let Some(view) = view.upgrade() {
                    view.update(cx, |this, cx| {
                        this.notify_workspace(cx);
                        cx.notify();
                    });
                }
            }
        })
    }

    fn section_title(title: &'static str) -> Div {
        plain(title, TEXT()).text_sm().font_weight(FontWeight::SEMIBOLD).px_1()
    }

    fn row(label: &'static str, description: Option<&'static str>, control: impl IntoElement) -> Div {
        col().w_full().gap_1()
            .child(row().w_full().items_start().gap_3()
                .child(col().flex_1().gap_1()
                    .child(plain(label, TEXT()).font_weight(FontWeight::SEMIBOLD))
                    .when_some(description, |s, text| s.child(plain(text, DIM()).text_xs())))
                .child(div().flex_none().child(control)))
    }

    fn switch_row(
        cx: &mut Context<Self>, id: &'static str, label: &'static str, description: Option<&'static str>,
        on: bool, disabled: bool, set: fn(bool),
    ) -> Div {
        Self::row(label, description, Self::toggle(cx, id, on, disabled, set))
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = prefs::get();
        let show_all = prefs.show_all_commits;
        let dark = prefs.theme.resolved().is_dark();
        let mut accents = row().gap_2();
        for accent in Accent::ALL {
            let on = prefs.accent == accent;
            let color = accent.swatch(dark);
            let check = if dark { 0x000000 } else { 0xffffff };
            accents = accents.child(div().id(accent.id()).size(px(20.)).rounded_full().bg(rgb(color))
                .flex().items_center().justify_center().cursor_pointer()
                .when(on, |s| s.child(icon("icons/check.svg", 11., check)))
                .tooltip({
                    let title = accent.title();
                    move |w, cx| gpui_component::tooltip::Tooltip::new(title).build(w, cx)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    prefs::update(|p| p.accent = accent);
                    this.notify_workspace(cx);
                    cx.notify();
                })));
        }

        let general = GroupBox::new().id("settings-general").fill()
            .child(Self::row("Auto-Fetch Interval", Some("In minutes, between 0 and 60 (0 disables auto-fetch). Fetches all remotes; LFS objects are not automatically fetched."),
                row().gap_1().child(div().w(px(108.)).child(NumberInput::new(&self.auto_fetch).small().suffix(plain("min", DIM()).text_xs())))))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "auto-prune", "Auto-Prune", None, prefs.auto_prune, false, |on| prefs::update(|p| p.auto_prune = on))
                .id("auto-prune-row")
                .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new("Pass --prune when fetching to remove deleted remote-tracking branches").build(w, cx)))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "submodules", "Keep submodules up to date", Some("Automatically update all submodules after performing a Git action."), prefs.auto_update_submodules, false, |on| prefs::update(|p| p.auto_update_submodules = on)))
            .child(Divider::horizontal())
            .child(Self::row("Default Branch Name", Some("Sets the default branch name when initializing new repositories."),
                div().w(px(160.)).child(Input::new(&self.default_branch).small())))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "delete-orig", r#"Delete ".orig" files after merging"#, None, prefs.delete_orig, false, |on| prefs::update(|p| p.delete_orig = on)))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "show-all", "Show All Commits in Graph", Some("Enabling this option may adversely affect performance on large repositories."), prefs.show_all_commits, false, |on| prefs::update(|p| p.show_all_commits = on)))
            .child(Divider::horizontal())
            .child(Self::row("Initial Commits in Graph", Some("Minimum 500. If commit lazy loading is enabled, additional commits are loaded when you reach the earliest commit in the Graph."),
                div().w(px(120.)).child(NumberInput::new(&self.initial_commits).small().disabled(show_all))))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "lazy-load", "Lazy Load Commits in Graph", None, prefs.lazy_load, show_all, |on| prefs::update(|p| p.lazy_load = on)))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "remember-tabs", "Remember tabs", None, prefs.remember_tabs, false, |on| prefs::update(|p| p.remember_tabs = on)));

        let appearance = GroupBox::new().id("settings-appearance").fill()
            .child(Self::row("Theme", None, div().w(px(200.)).child(Select::new(&self.theme).small())))
            .child(Divider::horizontal())
            .child(Self::row("Accent color", None,
                row().gap_2()
                    .child(plain(prefs.accent.title(), DIM()).text_sm())
                    .child(accents)))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "avatars", "Show author avatars", Some("Avatars come from GitHub (for GitHub no-reply emails) or Gravatar, which receives an MD5 hash of each author's email. Images are cached on this computer."), prefs.avatars, false, |on| {
                prefs::update(|p| p.avatars = on);
                crate::avatars::reset();
            }))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "highlight", "Syntax highlighting in diffs and blame", None, prefs.highlight, false, |on| prefs::update(|p| p.highlight = on)))
            .child(Divider::horizontal())
            .child(Self::switch_row(cx, "compact", "Compact graph", None, prefs.compact, false, |on| prefs::update(|p| p.compact = on)));

        let integrations = GroupBox::new().id("settings-integrations").fill()
            .child(plain("Pull requests use the GitHub CLI (gh) or GitLab CLI (glab) and their existing login. Leviathan never stores tokens.", DIM()).text_xs());

        let updates = GroupBox::new().id("settings-updates").fill()
            .child(Self::switch_row(cx, "auto-updates", "Automatically check for updates", None, prefs.auto_updates, false, |on| prefs::update(|p| p.auto_updates = on)))
            .child(Divider::horizontal())
            .child(row().gap_2()
                .child(Button::new("check-updates").label("Check for Updates…").small().on_click({
                    let workspace = self.workspace.clone();
                    move |_, w, cx| {
                        if let Some(workspace) = workspace.upgrade() {
                            workspace.update(cx, |this, cx| this.check_for_updates_from_settings(w, cx));
                        }
                    }
                }))
                .child(Button::new("about").label("About Leviathan").ghost().small().on_click({
                    let workspace = self.workspace.clone();
                    move |_, _, cx| {
                        if let Some(workspace) = workspace.upgrade() {
                            workspace.update(cx, |this, cx| this.open_about(cx));
                        }
                    }
                })));

        col().id("settings-root").size_full().track_focus(&self.focus).bg(rgb(PANEL())).text_color(rgb(TEXT())).text_sm().font_family(ui_font())
            .capture_key_down(cx.listener(|_, ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key == "escape" || (ev.keystroke.modifiers.secondary() && ev.keystroke.key == ",") {
                    w.remove_window();
                    cx.stop_propagation();
                }
            }))
            .child(div().id("settings-scroll").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.scroll)
                .child(col().w_full().p_4().gap_3()
                    .child(Self::section_title("General"))
                    .child(general)
                    .child(Self::section_title("Appearance"))
                    .child(appearance)
                    .child(Self::section_title("Integrations"))
                    .child(integrations)
                    .child(Self::section_title("Updates"))
                    .child(updates))
                .vertical_scrollbar(&self.scroll))
    }
}

pub fn open_window(workspace: WeakEntity<Workspace>, cx: &mut App) -> Option<AnyWindowHandle> {
    let bounds = Bounds::centered(None, size(px(540.), px(640.)), cx);
    cx.open_window(WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(480.), px(420.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Leviathan Settings".into()),
            ..Default::default()
        }),
        ..Default::default()
    }, |window, cx| {
        let view = cx.new(|cx| SettingsView::new(workspace, window, cx));
        cx.new(|cx| gpui_component::Root::new(view, window, cx))
    }).ok().map(Into::into)
}
