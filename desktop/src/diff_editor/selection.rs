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

    /// Painted selection rectangle on `row`, as `(x, width)` in viewport pixels
    /// from the left of the text area.
    ///
    /// A multi-line selection is one rectangular block: the first line runs from
    /// the start column to the right edge of the text area (`scroll_x +
    /// viewport_width` in content space), every middle line covers the full
    /// width, and the last line runs from the left text edge to the end column.
    /// Single-line selections stay exact. Empty lines inside the selection are
    /// fully covered.
    pub fn paint_rect(
        self,
        row: usize,
        line_chars: usize,
        viewport_width: f32,
        scroll_x: f32,
        char_w: f32,
    ) -> Option<(f32, f32)> {
        if self.is_empty() || viewport_width <= 0. || char_w <= 0. {
            return None;
        }
        let (start, end) = self.ordered();
        if row < start.row || row > end.row {
            return None;
        }
        let (content_left, content_right) = if start.row == end.row {
            let from = start.col.min(line_chars);
            let to = end.col.min(line_chars);
            if from >= to {
                return None;
            }
            (from as f32 * char_w, to as f32 * char_w)
        } else if row == start.row {
            let from = start.col.min(line_chars);
            (from as f32 * char_w, scroll_x + viewport_width)
        } else if row == end.row {
            let to = end.col.min(line_chars);
            if to == 0 {
                return None;
            }
            (0., to as f32 * char_w)
        } else {
            (0., scroll_x + viewport_width)
        };
        let x0 = (content_left - scroll_x).max(0.);
        let x1 = (content_right - scroll_x).min(viewport_width);
        (x1 > x0).then_some((x0, x1 - x0))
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

    fn sel(anchor: (usize, usize), head: (usize, usize)) -> TextSelection {
        TextSelection {
            side: Side::Unified,
            anchor: Pos { row: anchor.0, col: anchor.1 },
            head: Pos { row: head.0, col: head.1 },
        }
    }

    #[test]
    fn cols_on_row_still_stops_at_the_line_text() {
        let s = sel((1, 4), (3, 2));
        assert_eq!(s.cols_on_row(1, 10), Some((4, 10)));
        assert_eq!(s.cols_on_row(2, 5), Some((0, 5)));
        assert_eq!(s.cols_on_row(3, 8), Some((0, 2)));
    }

    #[test]
    fn single_line_paint_rect_stays_exact() {
        let s = sel((2, 3), (2, 8));
        assert_eq!(s.paint_rect(2, 20, 200., 0., 10.), Some((30., 50.)));
        assert_eq!(s.paint_rect(1, 20, 200., 0., 10.), None);
        assert_eq!(s.paint_rect(3, 20, 200., 0., 10.), None);
    }

    #[test]
    fn multi_line_paint_rect_is_one_block_to_the_viewport_edge() {
        let s = sel((1, 4), (4, 6));
        let viewport = 180.;
        // First line: start column through the right edge of the text area.
        assert_eq!(s.paint_rect(1, 10, viewport, 0., 10.), Some((40., 140.)));
        // Middle lines, including a short line and an empty line, cover the full width.
        assert_eq!(s.paint_rect(2, 3, viewport, 0., 10.), Some((0., 180.)));
        assert_eq!(s.paint_rect(3, 0, viewport, 0., 10.), Some((0., 180.)));
        // Last line: left text edge through the end column.
        assert_eq!(s.paint_rect(4, 12, viewport, 0., 10.), Some((0., 60.)));
    }

    #[test]
    fn reverse_drag_paints_the_same_block() {
        let forward = sel((1, 4), (3, 2));
        let reverse = sel((3, 2), (1, 4));
        for row in 1..=3 {
            let chars = [0, 10, 5, 8][row];
            assert_eq!(
                forward.paint_rect(row, chars, 160., 0., 8.),
                reverse.paint_rect(row, chars, 160., 0., 8.),
            );
        }
    }

    #[test]
    fn scrolled_first_line_still_reaches_the_viewport_right_edge() {
        let s = sel((0, 2), (2, 5));
        // Content x of column 2 is 20; after scrolling 12px the left edge is 8.
        // The right edge stays at the viewport width, not the end of the line.
        assert_eq!(s.paint_rect(0, 6, 100., 12., 10.), Some((8., 92.)));
        assert_eq!(s.paint_rect(1, 4, 100., 12., 10.), Some((0., 100.)));
        assert_eq!(s.paint_rect(2, 9, 100., 12., 10.), Some((0., 38.)));
    }

    #[test]
    fn last_line_ending_at_column_zero_is_not_painted() {
        let s = sel((0, 1), (2, 0));
        assert_eq!(s.paint_rect(0, 8, 120., 0., 10.), Some((10., 110.)));
        assert_eq!(s.paint_rect(1, 0, 120., 0., 10.), Some((0., 120.)));
        assert_eq!(s.paint_rect(2, 8, 120., 0., 10.), None);
    }
}
