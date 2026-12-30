#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#![recursion_limit = "512"]

use gpui::{prelude::*, *};
use gpui_component::{Root, Theme, ThemeMode};

mod avatars;
mod branch_tree;
mod columns;
mod merge;
mod pills;
mod prefs;
mod repo;
mod theme;
mod ui;
mod update;
mod wip_tree;
mod parity;
mod workspace;
use workspace::Workspace;

fn main() {
    update::start();
    Application::new().with_assets(ui::Assets).run(|cx| {
        gpui_component::init(cx);
        let prefs = prefs::load();
        Theme::change(if prefs.theme.resolved().is_dark() { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
        {
            let theme = Theme::global_mut(cx);
            theme.font_family = ui::ui_font().into();
            theme.mono_font_family = ui::mono_font().into();
            theme.font_size = px(13.);
            theme.mono_font_size = px(12.);
            theme.radius = px(4.);
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        }).detach();
        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        cx.open_window(WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(1080.), px(660.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Leviathan".into()),
                ..Default::default()
            }),
            ..Default::default()
        }, |window, cx| {
            let view = cx.new(|cx| Workspace::new(window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        }).expect("open Leviathan window");
        cx.activate(true);
    });
}
