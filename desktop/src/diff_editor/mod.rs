//! Read-only diff editor pieces: tree-sitter highlight, indent guides, brackets,
//! character selection, and split-view filler alignment.
//!
//! gpui-component's `Input` code-editor widget cannot host per-row added/removed
//! backgrounds, hunk headers, or hatched filler rows, so this module reuses its
//! `SyntaxHighlighter` (and the same indent-guide / selection ideas) behind our
//! own renderer. The rest of the client talks only to this module.

mod align;
mod brackets;
mod highlight;
mod indent;
pub mod paint;
mod selection;

pub use align::pair_split;
pub use brackets::{color as bracket_color, guides, pair_brackets, Bracket, PairGuide, TAB};
pub use highlight::{highlight_document, register_highlight_languages, LineSpan};
pub use indent::{expand_tabs, guide_columns, guide_shows, leading_columns};
pub use selection::{column_at, extract, Pos, Side, TextSelection};

use crate::theme::theme_kind;
use leviathan_core::diff::FileDiff;

#[derive(Clone, Debug, Default)]
pub struct SideModel {
    pub lines: Vec<String>,
    pub spans: Vec<Vec<LineSpan>>,
    pub brackets: Vec<Bracket>,
    pub guides: Vec<PairGuide>,
    /// Display row for each reconstructed side line.
    pub rows: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct EditorModel {
    pub old: SideModel,
    pub new: SideModel,
    pub unified: SideModel,
}

impl EditorModel {
    pub fn build(file: &FileDiff, split: bool, highlight: bool) -> Self {
        let mut old_lines = Vec::new();
        let mut new_lines = Vec::new();
        let mut unified_lines = Vec::new();
        let mut old_rows = Vec::new();
        let mut new_rows = Vec::new();
        let mut unified_rows = Vec::new();
        let mut row = 0usize;
        for hunk in &file.hunks {
            row += 1; // header
            if !split {
                for line in &hunk.lines {
                    let text = expand_tabs(line.content.trim_end_matches(['\n', '\r']));
                    unified_lines.push(text.clone());
                    unified_rows.push(row);
                    match line.origin.as_str() {
                        "-" => {
                            old_lines.push(text);
                            old_rows.push(row);
                        }
                        "+" => {
                            new_lines.push(text);
                            new_rows.push(row);
                        }
                        _ => {
                            old_lines.push(text.clone());
                            new_lines.push(text);
                            old_rows.push(row);
                            new_rows.push(row);
                        }
                    }
                    row += 1;
                }
            } else {
                let origins: Vec<&str> = hunk.lines.iter().map(|l| l.origin.as_str()).collect();
                for pair in pair_split(&origins) {
                    if let Some(i) = pair.left {
                        let line = &hunk.lines[i];
                        old_lines.push(expand_tabs(line.content.trim_end_matches(['\n', '\r'])));
                        old_rows.push(row);
                    }
                    if let Some(i) = pair.right {
                        let line = &hunk.lines[i];
                        new_lines.push(expand_tabs(line.content.trim_end_matches(['\n', '\r'])));
                        new_rows.push(row);
                    }
                    row += 1;
                }
            }
        }
        Self {
            old: SideModel::build(&file.path, old_lines, old_rows, highlight),
            new: SideModel::build(&file.path, new_lines, new_rows, highlight),
            unified: SideModel::build(&file.path, unified_lines, unified_rows, highlight),
        }
    }

    pub fn side(&self, side: Side) -> &SideModel {
        match side {
            Side::Right => &self.new,
            Side::Left => &self.old,
            Side::Unified => &self.unified,
        }
    }
}

impl SideModel {
    fn build(path: &str, lines: Vec<String>, rows: Vec<usize>, highlight: bool) -> Self {
        let spans = if highlight {
            highlight_document(path, &lines, theme_kind().is_dark())
        } else {
            vec![Vec::new(); lines.len()]
        };
        let brackets = pair_brackets(&lines);
        let guides = guides(&brackets, &lines);
        Self { lines, spans, brackets, guides, rows }
    }

    pub fn line_index_for_row(&self, row: usize) -> Option<usize> {
        self.rows.iter().position(|&r| r == row)
    }
}
