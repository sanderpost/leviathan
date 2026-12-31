//! Tree-sitter highlighting via gpui-component, hidden behind line-local spans.

use gpui::{HighlightStyle, Hsla};
use gpui_component::highlighter::{HighlightTheme, Language, LanguageRegistry, SyntaxHighlighter};
use gpui_component::input::Rope;
use std::ops::Range;
use std::sync::Once;

/// HighlightTheme capture names from gpui-component 0.5.1.
const THEME_HIGHLIGHTS: &[&str] = &[
    "attribute",
    "boolean",
    "comment",
    "comment.doc",
    "constant",
    "constructor",
    "embedded",
    "emphasis",
    "emphasis.strong",
    "enum",
    "function",
    "hint",
    "keyword",
    "label",
    "link_text",
    "link_uri",
    "number",
    "operator",
    "predictive",
    "preproc",
    "primary",
    "property",
    "punctuation",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation.list_marker",
    "punctuation.special",
    "string",
    "string.escape",
    "string.regex",
    "string.special",
    "string.special.symbol",
    "tag",
    "tag.doctype",
    "text.literal",
    "title",
    "type",
    "variable",
    "variable.special",
    "variant",
];

const SWIFT_HIGHLIGHTS: &str = include_str!("queries/swift/highlights.scm");
const CSHARP_HIGHLIGHTS: &str = include_str!("queries/csharp/highlights.scm");
const CMAKE_HIGHLIGHTS: &str = include_str!("queries/cmake/highlights.scm");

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

/// Register highlight queries that gpui-component 0.5.1 ships empty.
pub fn register_highlight_languages() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let registry = LanguageRegistry::singleton();
        register_query(registry, "swift", SWIFT_HIGHLIGHTS);
        register_query(registry, "csharp", CSHARP_HIGHLIGHTS);
        register_query(registry, "cmake", CMAKE_HIGHLIGHTS);
    });
}

fn register_query(registry: &LanguageRegistry, name: &str, highlights: &str) {
    let Some(mut config) = registry.language(name) else { return };
    config.highlights = remap_highlights(highlights).into();
    registry.register(name, &config);
}

fn remap_highlights(query: &str) -> String {
    let query = query.replace("#lua-match?", "#match?");
    let mut out = String::with_capacity(query.len());
    let bytes = query.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len()
                && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'.' || bytes[end] == b'_')
            {
                end += 1;
            }
            if end > start {
                out.push('@');
                out.push_str(theme_capture(&query[start..end]));
                i = end;
                continue;
            }
        }
        let ch = query[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn theme_capture(name: &str) -> &str {
    match name {
        "comment.documentation" => "comment.doc",
        "string.regexp" => "string.regex",
        "character.special" => "punctuation.special",
        "property.definition" => "property",
        "variable.member" => "property",
        "module" => "type",
        other if THEME_HIGHLIGHTS.contains(&other) => other,
        other => other
            .split_once('.')
            .map(|(prefix, _)| prefix)
            .filter(|prefix| THEME_HIGHLIGHTS.contains(prefix))
            .unwrap_or(other),
    }
}

pub fn highlight_document(path: &str, lines: &[String], dark: bool) -> Vec<Vec<LineSpan>> {
    register_highlight_languages();
    let lang = language_for_path(path);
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

    fn theme_color(dark: bool, name: &str) -> Hsla {
        let theme = if dark { HighlightTheme::default_dark() } else { HighlightTheme::default_light() };
        theme.style(name).and_then(|style| style.color).expect(name)
    }

    fn line_has_color(spans: &[LineSpan], color: Hsla) -> bool {
        spans.iter().any(|span| span.color == color && span.range.start < span.range.end)
    }

    fn assert_swift_highlights(dark: bool) {
        let theme_name = if dark { "dark" } else { "light" };
        let lines = vec![
            "// greet the user".into(),
            "@State var title: String = \"Foo\"".into(),
            "func greet() { return }".into(),
        ];
        let spans = highlight_document("Foo.swift", &lines, dark);
        assert!(line_has_color(&spans[0], theme_color(dark, "comment")), "Swift comments should be coloured in the {theme_name} theme");
        assert!(line_has_color(&spans[1], theme_color(dark, "string")), "Swift strings should be coloured in the {theme_name} theme");
        assert!(line_has_color(&spans[1], theme_color(dark, "attribute")), "Swift attributes such as @State should be coloured in the {theme_name} theme");
        assert!(line_has_color(&spans[2], theme_color(dark, "keyword")), "Swift keywords should be coloured in the {theme_name} theme");
        assert!(!spans[0].is_empty(), "Swift comments should produce spans in the {theme_name} theme");
        assert!(!spans[1].is_empty(), "Swift strings should produce spans in the {theme_name} theme");
        assert!(!spans[2].is_empty(), "Swift keywords should produce spans in the {theme_name} theme");
    }

    #[test]
    fn rust_keywords_receive_tree_sitter_colours() {
        let lines = vec!["fn main() {}".into()];
        let spans = highlight_document("main.rs", &lines, true);
        assert!(!spans[0].is_empty(), "tree-sitter should colour Rust source");
        assert_eq!(language_for_path("app/RepoView.swift"), "swift");
    }

    #[test]
    fn swift_keywords_strings_and_comments_are_coloured() {
        assert_swift_highlights(true);
        assert_swift_highlights(false);
        assert!(
            LanguageRegistry::singleton().language("swift").is_some_and(|config| !config.highlights.is_empty()),
            "Swift highlights query should be registered"
        );
    }
}
