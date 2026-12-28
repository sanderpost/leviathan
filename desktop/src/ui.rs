use gpui::{prelude::*, *};
use gpui_component::{input::InputState, tooltip::Tooltip};
use std::borrow::Cow;

const EXTRA_ICONS: &[(&str, &str)] = &[
    ("icons/refresh-cw.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/></svg>"#),
    ("icons/cloud-download.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 13v8l-4-4"/><path d="m12 21 4-4"/><path d="M4.393 15.269A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.436 8.284"/></svg>"#),
    ("icons/git-branch.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/></svg>"#),
    ("icons/git-pull-request.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="18" cy="18" r="3"/><circle cx="6" cy="6" r="3"/><path d="M13 6h3a2 2 0 0 1 2 2v7"/><line x1="6" x2="6" y1="9" y2="21"/></svg>"#),
    ("icons/git-compare.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="18" cy="18" r="3"/><circle cx="6" cy="6" r="3"/><path d="M13 6h3a2 2 0 0 1 2 2v7"/><path d="M11 18H8a2 2 0 0 1-2-2V9"/></svg>"#),
    ("icons/tag.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z"/><circle cx="7.5" cy="7.5" r=".5" fill="currentColor"/></svg>"#),
    ("icons/history.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/></svg>"#),
    ("icons/trash-2.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/></svg>"#),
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

pub const BG: u32 = 0x11151d;
pub const PANEL: u32 = 0x191f2a;
pub const LINE: u32 = 0x2a3341;
pub const ACTIVE: u32 = 0x243f5d;
pub const TEXT: u32 = 0xdde5f2;
pub const DIM: u32 = 0x97a7bd;
pub const BLUE: u32 = 0x79baff;
pub const GREEN: u32 = 0x68deb1;
pub const RED: u32 = 0xff8996;
pub const AMBER: u32 = 0xf4c679;
pub const LANES: [u32; 8] = [0x1cbcdb, 0xed549e, 0xfaba29, 0x59cc6b, 0x9e73f5, 0xfa853d, 0x4d85fa, 0xeb4d4d];

pub fn lane(color: usize) -> u32 {
    LANES[color % LANES.len()]
}

pub struct DragLabel(pub String);

impl Render for DragLabel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        label(self.0.clone(), BLUE).bg(rgb(PANEL)).p_2().rounded_md()
    }
}

pub fn col() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}

pub fn row() -> Div {
    div().flex().items_center().min_w_0().gap_1()
}

pub fn bar() -> Div {
    row().flex_none().p_2().bg(rgb(PANEL)).border_b_1().border_color(rgb(LINE))
}

pub fn label(text: impl Into<SharedString>, color: u32) -> Div {
    div().text_color(rgb(color)).truncate().child(text.into())
}

pub fn heading(text: impl Into<SharedString>) -> Div {
    label(text, DIM).font_weight(FontWeight::SEMIBOLD).text_xs().mt_3().mb_1().px_2().flex_none()
}

pub fn icon(path: impl Into<SharedString>, size_px: f32, color: u32) -> Svg {
    svg().path(path.into()).size(px(size_px)).text_color(rgb(color)).flex_none()
}

pub fn icon_button<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>, tip: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let tip = tip.into();
    div().id(id).flex().items_center().justify_center().flex_none().size(px(28.)).rounded_md()
        .cursor_pointer().bg(rgb(LINE)).text_color(rgb(TEXT))
        .hover(|s| s.bg(rgb(ACTIVE)).text_color(rgb(0xffffff)))
        .child(svg().path(path.into()).size(px(15.)))
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
        .on_click(cx.listener(move |this, _, w, cx| {
            cx.stop_propagation();
            click(this, w, cx);
            cx.notify();
        }))
}

pub fn icon_button_sm<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>, tip: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let tip = tip.into();
    div().id(id).flex().items_center().justify_center().flex_none().size(px(22.)).rounded_sm()
        .cursor_pointer().text_color(rgb(DIM))
        .hover(|s| s.bg(rgb(ACTIVE)).text_color(rgb(0xffffff)))
        .child(svg().path(path.into()).size(px(13.)))
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
        .on_click(cx.listener(move |this, _, w, cx| {
            cx.stop_propagation();
            click(this, w, cx);
            cx.notify();
        }))
}

pub fn icon_text_button<T: 'static>(
    cx: &Context<T>, id: impl Into<ElementId>, path: impl Into<SharedString>,
    title: impl Into<SharedString>, tip: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let tip = tip.into();
    row().id(id).flex_none().h(px(28.)).px_2().gap_1p5().rounded_md()
        .text_sm().whitespace_nowrap().cursor_pointer().bg(rgb(LINE)).text_color(rgb(TEXT))
        .hover(|s| s.bg(rgb(ACTIVE)).text_color(rgb(0xffffff)))
        .child(svg().path(path.into()).size(px(14.)).flex_none())
        .child(title.into())
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
        .on_click(cx.listener(move |this, _, w, cx| {
            cx.stop_propagation();
            click(this, w, cx);
            cx.notify();
        }))
}

pub fn button<T: 'static>(
    cx: &Context<T>, title: impl Into<SharedString>,
    click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let title = title.into();
    div().id(title.clone()).flex_none().px_2().py_1().rounded_md()
        .text_sm().whitespace_nowrap().cursor_pointer().bg(rgb(LINE))
        .hover(|s| s.bg(rgb(ACTIVE)).text_color(rgb(0xffffff)))
        .child(title).on_click(cx.listener(move |this, _, w, cx| {
            cx.stop_propagation();
            click(this, w, cx);
            cx.notify();
        }))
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
        .map(|d| d.with_timezone(&chrono::Local).format("%d %b %Y %H:%M").to_string())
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
    div().flex_none().px_1().rounded_sm().text_xs().border_1().border_color(rgb(color))
        .when(filled, |s| s.bg(rgb(color)).text_color(rgb(0x0b1220)))
        .when(!filled, |s| s.text_color(rgb(color)))
        .child(text.into())
}
