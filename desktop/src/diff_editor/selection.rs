//! Character-level selection over one side of a diff, and copy-text extraction.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Unified,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub row: usize,
    pub col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSelection {
    pub side: Side,
    pub anchor: Pos,
    pub head: Pos,
}

impl TextSelection {
    pub fn ordered(self) -> (Pos, Pos) {
        if (self.anchor.row, self.anchor.col) <= (self.head.row, self.head.col) {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }

    /// Inclusive-exclusive column range on `row`, if that row is inside the selection.
    pub fn cols_on_row(self, row: usize, line_chars: usize) -> Option<(usize, usize)> {
        if self.is_empty() {
            return None;
        }
        let (start, end) = self.ordered();
        if row < start.row || row > end.row {
            return None;
        }
        let from = if row == start.row { start.col.min(line_chars) } else { 0 };
        let to = if row == end.row { end.col.min(line_chars) } else { line_chars };
        (from < to || (from == to && start.row != end.row && row != end.row)).then_some((from, to.max(from)))
    }
}

/// `lines[row]` is `None` for headers and filler rows, which never contribute copied text.
pub fn extract(lines: &[Option<String>], selection: TextSelection) -> String {
    if selection.is_empty() {
        return String::new();
    }
    let (start, end) = selection.ordered();
    let mut out = Vec::new();
    for row in start.row..=end.row {
        let Some(Some(text)) = lines.get(row) else { continue };
        let chars: Vec<char> = text.chars().collect();
        let from = if row == start.row { start.col.min(chars.len()) } else { 0 };
        let to = if row == end.row { end.col.min(chars.len()) } else { chars.len() };
        if from <= to {
            out.push(chars[from..to].iter().collect::<String>());
        }
    }
    out.join("\n")
}

pub fn column_at(local_x: f32, char_w: f32, line_chars: usize) -> usize {
    if char_w <= 0. {
        return 0;
    }
    ((local_x / char_w).round() as isize).clamp(0, line_chars as isize) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_spans_lines_and_skips_fillers() {
        let lines = vec![
            Some("alpha".into()),
            None,
            Some("bravo".into()),
            Some("charlie".into()),
        ];
        let sel = TextSelection {
            side: Side::Left,
            anchor: Pos { row: 0, col: 2 },
            head: Pos { row: 3, col: 4 },
        };
        assert_eq!(extract(&lines, sel), "pha\nbravo\nchar");
    }

    #[test]
    fn reverse_drag_extracts_the_same_text() {
        let lines = vec![Some("abcd".into()), Some("efgh".into())];
        let sel = TextSelection {
            side: Side::Unified,
            anchor: Pos { row: 1, col: 2 },
            head: Pos { row: 0, col: 1 },
        };
        assert_eq!(extract(&lines, sel), "bcd\nef");
    }
}
