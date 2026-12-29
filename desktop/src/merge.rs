//! 3-pane merge editor model: ours / theirs selections assemble the output file.
use leviathan_core::conflict::{ConflictFile, Segment};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
}

#[derive(Clone, Debug)]
pub struct SideRow {
    pub line_number: Option<u32>,
    pub text: String,
    pub conflict: Option<usize>,
    pub ordinal: Option<usize>,
    pub first: bool,
    pub placeholder: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputSource {
    Common,
    Ours,
    Theirs,
    Unresolved,
}

#[derive(Clone, Debug)]
pub struct OutputRow {
    pub line_number: Option<u32>,
    pub text: String,
    pub source: OutputSource,
    pub ordinal: Option<usize>,
    pub first: bool,
    pub placeholder: bool,
}

pub fn conflict_indices(data: &ConflictFile) -> Vec<usize> {
    data.segments.iter().enumerate().filter_map(|(i, s)| matches!(s, Segment::Conflict { .. }).then_some(i)).collect()
}

pub fn side_rows(data: &ConflictFile, ours: bool) -> Vec<SideRow> {
    let mut rows = Vec::new();
    let mut line = 1u32;
    let mut ordinal = 0usize;
    for (seg_idx, seg) in data.segments.iter().enumerate() {
        match seg {
            Segment::Common { lines } => {
                for text in lines {
                    rows.push(SideRow { line_number: Some(line), text: text.clone(), conflict: None, ordinal: None, first: false, placeholder: false });
                    line += 1;
                }
            }
            Segment::Conflict { ours: a, theirs: b, .. } => {
                let lines = if ours { a } else { b };
                if lines.is_empty() {
                    rows.push(SideRow { line_number: None, text: String::new(), conflict: Some(seg_idx), ordinal: Some(ordinal), first: true, placeholder: true });
                } else {
                    for (i, text) in lines.iter().enumerate() {
                        rows.push(SideRow {
                            line_number: Some(line), text: text.clone(), conflict: Some(seg_idx),
                            ordinal: Some(ordinal), first: i == 0, placeholder: false,
                        });
                        line += 1;
                    }
                }
                ordinal += 1;
            }
        }
    }
    rows
}

pub fn assemble(data: &ConflictFile, selections: &HashMap<usize, Vec<Side>>) -> (Vec<OutputRow>, String) {
    let mut rows = Vec::new();
    let mut text_lines = Vec::new();
    let mut line = 1u32;
    let mut ordinal = 0usize;
    for (seg_idx, seg) in data.segments.iter().enumerate() {
        match seg {
            Segment::Common { lines } => {
                for text in lines {
                    rows.push(OutputRow { line_number: Some(line), text: text.clone(), source: OutputSource::Common, ordinal: None, first: false, placeholder: false });
                    text_lines.push(text.clone());
                    line += 1;
                }
            }
            Segment::Conflict { ours, base, theirs, ours_label, theirs_label } => {
                let chosen = selections.get(&seg_idx).cloned().unwrap_or_default();
                if chosen.is_empty() {
                    if let Some(base) = base.as_ref().filter(|b| !b.is_empty()) {
                        for (i, text) in base.iter().enumerate() {
                            rows.push(OutputRow {
                                line_number: Some(line), text: text.clone(), source: OutputSource::Unresolved,
                                ordinal: Some(ordinal), first: i == 0, placeholder: false,
                            });
                            line += 1;
                        }
                    } else {
                        rows.push(OutputRow {
                            line_number: None, text: String::new(), source: OutputSource::Unresolved,
                            ordinal: Some(ordinal), first: true, placeholder: true,
                        });
                    }
                    text_lines.push(format!("<<<<<<< {}", if ours_label.is_empty() { "HEAD" } else { ours_label }));
                    text_lines.extend(ours.iter().cloned());
                    if let Some(base) = base {
                        text_lines.push("|||||||".into());
                        text_lines.extend(base.iter().cloned());
                    }
                    text_lines.push("=======".into());
                    text_lines.extend(theirs.iter().cloned());
                    text_lines.push(format!(">>>>>>> {}", if theirs_label.is_empty() { "theirs" } else { theirs_label }));
                } else {
                    let mut first = true;
                    for side in &chosen {
                        let (lines, source) = match side {
                            Side::Ours => (ours, OutputSource::Ours),
                            Side::Theirs => (theirs, OutputSource::Theirs),
                        };
                        for text in lines {
                            rows.push(OutputRow {
                                line_number: Some(line), text: text.clone(), source,
                                ordinal: Some(ordinal), first, placeholder: false,
                            });
                            text_lines.push(text.clone());
                            line += 1;
                            first = false;
                        }
                    }
                    if first {
                        let source = if chosen.first() == Some(&Side::Ours) { OutputSource::Ours } else { OutputSource::Theirs };
                        rows.push(OutputRow {
                            line_number: None, text: "(deleted)".into(), source,
                            ordinal: Some(ordinal), first: true, placeholder: false,
                        });
                    }
                }
                ordinal += 1;
            }
        }
    }
    let mut text = text_lines.join("\n");
    if data.trailing_newline {
        text.push('\n');
    }
    (rows, text)
}

pub fn toggle(selections: &mut HashMap<usize, Vec<Side>>, seg: usize, side: Side) {
    let list = selections.entry(seg).or_default();
    if let Some(i) = list.iter().position(|s| *s == side) {
        list.remove(i);
    } else {
        list.push(side);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use leviathan_core::conflict::parse_text;

    fn file(text: &str) -> ConflictFile {
        let (segments, trailing_newline) = parse_text(text);
        let conflicts = segments.iter().filter(|s| matches!(s, Segment::Conflict { .. })).count();
        ConflictFile {
            segments, trailing_newline, conflicts,
            ours_commit: None, ours_branch: Some("main".into()),
            theirs_commit: None, theirs_branch: Some("feature".into()),
        }
    }

    #[test]
    fn unresolved_keeps_conflict_markers() {
        let data = file("a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> feature\nz\n");
        let (_, text) = assemble(&data, &HashMap::new());
        assert!(text.contains("<<<<<<< HEAD"));
        assert!(text.contains("ours"));
        assert!(text.contains("theirs"));
    }

    #[test]
    fn choosing_both_concatenates_in_click_order() {
        let data = file("<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> feature\n");
        let idx = conflict_indices(&data)[0];
        let mut sel = HashMap::new();
        toggle(&mut sel, idx, Side::Theirs);
        toggle(&mut sel, idx, Side::Ours);
        let (_, text) = assemble(&data, &sel);
        assert_eq!(text, "theirs\nours\n");
    }
}
