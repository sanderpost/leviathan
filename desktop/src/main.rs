#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use gpui::{prelude::*, *};
use gpui_component::{Root, Theme, ThemeMode};

mod workspace;
mod ui;
mod repo;
use workspace::Workspace;

fn main() {
    Application::new().with_assets(ui::Assets).run(|cx| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        }).detach();
        let bounds = Bounds::centered(None, size(px(1360.), px(850.)), cx);
        cx.open_window(WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(960.), px(620.))),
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
