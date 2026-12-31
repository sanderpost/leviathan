//! Bracket pairing, nesting colours, and the vertical guides that join a pair.

pub const TAB: usize = 4;
pub const PALETTE: [u32; 6] = [0xf0c674, 0xd19ae8, 0x6cb6ff, 0x7dcea0, 0xf0a36b, 0xe07a9a];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bracket {
    pub line: usize,
    pub col: usize,
    pub ch: char,
    pub depth: usize,
    pub pair: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairGuide {
    pub open_line: usize,
    pub close_line: usize,
    pub col: usize,
    pub depth: usize,
}

pub fn color(depth: usize) -> u32 {
    PALETTE[depth % PALETTE.len()]
}

/// Pair `()`, `[]`, and `{}` while skipping strings and comments.
pub fn pair_brackets(lines: &[String]) -> Vec<Bracket> {
    let mut out = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut block_comment = false;
    for (line_ix, line) in lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut quote: Option<char> = None;
        while i < chars.len() {
            let ch = chars[i];
            if block_comment {
                if ch == '*' && chars.get(i + 1) == Some(&'/') {
                    block_comment = false;
                    i += 2;
                    continue;
                }
                i += 1;
                continue;
            }
            if let Some(q) = quote {
                if ch == '\\' {
                    i += 2;
                    continue;
                }
                if ch == q {
                    quote = None;
                }
                i += 1;
                continue;
            }
            if ch == '/' && chars.get(i + 1) == Some(&'/') {
                break;
            }
            if ch == '/' && chars.get(i + 1) == Some(&'*') {
                block_comment = true;
                i += 2;
                continue;
            }
            if ch == '#' && looks_like_hash_comment(lines, line_ix) {
                break;
            }
            if ch == '"' || ch == '\'' || ch == '`' {
                quote = Some(ch);
                i += 1;
                continue;
            }
            if matches!(ch, '(' | '[' | '{') {
                let depth = stack.len();
                stack.push(out.len());
                out.push(Bracket { line: line_ix, col: i, ch, depth, pair: None });
            } else if matches!(ch, ')' | ']' | '}') {
                if let Some(open_ix) = stack.pop() {
                    if matching(out[open_ix].ch, ch) {
                        let close_ix = out.len();
                        out[open_ix].pair = Some(close_ix);
                        out.push(Bracket {
                            line: line_ix,
                            col: i,
                            ch,
                            depth: out[open_ix].depth,
                            pair: Some(open_ix),
                        });
                    } else {
                        stack.push(open_ix);
                    }
                }
            }
            i += 1;
        }
    }
    out
}

/// Bracket guides sit on the opening line's indent, not on the bracket itself.
pub fn guides(brackets: &[Bracket], lines: &[String]) -> Vec<PairGuide> {
    let mut out = Vec::new();
    for (i, b) in brackets.iter().enumerate() {
        let Some(pair) = b.pair else { continue };
        if pair <= i {
            continue;
        }
        let close = &brackets[pair];
        if close.line > b.line {
            let col = lines.get(b.line).map(|line| crate::diff_editor::indent::leading_columns(line)).unwrap_or(0);
            out.push(PairGuide { open_line: b.line, close_line: close.line, col, depth: b.depth });
        }
    }
    out
}

fn matching(open: char, close: char) -> bool {
    matches!((open, close), ('(', ')') | ('[', ']') | ('{', '}'))
}

fn looks_like_hash_comment(lines: &[String], line_ix: usize) -> bool {
    let sample = lines.iter().take(40).cloned().collect::<Vec<_>>().join("\n");
    let _ = line_ix;
    sample.contains("def ") || sample.contains("import ") && !sample.contains("fn ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(src: &str) -> Vec<String> {
        src.lines().map(str::to_string).collect()
    }

    #[test]
    fn nested_pairs_cycle_depth_and_join_multiline_guides() {
        let src = lines("fn main() {\n    if (ok) {\n        call();\n    }\n}");
        let brackets = pair_brackets(&src);
        let open_paren = brackets.iter().find(|b| b.ch == '(' && b.line == 0).unwrap();
        let close_paren = &brackets[open_paren.pair.unwrap()];
        assert_eq!(close_paren.ch, ')');
        assert_eq!(open_paren.depth, close_paren.depth);
        let outer = brackets.iter().find(|b| b.ch == '{' && b.line == 0).unwrap();
        let inner = brackets.iter().find(|b| b.ch == '{' && b.line == 1).unwrap();
        assert_eq!(outer.depth, 0);
        assert_eq!(inner.depth, 1);
        assert_ne!(color(outer.depth), color(inner.depth));
        let g = guides(&brackets, &src);
        assert!(g.iter().any(|g| g.open_line == 0 && g.close_line == 4 && g.col == 0));
        assert!(g.iter().any(|g| g.open_line == 1 && g.close_line == 3 && g.col == 4));
        assert_ne!(outer.col, 0);
    }

    #[test]
    fn guide_column_follows_opening_indent_and_skips_shallower_lines() {
        let src = lines("struct RepoView: View {\n    var body: some View {\n        Text(\"Hi\")\n    }\n}\nfn loose() {\n}\n");
        let brackets = pair_brackets(&src);
        let guides = guides(&brackets, &src);
        let outer = guides.iter().find(|g| g.open_line == 0 && g.close_line == 4).unwrap();
        let inner = guides.iter().find(|g| g.open_line == 1 && g.close_line == 3).unwrap();
        assert_eq!(outer.col, 0);
        assert_eq!(inner.col, 4);
        assert!(crate::diff_editor::indent::guide_shows("        Text(\"Hi\")", inner.col, 0));
        assert!(crate::diff_editor::indent::guide_shows("    }", inner.col, 0));
        assert!(!crate::diff_editor::indent::guide_shows("}", inner.col, 0));
        assert!(crate::diff_editor::indent::guide_shows("", inner.col, 4));
        assert!(!crate::diff_editor::indent::guide_shows("", inner.col, 0));
        assert_eq!(crate::diff_editor::indent::leading_columns("    var body: some View {"), 4);
        assert_eq!(crate::diff_editor::indent::leading_columns("\tbody"), 4);
    }

    #[test]
    fn brackets_inside_strings_and_comments_are_ignored() {
        let src = lines("let s = \"{ not a pair }\";\n// (skip)\nfn f() { /* [x] */ }");
        let brackets = pair_brackets(&src);
        assert!(brackets.iter().all(|b| b.line != 1));
        assert_eq!(brackets.iter().filter(|b| b.line == 0).count(), 0);
        let opens: Vec<_> = brackets.iter().filter(|b| matches!(b.ch, '(' | '{')).collect();
        assert_eq!(opens.len(), 2);
        assert!(opens.iter().all(|b| b.pair.is_some()));
    }
}
