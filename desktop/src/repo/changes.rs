use super::*;
use crate::wip_tree;
use menus;
use gpui_component::{
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    menu::DropdownMenu,
    IconNamed, Sizable,
};
use crate::diff_editor::{self, paint, EditorModel, Pos, Side, TextSelection};
use leviathan_core::highlight::SyntaxSpan;
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Clone, PartialEq)]
pub(super) enum Source {
    Work(bool),
    Commit(String),
    Compare(String, String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    Header(usize),
    Unified(usize, usize),
    Pair(usize, Option<usize>, Option<usize>),
}

pub(super) struct Patch {
    pub source: Source,
    pub file: diff::FileDiff,
    pub version: u64,
    rows: Vec<Line>,
    content_chars: usize,
    left_widest: usize,
    right_widest: usize,
    max_old: u32,
    max_new: u32,
    show_old: bool,
    show_new: bool,
    selection: BTreeSet<(usize, usize)>,
    anchor: Option<(usize, usize)>,
    pub editor: EditorModel,
    pub text_sel: Option<TextSelection>,
    pub text_drag: bool,
}

// The core applies line and hunk indices to a fresh patch. Don't apply them to
// a different patch if the user edited the file while a dialog was open.
pub(super) fn version(file: &diff::FileDiff) -> u64 {
    let mut hash = DefaultHasher::new();
    file.path.hash(&mut hash);
    file.status.hash(&mut hash);
    for hunk in &file.hunks {
        hunk.header.hash(&mut hash);
        for line in &hunk.lines {
            line.origin.hash(&mut hash);
            line.content.hash(&mut hash);
        }
    }
    hash.finish()
}

impl Patch {
    fn new(file: diff::FileDiff, source: Source, split: bool) -> Self {
        Self::build(file, source, split, true)
    }

    fn build(file: diff::FileDiff, source: Source, split: bool, highlight: bool) -> Self {
        let mut rows = vec![];
        let mut left_widest = 0;
        let mut right_widest = 0;
        let mut max = 0;
        for (h, hunk) in file.hunks.iter().enumerate() {
            rows.push(Line::Header(h));
            let lines = &hunk.lines;
            let mut i = 0;
            while i < lines.len() {
                let start = rows.len();
                if !split {
                    rows.push(Line::Unified(h, i));
                    i += 1;
                } else if matches!(lines[i].origin.as_str(), "+" | "-") {
                    let left = i;
                    while i < lines.len() && lines[i].origin == "-" { i += 1; }
                    let right = i;
                    while i < lines.len() && lines[i].origin == "+" { i += 1; }
                    for j in 0..(right - left).max(i - right) {
                        rows.push(Line::Pair(h, (left + j < right).then_some(left + j), (right + j < i).then_some(right + j)));
                    }
                } else {
                    rows.push(Line::Pair(h, Some(i), Some(i)));
                    i += 1;
                }
                for row in &rows[start..] {
                    match *row {
                        Line::Unified(_, a) => {
                            let width = lines[a].content.len();
                            if width > max { max = width; }
                        }
                        Line::Pair(_, a, b) => {
                            if let Some(k) = a { left_widest = left_widest.max(lines[k].content.len()); }
                            if let Some(k) = b { right_widest = right_widest.max(lines[k].content.len()); }
                            let width = left_widest.max(right_widest);
                            if width > max { max = width; }
                        }
                        Line::Header(_) => {}
                    }
                }
            }
        }
        let lines = file.hunks.iter().flat_map(|h| &h.lines);
        let mut max_old = 0;
        let mut max_new = 0;
        let mut show_old = false;
        let mut show_new = false;
        for line in lines {
            if let Some(n) = line.old_no { show_old = true; max_old = max_old.max(n); }
            if let Some(n) = line.new_no { show_new = true; max_new = max_new.max(n); }
        }
        let editor = EditorModel::build(&file, split, highlight);
        Self { version: version(&file), file, source, rows, content_chars: max, left_widest, right_widest,
            max_old, max_new, show_old, show_new, selection: BTreeSet::new(), anchor: None,
            editor, text_sel: None, text_drag: false }
    }

    fn display_lines(&self, side: Side) -> Vec<Option<String>> {
        let model = self.editor.side(side);
        (0..self.rows.len()).map(|row| {
            model.line_index_for_row(row).and_then(|i| model.lines.get(i).cloned())
        }).collect()
    }

    fn copy_text(&self) -> Option<String> {
        let sel = self.text_sel.filter(|s| !s.is_empty())?;
        Some(diff_editor::extract(&self.display_lines(sel.side), sel))
    }

    fn select(&mut self, h: usize, i: usize, shift: bool) {
        if let Some((prev, anchor)) = self.anchor && shift && h == prev {
            for j in i.min(anchor)..=i.max(anchor) {
                if matches!(self.file.hunks[h].lines[j].origin.as_str(), "-" | "+") {
                    self.selection.insert((h, j));
                }
            }
        } else {
            if self.anchor.is_some_and(|(prev, _)| prev != h) { self.selection.clear(); }
            if !self.selection.insert((h, i)) { self.selection.remove(&(h, i)); }
            self.anchor = Some((h, i));
        }
    }
}

pub(super) fn code(text: &str, spans: Option<&[SyntaxSpan]>) -> Div {
    let mut offset = 0;
    let highlights = spans.unwrap_or_default().iter().filter_map(|span| {
        let start = offset;
        offset += span.text.len();
        let colors = [TEXT(), DIM(), ADDED(), MODIFIED(), 0xf497aa, ACCENT(), RENAMED(), 0x68dbe5, REMOVED(), MODIFIED()];
        (span.cat != 0 && offset <= text.len()).then(|| (start..offset, HighlightStyle {
            color: Some(rgb(*colors.get(span.cat as usize).unwrap_or(&TEXT())).into()),
            ..Default::default()
        }))
    });
    div().whitespace_nowrap().flex_none().font_family(mono_font())
        .text_size(px(12.)).line_height(px(DIFF_ROW))
        .child(StyledText::new(text.to_owned()).with_highlights(highlights))
}

impl Repo {
    pub(super) fn show_patch(&mut self, source: Source, path: String, w: &Window, cx: &mut Context<Self>) {
        self.load_patch(source, path, false, w, cx);
    }

    pub(super) fn reload_patch(&mut self, source: Source, path: String, w: &Window, cx: &mut Context<Self>) {
        self.load_patch(source, path, true, w, cx);
    }

    fn load_patch(&mut self, source: Source, path: String, keep_scroll: bool, w: &Window, cx: &mut Context<Self>) {
        let (hl, ignore, full, split) = (self.highlight, self.ignore, self.full, self.split);
        self.read("Loading diff", w, cx, move |repo| {
            let file = match &source {
                Source::Work(staged) => diff::workdir_diff(repo, &path, *staged, hl, ignore, full),
                Source::Commit(id) => diff::commit_file_diff(repo, id, &path, hl, ignore, full),
                Source::Compare(from, to) => diff::compare_file_diff(repo, from, to, &path, hl, ignore, full),
            }?;
            Ok(Patch::build(file, source, split, hl))
        }, move |s, mut patch, _, _| {
            if let Some(previous) = &mut s.patch
                && previous.source == patch.source && previous.version == patch.version {
                patch.selection = std::mem::take(&mut previous.selection);
                patch.anchor = previous.anchor;
                patch.text_sel = previous.text_sel;
            }
            let same_file = s.patch.as_ref().is_some_and(|p| p.file.path == patch.file.path);
            let rows = patch.rows.len();
            s.patch = Some(patch);
            s.screen = Screen::Main;
            if s.diff_scroll.item_count() != rows { s.diff_scroll.reset(rows); }
            if !keep_scroll || !same_file {
                s.diff_scroll_x = 0.;
                s.diff_scroll.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.) });
            }
        });
    }

    fn number_col_width(max_no: u32) -> f32 {
        let digits = max_no.max(1).to_string().len().max(2) as f32;
        (digits * 7.4 + 8.).round()
    }

    fn number_cell(n: Option<u32>, width: f32) -> Div {
        div().w(px(width)).flex_none().h_full().pr_1()
            .font_family(mono_font()).text_size(px(12.)).line_height(px(DIFF_ROW)).text_right().whitespace_nowrap()
            .text_color(rgb(DIM()))
            .child(n.map(|n| n.to_string()).unwrap_or_default())
    }

    fn code_shift(scroll_x: f32) -> Div {
        div().flex_none().ml(px(-scroll_x))
    }

    fn side_of(side: Option<bool>) -> Side {
        match side { Some(true) => Side::Right, Some(false) => Side::Left, None => Side::Unified }
    }

    fn side_key(side: Side) -> u8 {
        match side { Side::Unified => 0, Side::Left => 1, Side::Right => 2 }
    }

    fn patch_line(&self, patch: &Patch, row_ix: usize, h: usize, i: usize, side: Option<bool>, cx: &Context<Self>) -> Stateful<Div> {
        let line = &patch.file.hunks[h].lines[i];
        let (color, bg) = match line.origin.as_str() {
            "+" => (ADDED(), ADDED_BG()),
            "-" => (REMOVED(), REMOVED_BG()),
            _ => (DIM(), SURFACE()),
        };
        let edit = matches!(patch.source, Source::Work(_)) && !self.ignore && !self.full
            && self.reading.is_none() && color != DIM();
        let selected = patch.selection.contains(&(h, i));
        let old_w = Self::number_col_width(patch.max_old.max(patch.max_new));
        let new_w = old_w;
        let mut gutter = row().flex_none().h_full().pl_1().gap_1();
        match side {
            None => {
                if patch.show_old { gutter = gutter.child(Self::number_cell(line.old_no, old_w)); }
                if patch.show_new { gutter = gutter.child(Self::number_cell(line.new_no, new_w)); }
                gutter = gutter.child(div().w(px(12.)).flex_none().h_full()
                    .font_family(mono_font()).text_size(px(12.)).line_height(px(DIFF_ROW)).text_color(rgb(color))
                    .child(if line.origin == "\\" { String::new() } else { line.origin.clone() }));
            }
            Some(new) => {
                gutter = gutter.child(Self::number_cell(if new { line.new_no } else { line.old_no }, old_w));
            }
        }
        let editor_side = Self::side_of(side);
        let model = patch.editor.side(editor_side);
        let line_ix = model.line_index_for_row(row_ix);
        let text = line_ix.and_then(|ix| model.lines.get(ix).cloned())
            .unwrap_or_else(|| diff_editor::expand_tabs(line.content.trim_end_matches(['\n', '\r'])));
        let highlights = if self.highlight {
            line_ix.map(|ix| paint::highlights_for_line(model, ix, &text)).unwrap_or_default()
        } else {
            Vec::new()
        };
        let fallback = (!self.highlight).then(|| line.spans.as_deref()).flatten();
        let scroll_x = self.diff_scroll_x;
        let bounds_map = self.diff_code_bounds.clone();
        let side_key = Self::side_key(editor_side);
        let text_sel = patch.text_sel.filter(|s| s.side == editor_side);
        let sel_chars = line_ix.and_then(|ix| model.lines.get(ix).map(|line| line.chars().count()));
        let carry = line_ix.map(|ix| paint::carry_indent(model, ix)).unwrap_or(0);
        let guides = model.guides.clone();
        let line_for_paint = text.clone();
        let overlay = canvas(move |bounds, _, _| {
            bounds_map.borrow_mut().insert((row_ix, side_key), bounds);
        }, move |bounds, _, window, _| {
            paint::paint_guides(window, bounds, &line_for_paint, carry, line_ix.unwrap_or(0), &guides, scroll_x);
            if let (Some(sel), Some(chars)) = (text_sel, sel_chars) {
                if let Some((x, width)) = paint::selection_on_row(
                    sel, row_ix, chars, f32::from(bounds.size.width), scroll_x,
                ) {
                    paint::paint_selection(window, bounds, x, width);
                }
            }
        }).absolute().size_full();
        let code = if highlights.is_empty() {
            code(&text, fallback)
        } else {
            paint::code_text(&text, &highlights)
        };
        let side_id = match side { Some(true) => "right", Some(false) => "left", None => "unified" };
        let chars = text.chars().count();
        row().id(SharedString::from(format!("{side_id}:{h}:{i}")))
            .h(px(DIFF_ROW)).flex_1().min_w_0().overflow_hidden()
            .bg(rgb(if selected { mix(SURFACE(), ACCENT(), 0.22) } else { bg }))
            .child(gutter)
            .child(row().id(SharedString::from(format!("code:{side_id}:{h}:{i}")))
                .relative().flex_1().min_w_0().h_full().overflow_hidden().pl_1().cursor_text()
                .child(overlay)
                .child(Self::code_shift(self.diff_scroll_x).child(code))
                .on_mouse_down(MouseButton::Left, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.begin_text_select(row_ix, editor_side, chars, e, cx);
                    cx.stop_propagation();
                }))
                .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                    s.drag_text_select(row_ix, editor_side, chars, e, cx);
                })))
            .when(edit, |s| s.cursor_pointer().on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                if s.patch.as_ref().is_some_and(|p| p.text_sel.is_some_and(|sel| !sel.is_empty())) { return; }
                if let Some(p) = &mut s.patch { p.select(h, i, e.modifiers().shift); }
                cx.notify();
            })))
    }

    fn split_filler() -> impl IntoElement {
        canvas(|_, _, _| (), |bounds, _, window, _| paint::paint_hatch(window, bounds))
            .flex_1().min_w_0().h(px(DIFF_ROW)).overflow_hidden()
    }

    fn begin_text_select(&mut self, row: usize, side: Side, chars: usize, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let col = self.column_from_event(row, side, chars, e.position);
        if let Some(p) = &mut self.patch {
            p.text_sel = Some(TextSelection { side, anchor: Pos { row, col }, head: Pos { row, col } });
            p.text_drag = true;
        }
        cx.notify();
    }

    fn drag_text_select(&mut self, row: usize, side: Side, chars: usize, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(p) = &self.patch else { return };
        if !p.text_drag || p.text_sel.is_none_or(|s| s.side != side) { return; }
        let col = self.column_from_event(row, side, chars, e.position);
        if let Some(p) = &mut self.patch {
            if let Some(sel) = &mut p.text_sel { sel.head = Pos { row, col }; }
        }
        cx.notify();
    }

    fn column_from_event(&self, row: usize, side: Side, chars: usize, position: Point<Pixels>) -> usize {
        let key = (row, Self::side_key(side));
        let local_x = self.diff_code_bounds.borrow().get(&key)
            .map(|b| f32::from(position.x - b.origin.x) + self.diff_scroll_x)
            .unwrap_or(0.);
        diff_editor::column_at(local_x, paint::CHAR_W, chars)
    }

    pub(super) fn copy_diff_selection(&self, cx: &mut Context<Self>) -> bool {
        let Some(text) = self.patch.as_ref().and_then(Patch::copy_text) else { return false };
        if text.is_empty() { return false; }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }

    fn patch_row(&self, p: &Patch, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let mut item = row().id(i).h(px(DIFF_ROW)).gap_0().w_full().overflow_hidden();
        if !self.find_query.is_empty() && row_matches(p, i, &self.find_query) {
            item = item.bg(rgb(mix(SURFACE(), ACCENT(), 0.22)));
        }
        match p.rows[i] {
            Line::Header(h) => {
                item = item.h(px(26.)).bg(rgb(HUNK_BG()));
                if let Source::Work(staged) = p.source && !self.ignore && !self.full && self.reading.is_none() {
                    let file = p.file.path.clone();
                    let hunk = h as u64;
                    let lines: Vec<_> = p.selection.iter().filter_map(|&(a, b)| (a == h).then_some(b as u64)).collect();
                    let selected = !lines.is_empty();
                    let stage = match (staged, selected) {
                        (true, true) => Git::LinesUnstage { file: file.clone(), hunk, lines: lines.clone() },
                        (true, false) => Git::HunkUnstage { file: file.clone(), hunk },
                        (false, true) => Git::LinesStage { file: file.clone(), hunk, lines: lines.clone() },
                        (false, false) => Git::HunkStage { file: file.clone(), hunk },
                    };
                    let title = match (staged, selected) {
                        (true, true) => "Unstage lines", (false, true) => "Stage lines",
                        (true, false) => "Unstage hunk", (false, false) => "Stage hunk",
                    };
                    item = item.child(self.action(cx, title, stage).text_color(rgb(GREEN())));
                    if !staged && (p.file.status != "untracked" || selected) {
                        item = item.child(if selected {
                            self.action(cx, "Discard lines", Git::LinesDiscard { file, hunk, lines })
                        } else {
                            self.action(cx, "Discard hunk", Git::HunkDiscard { file, hunk })
                        }.text_color(rgb(RED())));
                    }
                }
                item.child(label(p.file.hunks[h].header.clone(), BLUE()).px_2())
            }
            Line::Unified(h, j) => item.child(self.patch_line(p, i, h, j, None, cx)),
            Line::Pair(h, a, b) => {
                item = item.child(if let Some(j) = a { self.patch_line(p, i, h, j, Some(false), cx).into_any_element() }
                    else { Self::split_filler().into_any_element() });
                item = item.child(div().w(px(1.)).h(px(DIFF_ROW)).flex_none().bg(rgb(LINE())));
                item.child(if let Some(j) = b { self.patch_line(p, i, h, j, Some(true), cx).into_any_element() }
                    else { Self::split_filler().into_any_element() })
            }
        }
    }

    fn mode_segment(cx: &Context<Self>, id: &'static str, title: &'static str, on: bool,
        click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static) -> Stateful<Div> {
        div().id(id).flex_none().px_3().py_1().rounded_md()
            .text_sm().whitespace_nowrap().cursor_pointer()
            .bg(rgb(if on { ACTIVE() } else { PANEL() }))
            .text_color(rgb(if on { TEXT() } else { DIM() }))
            .hover(|s| s.bg(rgb(ACTIVE())).text_color(rgb(TEXT())))
            .child(title)
            .on_click(cx.listener(move |this, _, w, cx| {
                cx.stop_propagation();
                click(this, w, cx);
                cx.notify();
            }))
    }

    fn icon_toggle(cx: &Context<Self>, id: &'static str, path: &'static str, tip: &'static str, on: bool,
        click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static) -> Stateful<Div> {
        let tip = tip.to_string();
        div().id(id).flex().items_center().justify_center().flex_none().size(px(26.)).rounded_md()
            .cursor_pointer()
            .bg(rgb(if on { ACTIVE() } else { PANEL() }))
            .hover(|s| s.bg(rgb(HOVER())))
            .child(svg().path(path).size(px(14.)).text_color(rgb(if on { ACCENT() } else { DIM() })))
            .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
            .on_click(cx.listener(move |this, _, w, cx| {
                cx.stop_propagation();
                click(this, w, cx);
                cx.notify();
            }))
    }

    pub(super) fn file_mode_bar(&self, file: &str, mode: &'static str, cx: &Context<Self>) -> Div {
        let blame = file.to_string();
        let history = file.to_string();
        let diff = file.to_string();
        let hunk_on = !self.split && !self.full;
        let inline_on = !self.split && self.full;
        let split_on = self.split;
        let mut bar = bar()
            .child(div().flex_1())
            .child(row().gap_0p5().p_0p5().rounded_md().bg(rgb(HOVER()))
                .child(Self::mode_segment(cx, "mode-blame", "Blame", mode == "blame", move |s, w, cx| s.blame(blame.clone(), w, cx)))
                .child(Self::mode_segment(cx, "mode-diff", "Diff View", mode == "diff", move |s, w, cx| {
                    if let Some(p) = &s.patch {
                        s.show_patch(p.source.clone(), p.file.path.clone(), w, cx);
                        return;
                    }
                    let file = diff.clone();
                    if s.data.as_ref().is_some_and(|d| d.status.unstaged.iter().any(|f| f.path == file)) {
                        s.show_patch(Source::Work(false), file, w, cx);
                    } else if s.data.as_ref().is_some_and(|d| d.status.staged.iter().any(|f| f.path == file)) {
                        s.show_patch(Source::Work(true), file, w, cx);
                    } else {
                        let id = s.selected_id.clone()
                            .or_else(|| s.data.as_ref().and_then(|d| d.status.head_id.clone()))
                            .unwrap_or_else(|| "HEAD".into());
                        s.show_patch(Source::Commit(id), file, w, cx);
                    }
                }))
                .child(Self::mode_segment(cx, "mode-history", "History", mode == "history", move |s, w, cx| s.file_history(history.clone(), w, cx))))
            .child(div().flex_1().flex().justify_end().gap_1());
        if mode != "blame" {
            bar = bar.child(row().gap_0p5().p_0p5().rounded_md().bg(rgb(HOVER()))
                .child(Self::icon_toggle(cx, "layout-hunk", "icons/list-hunk.svg", "Hunk — show changes with surrounding context", hunk_on, |s, w, cx| Self::set_layout(s, false, false, w, cx)))
                .child(Self::icon_toggle(cx, "layout-inline", "icons/list-inline.svg", "Inline — show the full file in one column", inline_on, |s, w, cx| Self::set_layout(s, false, true, w, cx)))
                .child(Self::icon_toggle(cx, "layout-split", "icons/split.svg", "Split — compare full files side by side", split_on, |s, w, cx| Self::set_layout(s, true, true, w, cx))));
        }
        if mode == "diff" {
            bar = bar.child(Self::icon_toggle(cx, "ignore-space", "icons/pilcrow.svg",
                if self.ignore { "Show whitespace changes" } else { "Ignore whitespace changes" },
                self.ignore, |s, w, cx| {
                    s.ignore = !s.ignore;
                    if let Some(p) = &s.patch { s.show_patch(p.source.clone(), p.file.path.clone(), w, cx); }
                }));
        }
        bar
    }

    fn set_layout(s: &mut Self, split: bool, full: bool, w: &mut Window, cx: &mut Context<Self>) {
        s.split = split;
        s.full = full || split;
        s.diff_scroll_x = 0.;
        if let Some(p) = &s.patch { s.show_patch(p.source.clone(), p.file.path.clone(), w, cx); }
    }

    fn max_diff_scroll(patch: &Patch, split: bool) -> f32 {
        let chars = if split { patch.left_widest.max(patch.right_widest) } else { patch.content_chars };
        (chars as f32 * 7.3 + 24.).max(0.)
    }

    pub(super) fn diff_view(&self, patch: &Patch, cx: &Context<Self>) -> Div {
        let file = &patch.file;
        let path = file.path.clone();
        let (mark_color, mark) = Self::status_mark(&file.status);
        let lfs = file.hunks.iter().flat_map(|h| &h.lines).any(|l| l.content.starts_with("version https://git-lfs.github.com/spec/"));
        let max_scroll = Self::max_diff_scroll(patch, self.split);
        col().flex_1().overflow_hidden()
            .child(bar()
                .child(row().id("back-graph").flex_none().h(px(24.)).px_2().gap_1().rounded_full()
                    .border_1().border_color(rgb(LINE())).cursor_pointer()
                    .hover(|s| s.bg(rgb(HOVER())))
                    .child(svg().path("icons/chevron-left.svg").size(px(13.)).text_color(rgb(DIM())))
                    .child(label("Graph", TEXT()).text_sm())
                    .on_click(cx.listener(|s, _, w, _| s.back(w))))
                .child(label(mark, mark_color).w(px(12.)).text_xs())
                .child(label(path.clone(), TEXT()).font_family(mono_font()))
                .when_some(file.old_path.clone(), |s, old| s.child(label(format!("← {old}"), DIM()).text_xs()))
                .child(label(format!("+{}", file.additions), ADDED()))
                .child(label(format!("−{}", file.deletions), REMOVED()))
                .child(div().flex_1())
                .when(matches!(patch.source, Source::Work(false)), |s| {
                    let file = file.path.clone();
                    s.child(button(cx, "Stage File", move |s, w, cx| s.run("Stage", Git::Stage { files: vec![file.clone()] }, w, cx)))
                })
                .when(matches!(patch.source, Source::Work(true)), |s| {
                    let file = file.path.clone();
                    s.child(button(cx, "Unstage File", move |s, w, cx| s.run("Unstage", Git::Unstage { files: vec![file.clone()] }, w, cx)))
                })
                .child(icon_button(cx, "close-diff", "icons/x.svg", "Close (Esc)", |s, w, _| s.back(w))))
            .child(self.file_mode_bar(&path, "diff", cx))
            .when(self.find_open || !self.find_query.is_empty(), |s| s.child(bar().id("diff-find")
                .child(Input::new(&self.find).w(px(220.)))
                .when(!self.find_query.is_empty(), |s| s.child(label(format!("{} matches", patch_matches(patch, &self.find_query)), ACCENT()).text_xs()))))
            .when(lfs, |s| s.child(label("Git LFS pointer", AMBER()).p_2()))
            .when(file.truncated, |s| s.child(label("Large diff truncated", AMBER()).p_2()))
            .when(patch.rows.is_empty(), |s| s.child(label(if file.binary { "Binary file" } else { "No text changes" }, DIM()).p_3()))
            .when(matches!(patch.source, Source::Work(_)), |s| s.child(label(if self.ignore || self.full {
                "Disable Full file and Ignore space to edit individual changes."
            } else { "Click changed lines to select · Shift-click for a range" }, DIM()).text_xs().p_1()))
            .child(col().id("diff-body").flex_1().min_h_0().overflow_hidden()
                .on_scroll_wheel(cx.listener(move |s, e: &ScrollWheelEvent, _, cx| {
                    let delta = e.delta.pixel_delta(px(DIFF_ROW));
                    let dx = if e.modifiers.shift { delta.y } else { delta.x };
                    if dx == px(0.) { return; }
                    let next = (s.diff_scroll_x - f32::from(dx)).clamp(0., max_scroll);
                    if next != s.diff_scroll_x {
                        s.diff_scroll_x = next;
                        cx.notify();
                    }
                    cx.stop_propagation();
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| {
                    if let Some(p) = &mut s.patch { p.text_drag = false; }
                    cx.notify();
                }))
                .child(list(self.diff_scroll.clone(), cx.processor(|s, ix: usize, _, cx| {
                    let Some(p) = s.patch.as_ref() else { return div().into_any_element() };
                    if ix >= p.rows.len() { return div().into_any_element(); }
                    s.patch_row(p, ix, cx).into_any_element()
                })).w_full().h_full()))
    }

    fn composer(&self, state: &status::StatusInfo, cx: &Context<Self>) -> Div {
        let len = self.summary.read(cx).value().chars().count();
        let staged = state.staged.len();
        let can = self.amend || (staged > 0 && !self.summary.read(cx).value().trim().is_empty());
        let commit_label = if self.amend { "Amend Commit".to_string() }
            else if staged == 0 { "Stage changes to commit".to_string() }
            else { format!("Commit {staged} file{}", if staged == 1 { "" } else { "s" }) };
        let signed = self.sign.unwrap_or(state.gpg_sign.unwrap_or(false));
        let entity = cx.entity();
        let options = {
            let entity = entity.clone();
            Button::new("commit-options").icon(gpui_component::IconName::Ellipsis).ghost().compact()
                .tooltip("Commit options (hooks, GPG/SSH signing)")
                .dropdown_menu_with_anchor(Corner::TopRight, move |menu, _, cx| {
                    let repo = entity.clone();
                    entity.read(cx).commit_options_menu(menu, repo)
                })
        };
        col().p_3().gap_2().flex_none().border_t_1().border_color(rgb(LINE())).bg(rgb(PANEL()))
            .child(row()
                .child(label("Commit", TEXT()).font_weight(FontWeight::SEMIBOLD))
                .when(signed, |s| s.child(label("signed", ADDED()).text_xs()))
                .when(self.no_verify, |s| s.child(label("no-verify", MODIFIED()).text_xs()))
                .child(div().flex_1())
                .child({
                    let entity = entity.clone();
                    Checkbox::new("amend").label("Amend").checked(self.amend).on_click(move |checked, window, cx| {
                        let checked = *checked;
                        let entity = entity.clone();
                        let handle = window.window_handle();
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, cx| {
                                let _ = entity.update(cx, |this, cx| {
                                    if !checked { this.amend = false; }
                                    else if this.message(cx).is_empty() {
                                        this.read("Reading HEAD", window, cx, |r| Ok(r.head()?.peel_to_commit()?.message().unwrap_or("").to_owned()),
                                            |s, message, w, cx| {
                                                if s.message(cx).is_empty() { s.set_message(&message, w, cx); }
                                                s.amend = true;
                                            });
                                    } else { this.amend = true; }
                                    cx.notify();
                                });
                            });
                        });
                    })
                })
                .child(options))
            .child(row().child(Input::new(&self.summary).flex_1())
                .child(label(format!("{}", 72i32 - len as i32), if len > 72 { REMOVED() } else { DIM() }).flex_none().text_xs()))
            .child(Input::new(&self.description).h(px(70.)))
            .child(row().gap_2()
                .child(button(cx, commit_label, move |s, w, cx| { if can { s.commit(false, w, cx); } })
                    .bg(rgb(if can { mix(SURFACE(), ADDED(), 0.55) } else { HOVER() })).flex_1()
                    .when(!can, |s| s.text_color(rgb(DISABLED())).cursor_default()))
                .child(icon_button_enabled(cx, "commit-push", gpui_component::IconName::ArrowUp.path(), "Commit & Push (⇧⌘↩)", can && state.branch.is_some(), move |s, w, cx| {
                    if can && s.data.as_ref().and_then(|d| d.status.branch.as_ref()).is_some() { s.commit(true, w, cx); }
                })))
    }

    fn status_mark(status: &str) -> (u32, &'static str) {
        match status {
            "added" | "untracked" => (ADDED(), "+"),
            "deleted" => (REMOVED(), "−"),
            "renamed" | "copied" => (RENAMED(), "→"),
            "conflicted" => (REMOVED(), "!"),
            _ => (MODIFIED(), "●"),
        }
    }

    fn wip_rows(&self) -> Vec<WipRow> {
        let Some(st) = self.data.as_ref().map(|d| &d.status) else { return vec![] };
        let mut rows = Vec::new();
        if !st.conflicted.is_empty() {
            rows.push(WipRow::Header { title: "Conflicts", count: st.conflicted.len(), staged: false, conflict: true });
            for f in wip_tree::sort_files(&st.conflicted, self.wip_sort_desc) {
                rows.push(WipRow::File { file: f, staged: false, conflict: true, depth: 0 });
            }
        }
        rows.extend(self.section_rows("Unstaged Files", &st.unstaged, false, self.unstaged_open, self.collapsed_unstaged.as_ref()));
        rows.extend(self.section_rows("Staged Files", &st.staged, true, self.staged_open, self.collapsed_staged.as_ref()));
        rows
    }

    fn section_rows(&self, title: &'static str, files: &[status::FileEntry], staged: bool, open: bool, collapsed: Option<&HashSet<String>>) -> Vec<WipRow> {
        let mut rows = vec![WipRow::Header { title, count: files.len(), staged, conflict: false }];
        if !open { return rows; }
        let sorted = wip_tree::sort_files(files, self.wip_sort_desc);
        if self.wip_tree_mode {
            let root = wip_tree::build(&sorted, self.wip_sort_desc);
            let folder_ids = wip_tree::folder_ids(&root);
            let collapsed = collapsed.cloned().unwrap_or_else(|| wip_tree::default_collapsed(&root, files.len()));
            if !folder_ids.is_empty() {
                let all_collapsed = folder_ids.iter().all(|id| collapsed.contains(id));
                rows.push(WipRow::Expand { staged, all_collapsed });
            }
            for row in wip_tree::visible_rows(&root, &collapsed) {
                match row {
                    wip_tree::VisibleRow::Folder { path, name, depth, expanded, file_count } => {
                        rows.push(WipRow::Folder { path, name, depth, expanded, file_count, staged });
                    }
                    wip_tree::VisibleRow::File { file, depth } => rows.push(WipRow::File { file, staged, conflict: false, depth }),
                }
            }
        } else {
            for file in sorted {
                rows.push(WipRow::File { file, staged, conflict: false, depth: 0 });
            }
        }
        rows
    }

    fn folder_paths(&self, prefix: &str, staged: bool) -> Vec<String> {
        let Some(data) = &self.data else { return vec![] };
        let files = if staged { &data.status.staged } else { &data.status.unstaged };
        let prefix = format!("{prefix}/");
        files.iter().filter(|f| f.path.starts_with(&prefix) || f.path == prefix.trim_end_matches('/'))
            .flat_map(|f| std::iter::once(f.path.clone()).chain(f.old_path.clone()))
            .collect()
    }

    fn work_row(&self, i: usize, cx: &Context<Self>) -> AnyElement {
        let rows = self.wip_rows();
        let Some(row_data) = rows.get(i).cloned() else { return row().id(i).h(px(22.)).into_any_element(); };
        match row_data {
            WipRow::Expand { staged, all_collapsed } => {
                row().id(("wip-expand", staged as usize)).h(px(22.)).px_3().w_full().cursor_pointer()
                    .child(label(if all_collapsed { "Expand All" } else { "Collapse All" }, DIM()).text_xs())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |s, _, _, cx| {
                        let files = if staged { s.data.as_ref().map(|d| d.status.staged.as_slice()).unwrap_or(&[]) }
                            else { s.data.as_ref().map(|d| d.status.unstaged.as_slice()).unwrap_or(&[]) };
                        let root = wip_tree::build(files, s.wip_sort_desc);
                        let ids = wip_tree::folder_ids(&root);
                        let slot = if staged { &mut s.collapsed_staged } else { &mut s.collapsed_unstaged };
                        *slot = Some(if all_collapsed { Default::default() } else { ids.into_iter().collect() });
                        cx.notify();
                    })).into_any_element()
            }
            WipRow::Header { title, count, staged, conflict } => {
                let open = if conflict { true } else if staged { self.staged_open } else { self.unstaged_open };
                let mut item = row().id(("wip-h", i)).h(px(32.)).px_2().w_full().bg(rgb(PANEL()))
                    .child(label(if open { "▾" } else { "▸" }, DIM()).w(px(12.)))
                    .child(label(format!("{title} ({count})"), TEXT()).text_xs().font_weight(FontWeight::SEMIBOLD).flex_1());
                if !conflict {
                    item = item.cursor_pointer().on_click(cx.listener(move |s, _, _, cx| {
                        if staged { s.staged_open = !s.staged_open; } else { s.unstaged_open = !s.unstaged_open; }
                        cx.notify();
                    }));
                    if count > 0 {
                        item = if staged { item.child(self.action(cx, "Unstage All Changes", Git::UnstageAll).text_color(rgb(REMOVED()))) }
                            else { item.child(self.action(cx, "Stage All Changes", Git::StageAll).text_color(rgb(ADDED()))) };
                    }
                }
                item.into_any_element()
            }
            WipRow::Folder { path, name, depth, expanded, file_count, staged } => {
                let files = self.folder_paths(&path, staged);
                let stage_files = files.clone();
                let discard_files = files.clone();
                let mut folder = row().id(SharedString::from(format!("dir:{staged}:{path}"))).h(px(22.)).w_full().flex_none()
                    .pl(px(12.)).pr_2().gap_1().cursor_pointer()
                    .hover(|s| s.bg(rgb(HOVER())))
                    .child(tree_indent(depth, 0.))
                    .child(disclosure(expanded))
                    .child(label(name, DIM()).text_xs().flex_1())
                    .child(label(file_count.to_string(), MUTED()).text_xs());
                if staged {
                    folder = folder.child(icon_button_sm(cx, SharedString::from(format!("unstage-dir:{path}")), gpui_component::IconName::Minus.path(), "Unstage folder", move |s, w, cx| {
                        s.run("Unstage folder", Git::Unstage { files: stage_files.clone() }, w, cx);
                    }));
                } else {
                    folder = folder.child(icon_button_sm(cx, SharedString::from(format!("stage-dir:{path}")), gpui_component::IconName::Plus.path(), "Stage folder", move |s, w, cx| {
                        s.run("Stage folder", Git::Stage { files: stage_files.clone() }, w, cx);
                    })).child(icon_button_sm(cx, SharedString::from(format!("discard-dir:{path}")), "icons/trash-2.svg", "Discard folder", move |s, w, cx| {
                        s.run("Discard folder", Git::Discard { files: discard_files.clone() }, w, cx);
                    }));
                }
                folder.on_click(cx.listener(move |s, _, _, cx| {
                        let slot = if staged { &mut s.collapsed_staged } else { &mut s.collapsed_unstaged };
                        let files = if staged { s.data.as_ref().map(|d| d.status.staged.as_slice()).unwrap_or(&[]) }
                            else { s.data.as_ref().map(|d| d.status.unstaged.as_slice()).unwrap_or(&[]) };
                        let root = wip_tree::build(files, s.wip_sort_desc);
                        let mut set = slot.clone().unwrap_or_else(|| wip_tree::default_collapsed(&root, files.len()));
                        if expanded { set.insert(path.clone()); } else { set.remove(&path); }
                        *slot = Some(set);
                        cx.notify();
                    })).into_any_element()
            }
            WipRow::File { file, staged, conflict, depth } => {
                let path = file.path.clone();
                let files: Vec<String> = std::iter::once(path.clone()).chain(file.old_path.clone()).collect();
                let (color, mark) = Self::status_mark(&file.status);
                let selected = self.patch.as_ref().is_some_and(|p| p.file.path == path && matches!(p.source, Source::Work(s) if s == staged));
                let shown = if self.wip_tree_mode { file_name(&path).to_string() } else { path.clone() };
                let mut item = row().id(SharedString::from(format!("f:{staged}:{path}"))).h(px(23.)).w_full().flex_none()
                    .pl(px(12.)).pr_2().gap_1()
                    .child(tree_indent(depth, if self.wip_tree_mode { 12. } else { 0. }))
                    .cursor_pointer()
                    .when(selected, |s| s.bg(rgb(mix(SURFACE(), ACCENT(), 0.16))).border_1().border_color(rgb(ACCENT())))
                    .hover(|s| s.bg(rgb(HOVER())))
                    .child(label(mark, color).w(px(12.)).text_xs())
                    .child(label(shown, TEXT()).text_xs().flex_1())
                    .on_click(cx.listener({
                        let path = path.clone();
                        move |s, _, w, cx| {
                            if conflict { s.merge_editor(path.clone(), w, cx); }
                            else { s.show_patch(Source::Work(staged), path.clone(), w, cx); }
                        }
                    }));
                if conflict {
                    let file = file.path.clone();
                    item = item.child(ghost_button(cx, "Ours", {
                        let file = file.clone();
                        move |s, w, cx| s.run("Ours", Git::ConflictTake { file: file.clone(), side: "ours".into(), delete_orig: crate::prefs::delete_orig() }, w, cx)
                    })).child(ghost_button(cx, "Theirs", {
                        let file = file.clone();
                        move |s, w, cx| s.run("Theirs", Git::ConflictTake { file: file.clone(), side: "theirs".into(), delete_orig: crate::prefs::delete_orig() }, w, cx)
                    })).child(ghost_button(cx, "Resolved", move |s, w, cx| s.run("Resolved", Git::Stage { files: vec![file.clone()] }, w, cx)));
                } else if staged {
                    item = item.child(icon_button_sm(cx, ("unstage", i), gpui_component::IconName::Minus.path(), "Unstage file", move |s, w, cx| s.run("Unstage", Git::Unstage { files: files.clone() }, w, cx)));
                } else {
                    let discard = vec![file.path.clone()];
                    item = item.child(icon_button_sm(cx, ("stage", i), gpui_component::IconName::Plus.path(), "Stage file", move |s, w, cx| s.run("Stage", Git::Stage { files: files.clone() }, w, cx)))
                        .child(icon_button_sm(cx, ("discard", i), "icons/trash-2.svg", "Discard changes", move |s, w, cx| s.run("Discard", Git::Discard { files: discard.clone() }, w, cx)));
                }
                let entity = cx.entity();
                let workdir = self.info.path.clone();
                menus::with_menu(item, move |menu, _, cx| {
                    entity.read(cx).wip_file_menu(menu, file.clone(), staged, workdir.clone(), entity.clone())
                }).into_any_element()
            }
        }
    }

    fn stats(&self) -> &[diff::FileStat] {
        match &self.selection {
            Selection::Worktree => &[],
            Selection::Commit(d) => &d.files,
            Selection::Compare(d) => &d.files,
        }
    }

    pub(super) fn inspector(&self, cx: &Context<Self>) -> Div {
        let mut panel = col().w(px(INSPECTOR_WIDTH)).flex_none().min_w_0().bg(rgb(SURFACE())).border_l_1().border_color(rgb(LINE()));
        match &self.selection {
            Selection::Worktree => {
                let Some(data) = &self.data else { return panel };
                let st = &data.status;
                let changes = {
                    let mut set = HashSet::new();
                    for f in st.staged.iter().chain(&st.unstaged).chain(&st.conflicted) { set.insert(f.path.clone()); }
                    set.len()
                };
                let count = self.wip_rows().len();
                let branch = st.branch.clone().unwrap_or_else(|| "detached HEAD".into());
                return panel
                    .child(row().flex_none().h(px(36.)).px_2().gap_2().border_b_1().border_color(rgb(LINE()))
                        .when(changes > 0, |s| s.child(icon_button(cx, "discard-all", "icons/trash-2.svg", "Discard all changes", |s, w, cx| s.reset_worktree(w, cx))))
                        .child(label(format!("{changes} file change{} on", if changes == 1 { "" } else { "s" }), DIM()).text_xs())
                        .child(pill(branch, lane(0), true)))
                    .child(row().flex_none().h(px(32.)).px_2().gap_2().border_b_1().border_color(rgb(LINE()))
                        .child(icon_button(cx, "sort-wip", if self.wip_sort_desc { "icons/sort-desc.svg" } else { "icons/sort-asc.svg" },
                            if self.wip_sort_desc { "Sorted Z → A (click for A → Z)" } else { "Sorted A → Z (click for Z → A)" },
                            |s, _, _| {
                                s.wip_sort_desc = !s.wip_sort_desc;
                                crate::prefs::update(|p| p.wip_sort_desc = s.wip_sort_desc);
                            }))
                        .child(div().flex_1())
                        .child(row().rounded_md().border_1().border_color(rgb(LINE())).bg(rgb(mix(SURFACE(), TEXT(), 0.05))).overflow_hidden()
                            .child(mode_button(cx, "wip-view-path", "icons/list.svg", "Path", !self.wip_tree_mode, |s, _, _| {
                                s.wip_tree_mode = false;
                                crate::prefs::update(|p| p.wip_tree_mode = false);
                            }))
                            .child(mode_button(cx, "wip-view-tree", "icons/list-tree.svg", "Tree", self.wip_tree_mode, |s, _, _| {
                                s.wip_tree_mode = true;
                                crate::prefs::update(|p| p.wip_tree_mode = true);
                            })))
                        .child(div().flex_1()))
                    .child(uniform_list(SharedString::from(format!("changes:{}:{}", self.wip_tree_mode as u8, self.wip_sort_desc as u8)), count, cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        range.map(|i| s.work_row(i, cx)).collect::<Vec<_>>()
                    })).flex_1()).child(self.composer(st, cx));
            }
            Selection::Commit(d) => {
                let id = d.id.clone();
                let cherry = id.clone();
                let revert = id.clone();
                let branch = id.clone();
                let copy = id.clone();
                let adds: usize = d.files.iter().map(|f| f.additions).sum();
                let dels: usize = d.files.iter().map(|f| f.deletions).sum();
                let body = d.message.split_once('\n').map(|(_, b)| b.trim().to_string()).unwrap_or_default();
                panel = panel.child(col().flex_none().p_3().gap_2()
                    .child(row().child(label("commit", DIM()).text_xs()).child(label(d.short_id.clone(), TEXT()).font_family(mono_font()).text_xs())
                        .child(icon_button_sm(cx, "copy-sha", gpui_component::IconName::Copy.path(), "Copy full SHA", move |s, w, cx| s.copy_text(copy.clone(), w, cx))))
                    .when(!d.parents.is_empty(), |s| {
                        let mut parents = row().child(label(if d.parents.len() > 1 { "parents" } else { "parent" }, DIM()).text_xs());
                        for p in &d.parents {
                            let jump = p.clone();
                            parents = parents.child(button(cx, p[..7.min(p.len())].to_string(), move |s, w, cx| s.inspect(jump.clone(), false, w, cx)).font_family(mono_font()));
                        }
                        if d.parents.len() > 1 { parents = parents.child(label("· merge", DIM()).text_xs()); }
                        s.child(parents)
                    })
                    .child(label(d.summary.clone(), TEXT()).font_weight(FontWeight::SEMIBOLD))
                    .when(!body.is_empty(), |s| s.child(div().id("message-body").overflow_y_scroll().max_h(px(120.)).text_color(rgb(DIM())).text_xs().child(body)))
                    .child(row().gap_2()
                        .child(div().size(px(30.)).rounded_full().bg(rgb(lane(d.author.len()))).flex().items_center().justify_center()
                            .child(label(initials(&d.author), NODE_INK()).text_xs().font_weight(FontWeight::BOLD)))
                        .child(col().child(label(d.author.clone(), TEXT()).text_sm().font_weight(FontWeight::MEDIUM))
                            .child(label(format!("authored {}", date(d.time)), DIM()).text_xs())))
                    .child(row().gap_1()
                        .child({
                            let entity = cx.entity();
                            let cherry = cherry.clone();
                            Button::new("commit-cherry").label("Cherry-pick").outline().small().on_click(move |_, w, cx| {
                                entity.update(cx, |s, cx| s.run("Cherry-pick", Git::CherryPick { id: cherry.clone(), no_commit: false }, w, cx));
                            })
                        })
                        .child({
                            let entity = cx.entity();
                            let revert = revert.clone();
                            Button::new("commit-revert").label("Revert").outline().small().on_click(move |_, w, cx| {
                                entity.update(cx, |s, cx| s.run("Revert", Git::Revert { id: revert.clone(), no_commit: false }, w, cx));
                            })
                        })
                        .child({
                            let entity = cx.entity();
                            let branch = branch.clone();
                            Button::new("commit-branch").label("Branch…").outline().small().on_click(move |_, w, cx| {
                                entity.update(cx, |s, cx| s.new_branch(&branch, w, cx));
                            })
                        })
                        .child({
                            let entity = cx.entity();
                            let id = id.clone();
                            let message = d.message.clone();
                            Button::new("commit-more").label("More").outline().small().dropdown_caret(true)
                                .dropdown_menu_with_anchor(Corner::TopRight, move |menu, _, cx| {
                                    let repo = entity.clone();
                                    entity.read(cx).commit_more_menu(menu, id.clone(), message.clone(), repo)
                                })
                        }))
                    .child(row().child(label(format!("{} changed file{}", d.files.len(), if d.files.len() == 1 { "" } else { "s" }), TEXT()).font_weight(FontWeight::SEMIBOLD).flex_1())
                        .child(label(format!("+{adds}"), ADDED()).text_xs())
                        .child(label(format!("−{dels}"), REMOVED()).text_xs()))
                    .child(row().child(div().flex_1())
                        .child(row().w(px(168.)).rounded_md().border_1().border_color(rgb(LINE())).bg(rgb(mix(SURFACE(), TEXT(), 0.05))).overflow_hidden()
                            .child(mode_button(cx, "commit-view-path", "icons/list.svg", "Path", !self.commit_tree, |s, _, _| {
                                s.commit_tree = false;
                                crate::prefs::update(|p| p.commit_tree = false);
                            }).flex_1().justify_center())
                            .child(mode_button(cx, "commit-view-tree", "icons/list-tree.svg", "Tree", self.commit_tree, |s, _, _| {
                                s.commit_tree = true;
                                crate::prefs::update(|p| p.commit_tree = true);
                            }).flex_1().justify_center()))
                        .child(div().flex_1()))
                    .when(self.commit_tree, |s| {
                        let files = d.files.clone();
                        s.child(row().px_1().child(label("Expand All", DIM()).text_xs().cursor_pointer()
                            .id("commit-expand-all")
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                this.commit_expanded = wip_tree::directory_paths(&files);
                                cx.notify();
                            }))))
                    }));
            }
            Selection::Compare(d) => {
                panel = panel.child(col().p_3().gap_1()
                    .child(label("Compare Revisions", TEXT()).font_weight(FontWeight::SEMIBOLD))
                    .child(row().gap_2()
                        .child(label(format!("{} → {}", d.from_short_id, d.to_short_id), ACCENT()).font_family(mono_font()).flex_1())
                        .child(button(cx, "Swap", {
                            let from = d.to_id.clone();
                            let to = d.from_id.clone();
                            move |s, w, cx| s.compare(from.clone(), to.clone(), w, cx)
                        })))
                    .child(label(d.from_summary.clone(), DIM()).text_xs())
                    .child(label(d.to_summary.clone(), TEXT()).text_xs()));
            }
        }
        if matches!(self.selection, Selection::Commit(_)) && self.commit_tree {
            let rows = self.commit_rows();
            let n = rows.len();
            return panel.child(uniform_list(SharedString::from(format!("commit-tree:{}", self.commit_tree_for)), n, cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                let rows = s.commit_rows();
                range.map(|i| s.commit_tree_row(rows.get(i).cloned(), i, cx)).collect::<Vec<_>>()
            })).flex_1());
        }
        let n = self.stats().len();
        panel.child(uniform_list("files", n, cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
            range.map(|i| {
                let f = &s.stats()[i];
                let path = f.path.clone();
                let selected = s.patch.as_ref().is_some_and(|p| p.file.path == path);
                let (color, mark) = Self::status_mark(&f.status);
                let item = row().id(i).h(px(26.)).px_2().gap_1().cursor_pointer()
                    .when(selected, |s| s.bg(rgb(mix(SURFACE(), ACCENT(), 0.16))).border_1().border_color(rgb(ACCENT())))
                    .hover(|s| s.bg(rgb(HOVER())))
                    .child(label(mark, color).w(px(12.)).text_xs())
                    .child(label(file_name(&path).to_string(), TEXT()).text_xs())
                    .child(label(directory(&path).to_string(), DIM()).text_xs().flex_1())
                    .when(f.additions > 0, |s| s.child(label(format!("+{}", f.additions), ADDED()).text_xs()))
                    .when(f.deletions > 0, |s| s.child(label(format!("−{}", f.deletions), REMOVED()).text_xs()))
                    .on_click(cx.listener({
                        let path = path.clone();
                        move |s, _, w, cx| {
                            let source = match &s.selection {
                                Selection::Commit(d) => Source::Commit(d.id.clone()),
                                Selection::Compare(d) => Source::Compare(d.from_id.clone(), d.to_id.clone()),
                                Selection::Worktree => return,
                            };
                            s.show_patch(source, path.clone(), w, cx);
                        }
                    }));
                let entity = cx.entity();
                let workdir = s.info.path.clone();
                menus::with_menu(item, move |menu, _, cx| {
                    entity.read(cx).commit_file_menu(menu, path.clone(), workdir.clone(), entity.clone())
                })
            }).collect::<Vec<_>>()
        })).flex_1())
    }

    fn commit_rows(&self) -> Vec<wip_tree::CommitVisible> {
        let Selection::Commit(d) = &self.selection else { return vec![] };
        let expanded = if self.commit_tree_for == d.id { self.commit_expanded.clone() } else { wip_tree::default_commit_expanded(&d.files) };
        wip_tree::visible_commit_rows(&wip_tree::build_commit(&d.files), &expanded)
    }

    fn commit_tree_row(&self, row_data: Option<wip_tree::CommitVisible>, i: usize, cx: &Context<Self>) -> AnyElement {
        let Some(row_data) = row_data else { return row().id(i).h(px(26.)).into_any_element(); };
        match row_data {
            wip_tree::CommitVisible::Folder { path, name, depth, expanded, file_count } => {
                row().id(SharedString::from(format!("cdir:{path}"))).h(px(26.)).w_full().flex_none()
                    .pl(px(6.)).pr_2().gap_1().cursor_pointer()
                    .hover(|s| s.bg(rgb(HOVER())))
                    .child(tree_indent(depth, 0.))
                    .child(disclosure(expanded))
                    .child(label(name, TEXT()).text_size(px(12.5)).flex_1())
                    .child(label("✎", MODIFIED()).text_xs())
                    .child(label(file_count.to_string(), DIM()).text_xs())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |s, _, _, cx| {
                        if let Selection::Commit(d) = &s.selection {
                            if s.commit_tree_for != d.id {
                                s.commit_expanded = wip_tree::default_commit_expanded(&d.files);
                                s.commit_tree_for = d.id.clone();
                            }
                        }
                        if expanded { s.commit_expanded.remove(&path); } else { s.commit_expanded.insert(path.clone()); }
                        cx.notify();
                    })).into_any_element()
            }
            wip_tree::CommitVisible::File { file, depth } => {
                let path = file.path.clone();
                let selected = self.patch.as_ref().is_some_and(|p| p.file.path == path);
                let (color, mark) = Self::status_mark(&file.status);
                let item = row().id(SharedString::from(format!("cf:{path}"))).h(px(26.)).w_full().flex_none()
                    .pl(px(6.)).pr_2().gap_1().cursor_pointer()
                    .when(selected, |s| s.bg(rgb(mix(SURFACE(), ACCENT(), 0.16))).border_1().border_color(rgb(ACCENT())))
                    .hover(|s| s.bg(rgb(HOVER())))
                    .child(tree_indent(depth, 12.))
                    .child(label(mark, color).w(px(12.)).text_xs())
                    .child(label(file_name(&path).to_string(), TEXT()).text_size(px(12.5)).flex_1())
                    .when(file.additions > 0, |s| s.child(label(format!("+{}", file.additions), ADDED()).text_xs()))
                    .when(file.deletions > 0, |s| s.child(label(format!("−{}", file.deletions), REMOVED()).text_xs()))
                    .on_click(cx.listener({
                        let path = path.clone();
                        move |s, _, w, cx| {
                            if let Selection::Commit(d) = &s.selection {
                                s.show_patch(Source::Commit(d.id.clone()), path.clone(), w, cx);
                            }
                        }
                    }));
                let entity = cx.entity();
                let workdir = self.info.path.clone();
                menus::with_menu(item, move |menu, _, cx| {
                    entity.read(cx).commit_file_menu(menu, path.clone(), workdir.clone(), entity.clone())
                }).into_any_element()
            }
        }
    }
}

fn row_text(p: &Patch, i: usize) -> String {
    match p.rows[i] {
        Line::Header(h) => p.file.hunks[h].header.clone(),
        Line::Unified(h, j) => p.file.hunks[h].lines[j].content.clone(),
        Line::Pair(h, a, b) => {
            let left = a.map(|j| p.file.hunks[h].lines[j].content.as_str()).unwrap_or("");
            let right = b.map(|j| p.file.hunks[h].lines[j].content.as_str()).unwrap_or("");
            format!("{left} {right}")
        }
    }
}

fn row_matches(p: &Patch, i: usize, query: &str) -> bool {
    row_text(p, i).to_lowercase().contains(&query.to_lowercase())
}

fn patch_matches(p: &Patch, query: &str) -> usize {
    (0..p.rows.len()).filter(|&i| row_matches(p, i, query)).count()
}

#[derive(Clone)]
enum WipRow {
    Header { title: &'static str, count: usize, staged: bool, conflict: bool },
    Expand { staged: bool, all_collapsed: bool },
    Folder { path: String, name: String, depth: usize, expanded: bool, file_count: usize, staged: bool },
    File { file: status::FileEntry, staged: bool, conflict: bool, depth: usize },
}

#[cfg(test)]
mod tests {
    use super::{diff, Line, Patch, Source};

    #[test]
    fn split_rows_and_shift_selection_use_original_line_indices() {
        let lines = [" ", "-", "-", "+", " ", "+"].into_iter().map(|origin| diff::DiffLine {
            origin: origin.into(), old_no: None, new_no: None, content: "text".into(), spans: None,
        }).collect();
        let file = diff::FileDiff {
            path: "path".into(), old_path: None, status: "modified".into(), binary: false,
            hunks: vec![diff::Hunk { header: "@@".into(), lines }],
            additions: 2, deletions: 2, truncated: false,
        };
        let mut split = Patch::new(file, Source::Work(false), true);
        assert_eq!(split.rows, vec![
            Line::Header(0), Line::Pair(0, Some(0), Some(0)), Line::Pair(0, Some(1), Some(3)),
            Line::Pair(0, Some(2), None), Line::Pair(0, Some(4), Some(4)), Line::Pair(0, None, Some(5)),
        ]);
        split.select(0, 1, false);
        split.select(0, 5, true);
        assert_eq!(split.selection.into_iter().collect::<Vec<_>>(), [(0, 1), (0, 2), (0, 3), (0, 5)]);
    }

    #[test]
    fn split_pairs_uneven_change_blocks_with_filler_rows() {
        let mut lines = Vec::new();
        for n in 26..=35 {
            lines.push(diff::DiffLine {
                origin: "-".into(), old_no: Some(n), new_no: None, content: format!("old {n}"), spans: None,
            });
        }
        for n in 26..=27 {
            lines.push(diff::DiffLine {
                origin: "+".into(), old_no: None, new_no: Some(n), content: format!("new {n}"), spans: None,
            });
        }
        let file = diff::FileDiff {
            path: "main.rs".into(), old_path: None, status: "modified".into(), binary: false,
            hunks: vec![diff::Hunk { header: "@@".into(), lines }],
            additions: 2, deletions: 10, truncated: false,
        };
        let split = Patch::new(file, Source::Work(false), true);
        assert_eq!(split.rows.len(), 11);
        assert_eq!(split.rows[1], Line::Pair(0, Some(0), Some(10)));
        assert_eq!(split.rows[2], Line::Pair(0, Some(1), Some(11)));
        for (i, row) in split.rows.iter().enumerate().skip(3) {
            assert_eq!(*row, Line::Pair(0, Some(i - 1), None));
        }
    }
}
