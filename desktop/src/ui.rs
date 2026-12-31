#![allow(non_snake_case)]
use crate::theme::*;
use gpui::{prelude::*, *};
use gpui_component::{input::InputState, tooltip::Tooltip};
use std::borrow::Cow;

#[allow(unused_imports)]
pub use crate::theme::*;

// Back-compat aliases used throughout the desktop client.
pub fn BG() -> u32 { SURFACE() }
pub fn BLUE() -> u32 { ACCENT() }
pub fn GREEN() -> u32 { ADDED() }
pub fn RED() -> u32 { REMOVED() }
pub fn AMBER() -> u32 { MODIFIED() }

const EXTRA_ICONS: &[(&str, &str)] = &[
    ("icons/refresh-cw.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/></svg>"#),
    ("icons/arrow-clockwise.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-3-6.7"/><path d="M21 3v6h-6"/></svg>"#),
    ("icons/grid.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/></svg>"#),
    ("icons/arrow-down-circle.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 8v8"/><path d="m8 12 4 4 4-4"/></svg>"#),
    ("icons/arrow-up-circle.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16V8"/><path d="m8 12 4-4 4 4"/></svg>"#),
    ("icons/tray-down.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v10"/><path d="m8 9 4 4 4-4"/><path d="M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4"/></svg>"#),
    ("icons/tray-up.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 13V3"/><path d="m8 7 4-4 4 4"/><path d="M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4"/></svg>"#),
    ("icons/cloud-download.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 13v8l-4-4"/><path d="m12 21 4-4"/><path d="M4.393 15.269A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.436 8.284"/></svg>"#),
    ("icons/git-branch.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/></svg>"#),
    ("icons/git-pull-request.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="18" cy="18" r="3"/><circle cx="6" cy="6" r="3"/><path d="M13 6h3a2 2 0 0 1 2 2v7"/><line x1="6" x2="6" y1="9" y2="21"/></svg>"#),
    ("icons/git-compare.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="18" cy="18" r="3"/><circle cx="6" cy="6" r="3"/><path d="M13 6h3a2 2 0 0 1 2 2v7"/><path d="M11 18H8a2 2 0 0 1-2-2V9"/></svg>"#),
    ("icons/tag.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z"/><circle cx="7.5" cy="7.5" r=".5" fill="currentColor"/></svg>"#),
    ("icons/history.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/></svg>"#),
    ("icons/trash-2.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/></svg>"#),
    ("icons/folder.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z"/></svg>"#),
    ("icons/laptop.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 16V7a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v9m16 0H4m16 0 1.28 2.55a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45L4 16"/></svg>"#),
    ("icons/cloud.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/></svg>"#),
    ("icons/search.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>"#),
    ("icons/check.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>"#),
    ("icons/undo.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7v6h6"/><path d="M21 17a9 9 0 0 0-9-9 9 9 0 0 0-6.7 2.9L3 13"/></svg>"#),
    ("icons/redo.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 7v6h-6"/><path d="M3 17a9 9 0 0 1 9-9 9 9 0 0 1 6.7 2.9L21 13"/></svg>"#),
    ("icons/arrow-down.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14"/><path d="m19 12-7 7-7-7"/></svg>"#),
    ("icons/arrow-up.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5"/><path d="m5 12 7-7 7 7"/></svg>"#),
    ("icons/inbox.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="22 12 16 12 14 15 10 15 8 12 2 12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/></svg>"#),
    ("icons/settings.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>"#),
    ("icons/plus.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/><path d="M12 5v14"/></svg>"#),
    ("icons/x.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"#),
    ("icons/sort-asc.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 8 4-4 4 4"/><path d="M7 4v16"/><path d="M11 12h10"/><path d="M11 16h7"/><path d="M11 20h4"/></svg>"#),
    ("icons/sort-desc.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 16 4 4 4-4"/><path d="M7 20V4"/><path d="M11 4h10"/><path d="M11 8h7"/><path d="M11 12h4"/></svg>"#),
    ("icons/chevron-down.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"#),
    ("icons/list.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 6h13"/><path d="M8 12h13"/><path d="M8 18h13"/><path d="M3 6h.01"/><path d="M3 12h.01"/><path d="M3 18h.01"/></svg>"#),
    ("icons/list-tree.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12h-8"/><path d="M21 6H8"/><path d="M21 18h-8"/><path d="M3 6v4c0 1.1.9 2 2 2h3"/><path d="M3 10v6c0 1.1.9 2 2 2h3"/></svg>"#),
    ("icons/panel-left.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/></svg>"#),
    ("icons/ellipsis.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/></svg>"#),
    ("icons/wrench.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/></svg>"#),
    ("icons/bot.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="8" width="14" height="11" rx="2"/><path d="M12 8V5"/><circle cx="12" cy="4" r="1"/><circle cx="9" cy="13" r="1"/><circle cx="15" cy="13" r="1"/></svg>"#),
    ("icons/gear.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>"#),
    ("icons/list-hunk.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 8h10"/><path d="M7 12h10"/><path d="M7 16h6"/></svg>"#),
    ("icons/list-inline.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 6h13"/><path d="M8 12h13"/><path d="M8 18h13"/><path d="M3 6h.01"/><path d="M3 12h.01"/><path d="M3 18h.01"/></svg>"#),
    ("icons/split.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16"/></svg>"#),
    ("icons/pilcrow.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M13 4v16"/><path d="M17 4v16"/><path d="M19 4H9.5a4.5 4.5 0 0 0 0 9H13"/></svg>"#),
    ("icons/chevron-left.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m15 18-6-6 6-6"/></svg>"#),
    ("icons/chevron-right.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"#),
    ("icons/clock.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/></svg>"#),
    ("icons/user.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>"#),
    ("icons/message-circle.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M7.9 20A9 9 0 1 0 4 16.1L2 22Z"/></svg>"#),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, svg)) = EXTRA_ICONS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(svg.as_bytes())));
        }
        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = gpui_component_assets::Assets.list(path)?;
        for (p, _) in EXTRA_ICONS {
            if p.starts_with(path) {
                items.push((*p).into());
            }
        }
        Ok(items)
    }
}

pub struct DragLabel(pub String);

impl Render for DragLabel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        label(self.0.clone(), TEXT()).bg(rgb(PANEL())).px_2().py_1().rounded_md().border_1().border_color(rgb(LINE()))
    }
}

pub fn col() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}

pub fn row() -> Div {
    div().flex().items_center().min_w_0().gap_1()
}

pub fn bar() -> Div {
    row().flex_none().h(px(TOOLBAR_HEIGHT)).px_2().bg(rgb(PANEL())).border_b_1().border_color(rgb(LINE()))
}

pub fn label(text: impl Into<SharedString>, color: u32) -> Div {
    div().text_color(rgb(color)).truncate().child(text.into())
}

/// Untruncated text for sheets and menus. `label` uses `truncate()`, which sets
/// overflow hidden; in a column with no definite width that collapses the run to `…`.
pub fn plain(text: impl Into<SharedString>, color: u32) -> Div {
    div().text_color(rgb(color)).child(text.into())
}

pub fn heading(text: impl Into<SharedString>) -> Div {
    plain(text, DIM()).font_weight(FontWeight::SEMIBOLD).text_xs().mt_3().mb_1().px_2().flex_none().whitespace_nowrap()
}

pub fn icon(path: impl Into<SharedString>, size_px: f32, color: u32) -> Svg {
    svg().path(path.into()).size(px(size_px)).text_color(rgb(color)).flex_none()
}

pub fn icon_button<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>, tip: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    icon_button_enabled(cx, id, path, tip, true, click)
}

pub fn icon_button_enabled<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>, tip: impl Into<SharedString>,
    enabled: bool,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let tip = tip.into();
    let btn = div().id(id).flex().items_center().justify_center().flex_none().size(px(26.)).rounded_md()
        .text_color(rgb(if enabled { DIM() } else { DISABLED() }))
        .child(svg().path(path.into()).size(px(14.)).text_color(rgb(if enabled { DIM() } else { DISABLED() })))
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
    if enabled {
        btn.cursor_pointer()
            .hover(|s| s.bg(rgb(HOVER())).text_color(rgb(TEXT())))
            .on_click(cx.listener(move |this, _, w, cx| {
                cx.stop_propagation();
                click(this, w, cx);
                cx.notify();
            }))
    } else {
        btn.cursor_default()
    }
}

pub fn icon_button_sm<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>, tip: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    icon_button_sm_enabled(cx, id, path, tip, true, click)
}

pub fn icon_button_sm_enabled<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>, tip: impl Into<SharedString>,
    enabled: bool,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let tip = tip.into();
    let color = if enabled { DIM() } else { DISABLED() };
    let btn = div().id(id).flex().items_center().justify_center().flex_none().size(px(20.)).rounded_sm()
        .text_color(rgb(color))
        .child(svg().path(path.into()).size(px(12.)).text_color(rgb(color)))
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
    if enabled {
        btn.cursor_pointer()
            .hover(|s| s.bg(rgb(HOVER())).text_color(rgb(TEXT())))
            .on_click(cx.listener(move |this, _, w, cx| {
                cx.stop_propagation();
                click(this, w, cx);
                cx.notify();
            }))
    } else {
        btn.cursor_default()
    }
}

pub fn icon_text_button<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>,
    title: impl Into<SharedString>, tip: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    icon_text_button_enabled(cx, id, path, title, tip, true, click)
}

pub fn icon_text_button_enabled<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>,
    title: impl Into<SharedString>, tip: impl Into<SharedString>, enabled: bool,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let tip = tip.into();
    let btn = row().id(id).flex_none().h(px(26.)).px_2().gap_1p5().rounded_md()
        .text_sm().whitespace_nowrap().text_color(rgb(if enabled { TEXT() } else { DISABLED() }))
        .child(svg().path(path.into()).size(px(14.)).text_color(rgb(if enabled { DIM() } else { DISABLED() })).flex_none())
        .child(title.into())
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
    if enabled {
        btn.cursor_pointer()
            .hover(|s| s.bg(rgb(HOVER())))
            .on_click(cx.listener(move |this, _, w, cx| {
                cx.stop_propagation();
                click(this, w, cx);
                cx.notify();
            }))
    } else {
        btn.cursor_default()
    }
}

pub fn button<T: 'static>(
    cx: &Context<T>, title: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let title = title.into();
    div().id(title.clone()).flex_none().px_2().py_1().rounded_md()
        .text_sm().whitespace_nowrap().cursor_pointer().bg(rgb(HOVER())).text_color(rgb(TEXT()))
        .hover(|s| s.bg(rgb(ACTIVE())).text_color(rgb(TEXT())))
        .child(title).on_click(cx.listener(move |this, _, w, cx| {
            cx.stop_propagation();
            click(this, w, cx);
            cx.notify();
        }))
}

pub fn tree_indent(depth: usize, extra: f32) -> Div {
    div().flex_none().w(px(depth as f32 * 14. + extra)).h_full()
}

pub fn disclosure(expanded: bool) -> Svg {
    icon(if expanded { "icons/chevron-down.svg" } else { "icons/chevron-right.svg" }, 10., DIM())
}

pub fn mode_button<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, icon_path: impl Into<SharedString>, title: impl Into<SharedString>, active: bool,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let title = title.into();
    let color = if active { TEXT() } else { DIM() };
    div().id(id).flex().items_center().gap_1().flex_none().px_2p5().py_1().text_xs().whitespace_nowrap().cursor_pointer()
        .when(active, |s| s.bg(rgb(ACTIVE())).text_color(rgb(TEXT())).font_weight(FontWeight::SEMIBOLD))
        .when(!active, |s| s.text_color(rgb(DIM())))
        .hover(|s| s.bg(rgb(HOVER())).text_color(rgb(TEXT())))
        .child(icon(icon_path, 10., color))
        .child(title)
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, w, cx| {
            cx.stop_propagation();
            click(this, w, cx);
            cx.notify();
        }))
}

pub fn toolbar_chevron(id: impl Into<ElementId>) -> gpui_component::button::Button {
    use gpui_component::button::{Button, ButtonVariants};
    Button::new(id).icon(gpui_component::IconName::ChevronDown).ghost().compact()
}

pub fn toolbar_chevron_disabled<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, tip: impl Into<SharedString>,
) -> Stateful<Div> {
    icon_button_enabled(cx, id, "icons/chevron-down.svg", tip, false, |_, _, _| {})
}

pub fn ghost_button<T: 'static>(
    cx: &Context<T>, title: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let title = title.into();
    mac_button_chrome()
        .id(title.clone())
        .cursor_pointer()
        .child(title)
        .on_click(cx.listener(move |this, _, w, cx| {
            cx.stop_propagation();
            click(this, w, cx);
            cx.notify();
        }))
}

fn mac_button_chrome() -> Div {
    div().flex().items_center().gap_1().flex_none().h(px(22.)).px_2()
        .rounded_md().text_xs().whitespace_nowrap().text_color(rgb(TEXT()))
        .border_1().border_color(rgb(LINE())).bg(rgb(PANEL()))
        .hover(|s| s.bg(rgb(HOVER())))
}

pub fn input(cx: &mut App, w: &mut Window, hint: &str, value: &str, lines: usize) -> Entity<InputState> {
    cx.new(|cx| {
        let state = InputState::new(w, cx).placeholder(hint.to_owned());
        let state = if lines > 1 { state.multi_line(true).rows(lines) } else { state };
        state.default_value(value.to_owned())
    })
}

pub fn date(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%-d %b %Y %-I:%M %p").to_string())
        .unwrap_or_default()
}

pub fn short_day(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%-m/%-d").to_string())
        .unwrap_or_default()
}

pub fn ago(seconds: i64) -> String {
    let delta = chrono::Local::now().timestamp() - seconds;
    if delta.abs() < 45 { return "just now".into(); }
    let (n, unit) = if delta.abs() < 3600 { (delta.abs() / 60, "m") }
        else if delta.abs() < 86400 { (delta.abs() / 3600, "h") }
        else if delta.abs() < 86400 * 30 { (delta.abs() / 86400, "d") }
        else if delta.abs() < 86400 * 365 { (delta.abs() / (86400 * 30), "mo") }
        else { (delta.abs() / (86400 * 365), "y") };
    format!("{n}{unit} ago")
}

pub fn pill(text: impl Into<SharedString>, color: u32, filled: bool) -> Div {
    div().flex_none().px_1p5().h(px(PILL_HEIGHT)).rounded_sm().text_xs().border_1().border_color(rgb(color))
        .when(filled, |s| s.bg(rgb(mix(SURFACE(), color, 0.30))).text_color(rgb(TEXT())).font_weight(FontWeight::SEMIBOLD))
        .when(!filled, |s| s.bg(rgb(mix(SURFACE(), color, 0.16))).text_color(rgb(TEXT())))
        .child(text.into())
}

pub fn ui_font() -> &'static str {
    if cfg!(target_os = "macos") { ".SystemUIFont" }
    else if cfg!(target_os = "windows") { "Segoe UI" }
    else { "Inter" }
}

pub fn mono_font() -> &'static str {
    if cfg!(target_os = "macos") { "Menlo" }
    else if cfg!(target_os = "windows") { "Consolas" }
    else { "JetBrains Mono" }
}
