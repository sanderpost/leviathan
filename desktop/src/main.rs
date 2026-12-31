#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#![recursion_limit = "512"]

use gpui::{prelude::*, *};
use gpui_component::Root;

mod avatars;
mod branch_tree;
mod columns;
mod diff_editor;
mod lane_elbow;
mod merge;
mod pills;
mod prefs;
mod repo;
mod theme;
mod ui;
mod update;
mod wip_tree;
mod parity;
mod settings;
mod workspace;
use workspace::Workspace;

fn main() {
    update::start();
    Application::new().with_assets(ui::Assets).run(|cx| {
        gpui_component::init(cx);
        diff_editor::register_highlight_languages();
        prefs::load();
        workspace::apply_component_theme(cx);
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
