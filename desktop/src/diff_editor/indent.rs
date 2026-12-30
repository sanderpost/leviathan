//! Indent levels used to draw vertical guides.

use super::brackets::TAB;

pub fn expand_tabs(text: &str) -> String {
    let mut out = String::new();
    let mut col = 0;
    for ch in text.chars() {
        if ch == '\t' {
            let n = TAB - (col % TAB);
            out.extend(std::iter::repeat(' ').take(n));
            col += n;
        } else {
            out.push(ch);
            col += 1;
        }
    }
    out
}

/// Number of indent levels before the first non-whitespace character.
pub fn indent_levels(line: &str) -> usize {
    let mut cols = 0;
    for ch in line.chars() {
        match ch {
            ' ' => cols += 1,
            '\t' => cols += TAB - (cols % TAB),
            _ => break,
        }
    }
    cols / TAB
}

/// Guide columns (in character cells) for a line, carrying blank lines from `carry`.
pub fn guide_columns(line: &str, carry: usize) -> (Vec<usize>, usize) {
    if line.trim().is_empty() {
        let cols = (1..=carry).map(|level| (level - 1) * TAB).collect();
        return (cols, carry);
    }
    let levels = indent_levels(line);
    let cols = (1..=levels).map(|level| (level - 1) * TAB).collect();
    (cols, levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_expand_to_four_and_guides_sit_on_indent_stops() {
        assert_eq!(expand_tabs("\tx"), "    x");
        assert_eq!(indent_levels("        foo"), 2);
        let (cols, carry) = guide_columns("        foo", 0);
        assert_eq!(cols, vec![0, 4]);
        assert_eq!(carry, 2);
        let (blank, next) = guide_columns("   ", 2);
        assert_eq!(blank, vec![0, 4]);
        assert_eq!(next, 2);
    }
}
