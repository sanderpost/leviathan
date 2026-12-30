//! Tree-sitter highlighting via gpui-component, hidden behind line-local spans.

use gpui::{HighlightStyle, Hsla};
use gpui_component::highlighter::{HighlightTheme, Language, LanguageRegistry, SyntaxHighlighter};
use gpui_component::input::Rope;
use std::ops::Range;

#[derive(Clone, Debug)]
pub struct LineSpan {
    pub range: Range<usize>,
    pub color: Hsla,
}

pub fn language_for_path(path: &str) -> &'static str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let lang = match ext.as_str() {
        "rs" => Language::Rust,
        "swift" => Language::Swift,
        "js" | "mjs" | "cjs" => Language::JavaScript,
        "ts" => Language::TypeScript,
        "tsx" => Language::Tsx,
        "jsx" => Language::JavaScript,
        "py" => Language::Python,
        "go" => Language::Go,
        "c" | "h" => Language::C,
        "cc" | "cpp" | "cxx" | "hpp" | "hh" => Language::Cpp,
        "cs" => Language::CSharp,
        "css" => Language::Css,
        "html" | "htm" => Language::Html,
        "json" => Language::Json,
        "yml" | "yaml" => Language::Yaml,
        "toml" => Language::Toml,
        "md" | "markdown" => Language::Markdown,
        "sh" | "bash" | "zsh" => Language::Bash,
        "rb" => Language::Ruby,
        "java" => Language::Java,
        "scala" => Language::Scala,
        "sql" => Language::Sql,
        "zig" => Language::Zig,
        "ex" | "exs" => Language::Elixir,
        "cmake" => Language::CMake,
        "xml" => Language::Html,
        "diff" | "patch" => Language::Diff,
        _ => Language::Plain,
    };
    lang.name()
}

pub fn highlight_document(path: &str, lines: &[String], dark: bool) -> Vec<Vec<LineSpan>> {
    let lang = language_for_path(path);
    let _ = LanguageRegistry::singleton();
    let text = lines.join("\n");
    let rope = Rope::from(text.as_str());
    let mut highlighter = SyntaxHighlighter::new(lang);
    highlighter.update(None, &rope);
    let theme = if dark { HighlightTheme::default_dark() } else { HighlightTheme::default_light() };
    let styles = highlighter.styles(&(0..text.len()), &theme);
    split_styles_onto_lines(lines, &text, &styles)
}

fn split_styles_onto_lines(lines: &[String], text: &str, styles: &[(Range<usize>, HighlightStyle)]) -> Vec<Vec<LineSpan>> {
    let mut starts = Vec::with_capacity(lines.len());
    let mut offset = 0;
    for (i, line) in lines.iter().enumerate() {
        starts.push(offset);
        offset += line.len();
        if i + 1 < lines.len() {
            offset += 1;
        }
    }
    let mut out = vec![Vec::new(); lines.len()];
    for (range, style) in styles {
        let Some(color) = style.color else { continue };
        for (i, line) in lines.iter().enumerate() {
            let line_start = starts[i];
            let line_end = line_start + line.len();
            let start = range.start.max(line_start);
            let end = range.end.min(line_end);
            if start < end {
                out[i].push(LineSpan { range: (start - line_start)..(end - line_start), color });
            }
        }
    }
    let _ = text;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_keywords_receive_tree_sitter_colours() {
        let lines = vec!["fn main() {}".into()];
        let spans = highlight_document("main.rs", &lines, true);
        assert!(!spans[0].is_empty(), "tree-sitter should colour Rust source");
        assert_eq!(language_for_path("app/RepoView.swift"), "swift");
    }
}
