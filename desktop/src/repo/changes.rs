use super::*;
use crate::wip_tree;
use menus;
use gpui_component::IconNamed;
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
    widest: usize,
    selection: BTreeSet<(usize, usize)>,
    anchor: Option<(usize, usize)>,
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
        let mut rows = vec![];
        let mut widest = 0;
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
                for (j, row) in rows[start..].iter().enumerate() {
                    let width = match *row {
                        Line::Unified(_, a) => lines[a].content.len(),
                        Line::Pair(_, a, b) => [a, b].into_iter().flatten().map(|k| lines[k].content.len()).max().unwrap_or(0),
                        Line::Header(_) => 0,
                    };
                    if width > max { max = width; widest = start + j; }
                }
            }
        }
        Self { version: version(&file), file, source, rows, widest, selection: BTreeSet::new(), anchor: None }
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
        .text_size(px(12.)).child(StyledText::new(text.to_owned()).with_highlights(highlights))
}

impl Repo {
    pub(super) fn show_patch(&mut self, source: Source, path: String, w: &mut Window, cx: &mut Context<Self>) {
        let (hl, ignore, full, split) = (self.highlight, self.ignore, self.full, self.split);
        self.read("Loading diff", w, cx, move |repo| {
            let file = match &source {
                Source::Work(staged) => diff::workdir_diff(repo, &path, *staged, hl, ignore, full),
                Source::Commit(id) => diff::commit_file_diff(repo, id, &path, hl, ignore, full),
                Source::Compare(from, to) => diff::compare_file_diff(repo, from, to, &path, hl, ignore, full),
            }?;
            Ok(Patch::new(file, source, split))
        }, |s, mut patch, _, _| {
            if let Some(previous) = &mut s.patch
                && previous.source == patch.source && previous.version == patch.version {
                patch.selection = std::mem::take(&mut previous.selection);
                patch.anchor = previous.anchor;
            }
            s.patch = Some(patch);
            s.screen = Screen::Main;
        });
    }

    fn patch_line(&self, patch: &Patch, h: usize, i: usize, side: Option<bool>, cx: &Context<Self>) -> Stateful<Div> {
        let line = &patch.file.hunks[h].lines[i];
        let num = |n: Option<u32>| n.map(|n| format!("{n:>5}")).unwrap_or_else(|| "     ".into());
        let marker = match side {
            None => format!("{} {} {}", num(line.old_no), num(line.new_no), line.origin),
            Some(new) => format!("{} {}", num(if new { line.new_no } else { line.old_no }), line.origin),
        };
        let (color, bg) = match line.origin.as_str() {
            "+" => (ADDED(), ADDED_BG()),
            "-" => (REMOVED(), REMOVED_BG()),
            _ => (DIM(), SURFACE()),
        };
        let edit = matches!(patch.source, Source::Work(_)) && !self.ignore && !self.full
            && self.reading.is_none() && color != DIM();
        let selected = patch.selection.contains(&(h, i));
        row().id(if side == Some(true) { "right" } else { "left" }).h_full().flex_1().bg(rgb(if selected { mix(SURFACE(), ACCENT(), 0.22) } else { bg }))
            .child(label(marker, color).flex_none().text_right().text_xs()
                .w(px(if side.is_none() { 100. } else { 58. })))
            .child(code(&line.content, line.spans.as_deref()))
            .when(edit, |s| s.cursor_pointer().on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                if let Some(p) = &mut s.patch { p.select(h, i, e.modifiers().shift); }
                cx.notify();
            })))
    }

    fn patch_row(&self, p: &Patch, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let mut item = row().id(i).h(px(DIFF_ROW)).gap_0().min_w_full();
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
            Line::Unified(h, j) => item.child(self.patch_line(p, h, j, None, cx)),
            Line::Pair(h, a, b) => {
                for (new, index) in [(false, a), (true, b)] {
                    item = if let Some(j) = index { item.child(self.patch_line(p, h, j, Some(new), cx)) }
                        else { item.child(div().flex_1()) };
                }
                item
            }
        }
    }

    pub(super) fn diff_view(&self, patch: &Patch, cx: &Context<Self>) -> Div {
        let file = &patch.file;
        let path = file.path.clone();
        let history = path.clone();
        let mut controls = bar().id("diff-controls").overflow_x_scroll();
        for (title, split, full) in [("Hunk", false, false), ("Inline", false, true), ("Split", true, true)] {
            let on = self.split == split && (split || self.full == full);
            controls = controls.child(button(cx, title, move |s, w, cx| {
                s.split = split;
                s.full = full || split;
                if let Some(p) = &s.patch { s.show_patch(p.source.clone(), p.file.path.clone(), w, cx); }
            }).when(on, |s| s.text_color(rgb(ACCENT())).bg(rgb(ACTIVE()))));
        }
        controls = controls.child(button(cx, "Ignore space", |s, w, cx| {
            s.ignore = !s.ignore;
            if let Some(p) = &s.patch { s.show_patch(p.source.clone(), p.file.path.clone(), w, cx); }
        }).when(self.ignore, |s| s.text_color(rgb(ACCENT())).bg(rgb(ACTIVE()))));
        controls = controls.child(button(cx, "Syntax", |s, w, cx| {
            s.highlight = !s.highlight;
            if let Some(p) = &s.patch { s.show_patch(p.source.clone(), p.file.path.clone(), w, cx); }
        }).when(self.highlight, |s| s.text_color(rgb(ACCENT())).bg(rgb(ACTIVE()))));
        let lfs = file.hunks.iter().flat_map(|h| &h.lines).any(|l| l.content.starts_with("version https://git-lfs.github.com/spec/"));
        col().flex_1().overflow_hidden()
            .child(bar().child(icon_text_button(cx, "back-graph", gpui_component::IconName::ChevronLeft.path(), "Graph", "Back to graph", |s, w, _| s.back(w)))
                .child(label(path.clone(), TEXT()).flex_1().font_family(mono_font()))
                .child(label(format!("+{}", file.additions), ADDED()))
                .child(label(format!("−{}", file.deletions), REMOVED())))
            .child(controls
                .child(button(cx, "Blame", { let path = path.clone(); move |s, w, cx| s.blame(path.clone(), w, cx) }))
                .child(button(cx, "Diff View", |_, _, _| {}).bg(rgb(ACTIVE())).text_color(rgb(ACCENT())))
                .child(button(cx, "History", move |s, w, cx| s.file_history(history.clone(), w, cx)))
                .child(Input::new(&self.find).w(px(160.)))
                .when(!self.find_query.is_empty(), |s| s.child(label(format!("{} matches", patch_matches(patch, &self.find_query)), ACCENT()).text_xs()))
                .when(matches!(patch.source, Source::Work(false)), |s| {
                    let file = file.path.clone();
                    s.child(button(cx, "Stage File", move |s, w, cx| s.run("Stage", Git::Stage { files: vec![file.clone()] }, w, cx)))
                })
                .when(matches!(patch.source, Source::Work(true)), |s| {
                    let file = file.path.clone();
                    s.child(button(cx, "Unstage File", move |s, w, cx| s.run("Unstage", Git::Unstage { files: vec![file.clone()] }, w, cx)))
                }))
            .when(lfs, |s| s.child(label("Git LFS pointer", AMBER()).p_2()))
            .when(file.truncated, |s| s.child(label("Large diff truncated", AMBER()).p_2()))
            .when(patch.rows.is_empty(), |s| s.child(label(if file.binary { "Binary file" } else { "No text changes" }, DIM()).p_3()))
            .when(matches!(patch.source, Source::Work(_)), |s| s.child(label(if self.ignore || self.full {
                "Disable Full file and Ignore space to edit individual changes."
            } else { "Click changed lines to select · Shift-click for a range" }, DIM()).text_xs().p_1()))
            .child(uniform_list(SharedString::from(format!("diff:{}", file.path)), patch.rows.len(),
                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                    let p = s.patch.as_ref().unwrap();
                    range.map(|i| s.patch_row(p, i, cx)).collect::<Vec<_>>()
                })).with_width_from_item(Some(patch.widest))
                    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained).flex_1())
    }

    fn composer(&self, state: &status::StatusInfo, cx: &Context<Self>) -> Div {
        let len = self.summary.read(cx).value().chars().count();
        let staged = state.staged.len();
        let can = self.amend || (staged > 0 && !self.summary.read(cx).value().trim().is_empty());
        let commit_label = if self.amend { "Amend Commit".to_string() }
            else if staged == 0 { "Stage changes to commit".to_string() }
            else { format!("Commit {staged} file{}", if staged == 1 { "" } else { "s" }) };
        let dirty = self.dirty();
        col().p_3().gap_2().flex_none().border_t_1().border_color(rgb(LINE())).bg(rgb(PANEL()))
            .child(row()
                .child(label("Commit", TEXT()).font_weight(FontWeight::SEMIBOLD).flex_1())
                .when(self.sign.unwrap_or(state.gpg_sign.unwrap_or(false)), |s| s.child(label("signed", ADDED()).text_xs()))
                .when(self.no_verify, |s| s.child(label("no-verify", MODIFIED()).text_xs()))
                .child(button(cx, "Amend", |s, w, cx| {
                    if s.amend { s.amend = false; }
                    else if s.message(cx).is_empty() {
                        s.read("Reading HEAD", w, cx, |r| Ok(r.head()?.peel_to_commit()?.message().unwrap_or("").to_owned()),
                            |s, message, w, cx| {
                                if s.message(cx).is_empty() { s.set_message(&message, w, cx); }
                                s.amend = true;
                            });
                    } else { s.amend = true; }
                }).when(self.amend, |s| s.text_color(rgb(MODIFIED()))))
                .child(button(cx, "Skip hooks", |s, _, _| s.no_verify = !s.no_verify)
                    .when(self.no_verify, |s| s.text_color(rgb(MODIFIED()))))
                .child(button(cx, "Sign", |s, _, _| s.sign = match s.sign { None => Some(true), Some(true) => Some(false), _ => None })))
            .child(row().child(Input::new(&self.summary).flex_1())
                .child(label(format!("{}", 72i32 - len as i32), if len > 72 { REMOVED() } else { DIM() }).flex_none().text_xs()))
            .child(Input::new(&self.description).h(px(70.)))
            .child(row().gap_2()
                .when(dirty, |s| s.child(button(cx, "Reset", |s, w, cx| s.reset_worktree(w, cx))
                    .text_color(rgb(REMOVED()))))
                .child(button(cx, commit_label, |s, w, cx| s.commit(false, w, cx))
                    .bg(rgb(if can { mix(SURFACE(), ADDED(), 0.55) } else { HOVER() })).flex_1()
                    .when(!can, |s| s.opacity(0.55)))
                .child(icon_button(cx, "commit-push", gpui_component::IconName::ArrowUp.path(), "Commit & Push", |s, w, cx| s.commit(true, w, cx))))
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
            let collapsed = collapsed.cloned().unwrap_or_else(|| wip_tree::default_collapsed(&root, files.len()));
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
                let mut folder = row().id(SharedString::from(format!("dir:{staged}:{path}"))).h(px(22.)).w_full()
                    .pl(px(12. + depth as f32 * 14.)).pr_2().gap_1().cursor_pointer()
                    .hover(|s| s.bg(rgb(HOVER())))
                    .child(label(if expanded { "▾" } else { "▸" }, DIM()).w(px(12.)))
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
                let mut item = row().id(SharedString::from(format!("f:{staged}:{path}"))).h(px(23.)).w_full()
                    .pl(px(12. + depth as f32 * 14. + if self.wip_tree_mode { 12. } else { 0. })).pr_2().gap_1()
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
                        .child(icon_button(cx, "sort-wip", gpui_component::IconName::ArrowDown.path(), "Toggle sort", |s, _, _| s.wip_sort_desc = !s.wip_sort_desc))
                        .child(button(cx, "Path", |s, _, _| s.wip_tree_mode = false).when(!self.wip_tree_mode, |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))))
                        .child(button(cx, "Tree", |s, _, _| s.wip_tree_mode = true).when(self.wip_tree_mode, |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT())))))
                    .child(uniform_list("changes", count, cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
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
                        .child(icon_button_sm(cx, "copy-sha", gpui_component::IconName::Copy.path(), "Copy full SHA", move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone())))))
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
                        .child(ghost_button(cx, "Cherry-pick", move |s, w, cx| s.run("Cherry-pick", Git::CherryPick { id: cherry.clone(), no_commit: false }, w, cx)))
                        .child(ghost_button(cx, "Revert", move |s, w, cx| s.run("Revert", Git::Revert { id: revert.clone(), no_commit: false }, w, cx)))
                        .child(ghost_button(cx, "Branch…", move |s, w, cx| s.new_branch(&branch, w, cx)))
                        .child(ghost_button(cx, "More", {
                            let id = id.clone();
                            let base = d.parents.first().cloned();
                            move |s, w, _| s.menu(tools::Menu::Commit(id.clone(), base.clone()), w)
                        })))
                    .child(row().child(label(format!("{} changed file{}", d.files.len(), if d.files.len() == 1 { "" } else { "s" }), TEXT()).font_weight(FontWeight::SEMIBOLD).flex_1())
                        .child(label(format!("+{adds}"), ADDED()).text_xs())
                        .child(label(format!("−{dels}"), REMOVED()).text_xs()))
                    .child(row().child(button(cx, "Path", |s, _, _| s.commit_tree = false).when(!self.commit_tree, |s| s.bg(rgb(ACTIVE()))))
                        .child(button(cx, "Tree", |s, _, _| s.commit_tree = true).when(self.commit_tree, |s| s.bg(rgb(ACTIVE()))))));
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
}
