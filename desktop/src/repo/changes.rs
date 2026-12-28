use super::*;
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
        let colors = [TEXT, DIM, GREEN, AMBER, 0xf497aa, 0xcf9aff, BLUE, 0x68dbe5, RED, AMBER];
        (span.cat != 0 && offset <= text.len()).then(|| (start..offset, HighlightStyle {
            color: Some(rgb(*colors.get(span.cat as usize).unwrap_or(&TEXT)).into()),
            ..Default::default()
        }))
    });
    div().whitespace_nowrap().flex_none().font_family(if cfg!(target_os = "macos") { "Menlo" }
        else if cfg!(target_os = "windows") { "Consolas" } else { "monospace" })
        .text_size(px(13.)).child(StyledText::new(text.to_owned()).with_highlights(highlights))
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
            "+" => (GREEN, 0x16332e),
            "-" => (RED, 0x3a222c),
            _ => (DIM, BG),
        };
        let edit = matches!(patch.source, Source::Work(_)) && !self.ignore && !self.full
            && self.reading.is_none() && color != DIM;
        let selected = patch.selection.contains(&(h, i));
        row().id(if side == Some(true) { "right" } else { "left" }).h_full().flex_1().bg(rgb(if selected { ACTIVE } else { bg }))
            .child(label(marker, color).flex_none().text_right().text_xs()
                .w(px(if side.is_none() { 100. } else { 58. })))
            .child(code(&line.content, line.spans.as_deref()))
            .when(edit, |s| s.cursor_pointer().on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                if let Some(p) = &mut s.patch { p.select(h, i, e.modifiers().shift); }
                cx.notify();
            })))
    }

    fn patch_row(&self, p: &Patch, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let mut item = row().id(i).h(px(28.)).gap_0().min_w_full();
        match p.rows[i] {
            Line::Header(h) => {
                item = item.bg(rgb(PANEL));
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
                    item = item.child(self.action(cx, title, stage).text_color(rgb(GREEN)));
                    if !staged && (p.file.status != "untracked" || selected) {
                        item = item.child(if selected {
                            self.action(cx, "Discard lines", Git::LinesDiscard { file, hunk, lines })
                        } else {
                            self.action(cx, "Discard hunk", Git::HunkDiscard { file, hunk })
                        }.text_color(rgb(RED)));
                    }
                }
                item.child(label(p.file.hunks[h].header.clone(), BLUE).px_2())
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
        for (i, label, on) in [(0, "Split", self.split), (1, "Ignore space", self.ignore),
            (2, "Full file", self.full), (3, "Syntax", self.highlight)] {
            controls = controls.child(button(cx, label, move |s, w, cx| {
                match i { 0 => s.split = !on, 1 => s.ignore = !on, 2 => s.full = !on, _ => s.highlight = !on }
                if let Some(p) = &s.patch { s.show_patch(p.source.clone(), p.file.path.clone(), w, cx); }
            }).when(on, |s| s.text_color(rgb(BLUE)).bg(rgb(ACTIVE))));
        }
        let lfs = file.hunks.iter().flat_map(|h| &h.lines).any(|l| l.content.starts_with("version https://git-lfs.github.com/spec/"));
        col().flex_1().overflow_hidden()
            .child(bar().child(icon_text_button(cx, "back-graph", gpui_component::IconName::ChevronLeft.path(), "Graph", "Back to graph", |s, w, _| s.back(w)))
                .child(label(path.clone(), TEXT).flex_1())
                .child(label(format!("+{}  −{}", file.additions, file.deletions), GREEN)))
            .child(controls.child(button(cx, "Blame", move |s, w, cx| s.blame(path.clone(), w, cx)))
                .child(button(cx, "History", move |s, w, cx| s.file_history(history.clone(), w, cx))))
            .when(lfs, |s| s.child(label("Git LFS pointer", AMBER).p_2()))
            .when(file.truncated, |s| s.child(label("Large diff truncated", AMBER).p_2()))
            .when(patch.rows.is_empty(), |s| s.child(label(if file.binary { "Binary file" } else { "No text changes" }, DIM).p_3()))
            .when(matches!(patch.source, Source::Work(_)), |s| s.child(label(if self.ignore || self.full {
                "Disable Full file and Ignore space to edit individual changes."
            } else { "Click changed lines to select · Shift-click for a range" }, DIM).text_xs().p_1()))
            .child(uniform_list(SharedString::from(format!("diff:{}", file.path)), patch.rows.len(),
                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                    let p = s.patch.as_ref().unwrap();
                    range.map(|i| s.patch_row(p, i, cx)).collect::<Vec<_>>()
                })).with_width_from_item(Some(patch.widest))
                    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained).flex_1())
    }

    fn composer(&self, state: &status::StatusInfo, cx: &Context<Self>) -> Div {
        let len = self.summary.read(cx).value().chars().count();
        let sign = match self.sign {
            Some(true) => "Sign: on", Some(false) => "Sign: off",
            None if state.gpg_sign == Some(true) => "Default: signed", None => "Default: unsigned",
        };
        col().p_2().gap_2().flex_none().border_t_1().border_color(rgb(LINE))
            .child(row().child(Input::new(&self.summary))
                .child(label(format!("{len}/72"), if len > 72 { AMBER } else { DIM }).flex_none().text_xs()))
            .child(Input::new(&self.description).h(px(86.)))
            .child(row().flex_wrap()
                .child(button(cx, "Amend", |s, w, cx| {
                    if s.amend { s.amend = false; }
                    else if s.message(cx).is_empty() {
                        s.read("Reading HEAD", w, cx, |r| Ok(r.head()?.peel_to_commit()?.message().unwrap_or("").to_owned()),
                            |s, message, w, cx| {
                                if s.message(cx).is_empty() { s.set_message(&message, w, cx); }
                                s.amend = true;
                            });
                    } else { s.amend = true; }
                }).when(self.amend, |s| s.text_color(rgb(AMBER))))
                .child(button(cx, "Skip hooks", |s, _, _| s.no_verify = !s.no_verify)
                    .when(self.no_verify, |s| s.text_color(rgb(AMBER))))
                .child(button(cx, sign, |s, _, _| s.sign = match s.sign { None => Some(true), Some(true) => Some(false), _ => None })))
            .child(row().child(button(cx, "Commit", |s, w, cx| s.commit(false, w, cx)).bg(rgb(0x205b49)).flex_1())
                .child(button(cx, "Commit & push", |s, w, cx| s.commit(true, w, cx)).text_color(rgb(GREEN))))
    }

    fn work_row(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let st = &self.data.as_ref().unwrap().status;
        let mut index = i;
        let mut item = row().id(i).h(px(28.)).px_2().w_full().overflow_hidden();
        for (name, files) in [("Conflicts", &st.conflicted), ("Unstaged", &st.unstaged), ("Staged", &st.staged)] {
            if files.is_empty() && name == "Conflicts" { continue; }
            let staged = name == "Staged";
            if index == 0 {
                item = item.child(label(format!("{name}  ·  {}", files.len()), if name == "Conflicts" { RED } else { DIM }).flex_1().min_w_0());
                if !files.is_empty() && name != "Conflicts" {
                    item = if staged { item.child(self.action(cx, "Unstage all", Git::UnstageAll)) }
                        else { item.child(self.action(cx, "Stage all", Git::StageAll))
                            .child(self.action(cx, "Discard", Git::Discard {
                                files: files.iter().map(|f| f.path.clone()).collect(),
                            })) };
                }
                return item;
            }
            index -= 1;
            if let Some(f) = files.get(index) {
                let path = f.path.clone();
                let files: Vec<String> = std::iter::once(path.clone()).chain(f.old_path.clone()).collect();
                let conflict = name == "Conflicts";
                let shown = if self.tree { path.rsplit('/').next().unwrap_or(&path).to_string() } else { path.clone() };
                let title = format!("{}   {}", f.status[..1].to_uppercase(), shown);
                item = item.child(label(title, if staged { GREEN } else { TEXT }).flex_1().min_w_0().cursor_pointer()
                    .id("file").hover(|s| s.text_color(rgb(BLUE)))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if conflict { s.merge_editor(path.clone(), w, cx); }
                        else { s.show_patch(Source::Work(staged), path.clone(), w, cx); }
                    })));
                return if staged {
                    item.child(icon_button_sm(cx, ("unstage", i), gpui_component::IconName::Minus.path(), "Unstage file", move |s, w, cx| s.run("Unstage", Git::Unstage { files: files.clone() }, w, cx)))
                } else if conflict {
                    let file = f.path.clone();
                    item.child(button(cx, "Resolve", move |s, w, _| s.menu(tools::Menu::Conflict(file.clone()), w)))
                } else {
                    let discard = vec![f.path.clone()];
                    item.child(icon_button_sm(cx, ("stage", i), gpui_component::IconName::Plus.path(), "Stage file", move |s, w, cx| s.run("Stage", Git::Stage { files: files.clone() }, w, cx)))
                        .child(icon_button_sm(cx, ("discard", i), gpui_component::IconName::Close.path(), "Discard changes", move |s, w, cx| s.run("Discard", Git::Discard { files: discard.clone() }, w, cx)).text_color(rgb(RED)))
                };
            }
            index -= files.len();
        }
        item
    }

    fn stats(&self) -> &[diff::FileStat] {
        match &self.selection {
            Selection::Worktree => &[],
            Selection::Commit(d) => &d.files,
            Selection::Compare(d) => &d.files,
        }
    }

    pub(super) fn inspector(&self, cx: &Context<Self>) -> Div {
        let mut panel = col().w(px(380.)).flex_none().min_w_0().bg(rgb(PANEL)).border_l_1().border_color(rgb(LINE));
        match &self.selection {
            Selection::Worktree => {
                let Some(data) = &self.data else { return panel };
                let st = &data.status;
                let count = st.staged.len() + st.unstaged.len() + st.conflicted.len() + 2 + usize::from(!st.conflicted.is_empty());
                let changes = st.staged.len() + st.unstaged.len() + st.conflicted.len();
                return panel.child(bar()
                    .child(label(format!("{changes} file changes on {}", st.branch.as_deref().unwrap_or("detached HEAD")), TEXT).flex_1().min_w_0())
                    .child(icon_button(cx, "toggle-tree", if self.tree { gpui_component::IconName::FolderOpen.path() } else { gpui_component::IconName::File.path() }, if self.tree { "Show full paths" } else { "Show filenames" }, |s, _, _| s.tree = !s.tree))
                    .child(icon_button(cx, "discard-all", "icons/trash-2.svg", "Discard all changes", |s, w, cx| s.run("Discard all", Git::DiscardAll, w, cx)).text_color(rgb(RED))))
                    .child(uniform_list("changes", count, cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        range.map(|i| s.work_row(i, cx)).collect::<Vec<_>>()
                    })).flex_1()).child(self.composer(st, cx));
            }
            Selection::Commit(d) => {
                let id = d.id.clone();
                let base = d.parents.first().cloned();
                let copy = id.clone();
                panel = panel.child(bar()
                    .child(icon_text_button(cx, "back-wip", gpui_component::IconName::ChevronLeft.path(), "WIP", "Back to working tree", |s, w, _| s.changes(w)))
                    .child(icon_text_button(cx, "copy-sha", gpui_component::IconName::Copy.path(), d.short_id.clone(), "Copy full SHA", move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))
                    .child(icon_button(cx, "commit-actions", gpui_component::IconName::Ellipsis.path(), "Commit actions", move |s, w, _| s.menu(tools::Menu::Commit(id.clone(), base.clone()), w))))
                    .child(label(format!("{}  ·  {}", d.author, date(d.time)), DIM).px_2().pt_2())
                    .child(label(d.email.clone(), DIM).text_xs().px_2())
                    .child(div().id("message-body").overflow_y_scroll().max_h(px(160.)).p_2().child(d.message.clone()));
            }
            Selection::Compare(d) => {
                panel = panel.child(bar().child(button(cx, "‹ WIP", |s, w, _| s.changes(w)))
                    .child(label(format!("{} → {}", d.from_short_id, d.to_short_id), BLUE)))
                    .child(label(d.from_summary.clone(), DIM).p_2()).child(label(d.to_summary.clone(), TEXT).px_2());
            }
        }
        let n = self.stats().len();
        panel.child(heading(format!("CHANGED FILES  ·  {n}")))
            .child(uniform_list("files", n, cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                range.map(|i| {
                    let f = &s.stats()[i];
                    let path = f.path.clone();
                    let name = f.old_path.as_ref().map(|old| format!("{old} → {path}")).unwrap_or_else(|| path.clone());
                    row().id(i).h(px(30.)).px_2().cursor_pointer().hover(|s| s.bg(rgb(LINE)))
                        .child(label(name, TEXT).flex_1())
                        .child(label(format!("+{}", f.additions), GREEN)).child(label(format!("−{}", f.deletions), RED))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            let source = match &s.selection {
                                Selection::Commit(d) => Source::Commit(d.id.clone()),
                                Selection::Compare(d) => Source::Compare(d.from_id.clone(), d.to_id.clone()),
                                Selection::Worktree => return,
                            };
                            s.show_patch(source, path.clone(), w, cx);
                        }))
                }).collect::<Vec<_>>()
            })).flex_1())
    }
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
