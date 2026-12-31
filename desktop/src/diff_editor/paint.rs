//! GPUI painting helpers for the read-only diff editor.

use super::{bracket_color, guide_columns, guide_shows, leading_columns, Bracket, PairGuide, SideModel, TextSelection, TAB};
use crate::theme::*;
use crate::ui::mono_font;
use gpui::{prelude::*, *};

pub const CHAR_W: f32 = 7.2;

pub fn code_text(text: &str, spans: &[(std::ops::Range<usize>, HighlightStyle)]) -> Div {
    div().whitespace_nowrap().flex_none().font_family(mono_font())
        .text_size(px(12.)).line_height(px(DIFF_ROW))
        .child(StyledText::new(text.to_owned()).with_highlights(spans.iter().cloned()))
}

pub fn highlights_for_line(model: &SideModel, line_ix: usize, text: &str) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let mut out = Vec::new();
    if let Some(spans) = model.spans.get(line_ix) {
        for span in spans {
            if span.range.end <= text.len() {
                out.push((span.range.clone(), HighlightStyle { color: Some(span.color), ..Default::default() }));
            }
        }
    }
    for b in model.brackets.iter().filter(|b| b.line == line_ix) {
        if let Some(range) = char_byte_range(text, b.col) {
            out.push((range, HighlightStyle { color: Some(rgb(bracket_color(b.depth)).into()), ..Default::default() }));
        }
    }
    out
}

pub fn paint_guides(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    line: &str,
    carry: usize,
    line_ix: usize,
    guides: &[PairGuide],
    scroll_x: f32,
) {
    let (cols, _) = guide_columns(line, carry);
    let mut path = PathBuilder::stroke(px(1.));
    for col in cols {
        let x = bounds.origin.x + px(col as f32 * CHAR_W - scroll_x);
        path.move_to(point(x, bounds.origin.y));
        path.line_to(point(x, bounds.origin.y + bounds.size.height));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(mix(SURFACE(), TEXT(), 0.12)));
    }
    let blank_carry = carry_columns(line, carry);
    for guide in guides {
        if line_ix > guide.open_line && line_ix <= guide.close_line && guide_shows(line, guide.col, blank_carry) {
            let x = bounds.origin.x + px(guide.col as f32 * CHAR_W - scroll_x);
            let mut path = PathBuilder::stroke(px(1.));
            path.move_to(point(x, bounds.origin.y));
            path.line_to(point(x, bounds.origin.y + bounds.size.height));
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(bracket_color(guide.depth)));
            }
        }
    }
}

pub fn paint_selection(window: &mut Window, bounds: Bounds<Pixels>, from: usize, to: usize, scroll_x: f32) {
    if to <= from {
        return;
    }
    let x = bounds.origin.x + px(from as f32 * CHAR_W - scroll_x);
    let w = px((to - from) as f32 * CHAR_W);
    window.paint_quad(fill(
        Bounds { origin: point(x, bounds.origin.y), size: size(w, bounds.size.height) },
        rgba((ACCENT() << 8) | 0x55),
    ));
}

pub fn paint_hatch(window: &mut Window, bounds: Bounds<Pixels>) {
    window.paint_quad(fill(bounds, rgb(SURFACE())));
    window.paint_quad(fill(bounds, rgb(mix(SURFACE(), TEXT(), 0.04))));
    let step = 7.;
    let mut path = PathBuilder::stroke(px(1.));
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    let mut x = -h;
    while x < w {
        path.move_to(point(bounds.origin.x + px(x), bounds.origin.y + bounds.size.height));
        path.line_to(point(bounds.origin.x + px(x + h), bounds.origin.y));
        x += step;
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(mix(SURFACE(), TEXT(), 0.16)));
    }
}

fn carry_columns(line: &str, carry_levels: usize) -> usize {
    if line.trim().is_empty() { carry_levels * TAB } else { leading_columns(line) }
}

pub fn carry_indent(model: &SideModel, line_ix: usize) -> usize {
    let mut carry = 0;
    for (i, line) in model.lines.iter().enumerate() {
        let (_, next) = guide_columns(line, carry);
        if i == line_ix {
            return carry;
        }
        carry = next;
    }
    carry
}

pub fn selection_on_row(sel: TextSelection, model: &SideModel, row: usize) -> Option<(usize, usize)> {
    let line_ix = model.line_index_for_row(row)?;
    let chars = model.lines.get(line_ix)?.chars().count();
    sel.cols_on_row(row, chars)
}

fn char_byte_range(text: &str, col: usize) -> Option<std::ops::Range<usize>> {
    let mut start = None;
    for (i, (byte, _)) in text.char_indices().enumerate() {
        if i == col {
            start = Some(byte);
        }
        if i == col + 1 {
            return start.map(|s| s..byte);
        }
    }
    start.map(|s| s..text.len())
}

#[allow(dead_code)]
fn _tab() -> usize { TAB }

#[allow(dead_code)]
fn _bracket(_: &Bracket) {}
