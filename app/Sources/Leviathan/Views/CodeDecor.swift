import AppKit

/// Indent guides, bracket pairing, and hatch fills for the read-only code view.
enum CodeDecor {
    static let tab = 4
    static let palette: [NSColor] = [
        NSColor(srgbRed: 0.94, green: 0.78, blue: 0.45, alpha: 1),
        NSColor(srgbRed: 0.82, green: 0.60, blue: 0.91, alpha: 1),
        NSColor(srgbRed: 0.42, green: 0.71, blue: 1.00, alpha: 1),
        NSColor(srgbRed: 0.49, green: 0.81, blue: 0.63, alpha: 1),
        NSColor(srgbRed: 0.94, green: 0.64, blue: 0.42, alpha: 1),
        NSColor(srgbRed: 0.88, green: 0.48, blue: 0.60, alpha: 1),
    ]

    struct Bracket {
        var line: Int
        var col: Int
        var ch: Character
        var depth: Int
        var pair: Int?
    }

    struct Guide {
        var openLine: Int
        var closeLine: Int
        var col: Int
        var depth: Int
    }

    static func color(_ depth: Int) -> NSColor { palette[depth % palette.count] }

    static func pairBrackets(_ lines: [String]) -> [Bracket] {
        var out: [Bracket] = []
        var stack: [Int] = []
        var blockComment = false
        for (lineIx, line) in lines.enumerated() {
            let chars = Array(line)
            var i = 0
            var quote: Character?
            while i < chars.count {
                let ch = chars[i]
                if blockComment {
                    if ch == "*", i + 1 < chars.count, chars[i + 1] == "/" { blockComment = false; i += 2; continue }
                    i += 1
                    continue
                }
                if let q = quote {
                    if ch == "\\" { i += 2; continue }
                    if ch == q { quote = nil }
                    i += 1
                    continue
                }
                if ch == "/", i + 1 < chars.count, chars[i + 1] == "/" { break }
                if ch == "/", i + 1 < chars.count, chars[i + 1] == "*" { blockComment = true; i += 2; continue }
                if ch == "\"" || ch == "'" || ch == "`" { quote = ch; i += 1; continue }
                if ch == "(" || ch == "[" || ch == "{" {
                    stack.append(out.count)
                    out.append(Bracket(line: lineIx, col: i, ch: ch, depth: stack.count - 1, pair: nil))
                } else if ch == ")" || ch == "]" || ch == "}" {
                    if let openIx = stack.popLast(), matching(out[openIx].ch, ch) {
                        let closeIx = out.count
                        out[openIx].pair = closeIx
                        out.append(Bracket(line: lineIx, col: i, ch: ch, depth: out[openIx].depth, pair: openIx))
                    }
                }
                i += 1
            }
        }
        return out
    }

    /// Leading whitespace width in columns. Tabs advance to the next tab stop.
    static func leadingColumns(_ line: String) -> Int {
        var cols = 0
        for ch in line {
            if ch == " " { cols += 1 }
            else if ch == "\t" { cols += tab - (cols % tab) }
            else { break }
        }
        return cols
    }

    /// Bracket guides sit on the opening line's indent, not on the bracket itself.
    static func guides(_ brackets: [Bracket], lines: [String]) -> [Guide] {
        brackets.enumerated().compactMap { i, b in
            guard let pair = b.pair, pair > i else { return nil }
            let close = brackets[pair]
            guard close.line > b.line, b.line < lines.count else { return nil }
            return Guide(openLine: b.line, closeLine: close.line, col: leadingColumns(lines[b.line]), depth: b.depth)
        }
    }

    /// A guide segment is drawn only when this line is indented at least as far as the guide.
    /// Blank lines keep the carried indent so a guide is not broken by an empty line.
    static func guideShows(on line: String, column: Int, blankCarry: Int) -> Bool {
        if line.trimmingCharacters(in: .whitespaces).isEmpty { return blankCarry >= column }
        return leadingColumns(line) >= column
    }

    static func indentLevels(_ line: String) -> Int {
        var cols = 0
        for ch in line {
            if ch == " " { cols += 1 }
            else if ch == "\t" { cols += tab - (cols % tab) }
            else { break }
        }
        return cols / tab
    }

    static func guideColumns(_ line: String, carry: Int) -> (cols: [Int], carry: Int) {
        if line.trimmingCharacters(in: .whitespaces).isEmpty {
            return (carry > 0 ? (0..<carry).map { $0 * tab } : [], carry)
        }
        let levels = indentLevels(line)
        return (levels > 0 ? (0..<levels).map { $0 * tab } : [], levels)
    }

    static func drawHatch(in rect: NSRect) {
        NSColor.textBackgroundColor.setFill()
        rect.fill()
        NSColor.labelColor.withAlphaComponent(0.04).setFill()
        rect.fill()
        NSColor.labelColor.withAlphaComponent(0.16).setStroke()
        let path = NSBezierPath()
        path.lineWidth = 1
        var x = rect.minX - rect.height
        while x < rect.maxX {
            path.move(to: NSPoint(x: x, y: rect.maxY))
            path.line(to: NSPoint(x: x + rect.height, y: rect.minY))
            x += 7
        }
        path.stroke()
    }

    private static func matching(_ open: Character, _ close: Character) -> Bool {
        (open == "(" && close == ")") || (open == "[" && close == "]") || (open == "{" && close == "}")
    }
}
