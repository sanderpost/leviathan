import SwiftUI

private let charWidth: CGFloat = 7.25
private let diffRowHeight: CGFloat = 18

struct DiffView: View {
    let store: RepoStore

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Button { store.center = store.reflogRef == nil ? .graph : .reflog } label: {
                    Label(store.reflogRef == nil ? "Graph" : "Reflog", systemImage: "chevron.left")
                }
                if let d = store.diff {
                    StatusIcon(status: d.status)
                    Text(d.path).font(.system(.callout, design: .monospaced)).lineLimit(1).truncationMode(.head).textSelection(.enabled)
                    if let o = d.oldPath { Text("← \(o)").font(.caption).foregroundStyle(.secondary).lineLimit(1) }
                    Text("+\(d.additions)").foregroundStyle(Palette.added).font(.callout.monospacedDigit())
                    Text("−\(d.deletions)").foregroundStyle(Palette.removed).font(.callout.monospacedDigit())
                }
                Spacer()
                if let src = store.diffSource {
                    switch src {
                    case .unstaged(let f):
                        if let entry = store.status?.unstaged.first(where: { $0.path == f }) {
                            Button("Stage File") { store.stage(entry) }.buttonStyle(.borderedProminent).tint(Palette.added)
                        }
                    case .staged(let f):
                        if let entry = store.status?.staged.first(where: { $0.path == f }) {
                            Button("Unstage File") { store.unstage(entry) }
                        }
                    case .commit, .compare: EmptyView()
                    }
                }
                CloseCenterButton(store: store)
            }
            .controlSize(.small)
            .padding(.horizontal, 12)
            .frame(height: 38)
            .background(.bar)
            Divider()
            if let file = store.diffSource?.file {
                FileViewerModeBar(store: store, file: file, mode: .diff)
            }
            DiffContent(store: store, diff: store.diff, source: store.diffSource)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

enum FileViewerMode: Hashable { case blame, diff, history }

struct CloseCenterButton: View {
    let store: RepoStore

    var body: some View {
        Button { store.center = store.reflogRef == nil ? .graph : .reflog } label: { Image(systemName: "xmark") }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
            .keyboardShortcut(.escape, modifiers: [])
            .help("Close (Esc)")
    }
}

/// Centered Blame / Diff / History switch, with diff controls on the trailing side.
struct FileViewerModeBar: View {
    let store: RepoStore
    let file: String
    let mode: FileViewerMode
    @AppStorage("diffLayout") private var layout = DiffLayout.preferred

    var body: some View {
        ZStack {
            Picker("View", selection: Binding(
                get: { mode },
                set: { next in
                    guard next != mode else { return }
                    switch next {
                    case .blame: store.openBlame(file)
                    case .diff: store.showDiff(for: file)
                    case .history: store.openHistory(file)
                    }
                }
            )) {
                Text("Blame").tag(FileViewerMode.blame)
                Text("Diff View").tag(FileViewerMode.diff)
                Text("History").tag(FileViewerMode.history)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .frame(maxWidth: 300)
            .padding(.horizontal, mode == .diff ? 140 : mode == .history ? 104 : 0)
            if mode != .blame {
                HStack(spacing: 8) {
                    Spacer(minLength: 0)
                    Picker("Diff layout", selection: $layout) {
                        Label("Hunk", systemImage: "list.bullet.rectangle").tag(DiffLayout.hunk).help("Hunk — show changes with surrounding context")
                        Label("Inline", systemImage: "list.bullet").tag(DiffLayout.inline).help("Inline — show the full file in one column")
                        Label("Split", systemImage: "rectangle.split.2x1").tag(DiffLayout.split).help("Split — compare full files side by side")
                    }
                    .labelStyle(.iconOnly)
                    .labelsHidden()
                    .pickerStyle(.segmented)
                    .frame(width: 96)
                    .onChange(of: layout, initial: true) { _, value in store.setDiffLayout(value) }
                    if mode == .diff {
                        Toggle(isOn: Binding(get: { store.ignoreWhitespace }, set: store.setIgnoreWhitespace)) {
                            Label("Ignore whitespace", systemImage: "paragraphsign")
                                .labelStyle(.iconOnly).frame(width: 16)
                        }
                        .toggleStyle(.button)
                        .help(store.ignoreWhitespace ? "Show whitespace changes" : "Ignore whitespace changes")
                    }
                }
            }
        }
        .controlSize(.small)
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background(.bar)
        .overlay(alignment: .bottom) { Divider() }
    }
}

struct DiffContent: View {
    let store: RepoStore
    let diff: FileDiff?
    let source: DiffSource?
    private var layout: DiffLayout { store.diffLayout }
    @State private var selectedLines: [Int: Set<Int>] = [:]
    @State private var lastClicked: (hunk: Int, line: Int)?

    private var canSelectLines: Bool {
        guard layout == .hunk, !store.ignoreWhitespace, let source else { return false }
        switch source {
        case .unstaged(let f):
            return store.status?.conflicted.contains(where: { $0.path == f }) != true
        case .staged:
            return true
        case .commit, .compare:
            return false
        }
    }

    var body: some View {
        if let d = diff {
            if d.binary {
                ContentUnavailableView("Binary file", systemImage: "doc.zipper", description: Text("Binary changes can't be shown as text."))
            } else if d.hunks.isEmpty {
                ContentUnavailableView("No changes", systemImage: "checkmark.circle", description: Text("This file has no differences to show here."))
            } else {
                VStack(spacing: 0) {
                    if let lfs = LFSPointer(diff: d) { LFSBanner(pointer: lfs) }
                    let selKey = selectedLines.map { "\($0.key):\($0.value.sorted())" }.sorted().joined(separator: ";")
                    let version = AnyHashable([AnyHashable(d.path), AnyHashable(d.hunks), AnyHashable(String(describing: source)), AnyHashable(layout), AnyHashable(canSelectLines), AnyHashable(selKey)])
                    if layout == .split {
                        let docs = splitDocuments(d)
                        SplitCodeView(left: docs.0, right: docs.1, version: version)
                    } else {
                        let built = unifiedDocument(d)
                        CodeView(
                            document: built.doc,
                            version: version,
                            accessory: canSelectLines ? hunkActions : nil,
                            onGutterClick: canSelectLines ? { docRow in
                                toggleLineSelection(docRow: docRow, map: built.map, diff: d)
                            } : nil
                        )
                    }
                    if d.truncated {
                        Text("Diff truncated; it is too large to display completely.").font(.callout).foregroundStyle(.secondary).padding(8)
                    }
                }
                .onChange(of: d.hunks) { _, _ in
                    selectedLines.removeAll()
                    lastClicked = nil
                }
                .onChange(of: source) { _, _ in
                    selectedLines.removeAll()
                    lastClicked = nil
                }
            }
        } else {
            ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func toggleLineSelection(docRow: Int, map: [Int: (hunk: Int, line: Int)], diff: FileDiff) {
        guard let pos = map[docRow] else { return }
        let hunk = diff.hunks[pos.hunk]
        guard pos.line < hunk.lines.count else { return }
        let origin = hunk.lines[pos.line].origin
        guard origin == "+" || origin == "-" else { return }

        var set = selectedLines[pos.hunk] ?? []
        if NSEvent.modifierFlags.contains(.shift), let prev = lastClicked, prev.hunk == pos.hunk {
            let lo = min(prev.line, pos.line)
            let hi = max(prev.line, pos.line)
            for idx in lo...hi where idx < hunk.lines.count && (hunk.lines[idx].origin == "+" || hunk.lines[idx].origin == "-") {
                set.insert(idx)
            }
        } else {
            if set.contains(pos.line) { set.remove(pos.line) } else { set.insert(pos.line) }
        }
        if set.isEmpty { selectedLines.removeValue(forKey: pos.hunk) } else { selectedLines[pos.hunk] = set }
        lastClicked = pos
    }

    private var hunkActions: ((Int) -> AnyView?)? {
        guard let source else { return nil }
        let store = store
        let selSnapshot = selectedLines
        return { index in
            let picked = (selSnapshot[index] ?? []).sorted()
            switch source {
            case .unstaged(let f):
                if store.status?.conflicted.contains(where: { $0.path == f }) == true { return nil }
                return AnyView(HStack(spacing: 6) {
                    if !picked.isEmpty {
                        Button("Stage \(picked.count) Line\(picked.count == 1 ? "" : "s")") {
                            selectedLines.removeValue(forKey: index)
                            store.applyLines(.stage, file: f, hunk: index, lines: picked)
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(Palette.added)
                        Button("Discard \(picked.count) Line\(picked.count == 1 ? "" : "s")") {
                            selectedLines.removeValue(forKey: index)
                            store.applyLines(.discard, file: f, hunk: index, lines: picked)
                        }
                        Button("Clear") { selectedLines.removeValue(forKey: index) }
                    } else {
                        Button("Stage Hunk") { store.hunk(.stage, file: f, index: index) }
                        Button("Discard Hunk") { store.hunk(.discard, file: f, index: index) }
                    }
                }.controlSize(.mini).fixedSize())
            case .staged(let f):
                return AnyView(HStack(spacing: 6) {
                    if !picked.isEmpty {
                        Button("Unstage \(picked.count) Line\(picked.count == 1 ? "" : "s")") {
                            selectedLines.removeValue(forKey: index)
                            store.applyLines(.unstage, file: f, hunk: index, lines: picked)
                        }
                        .buttonStyle(.borderedProminent)
                        Button("Clear") { selectedLines.removeValue(forKey: index) }
                    } else {
                        Button("Unstage Hunk") { store.hunk(.unstage, file: f, index: index) }
                    }
                }.controlSize(.mini).fixedSize())
            case .commit, .compare:
                return nil
            }
        }
    }

    private static let addedBg = NSColor.systemGreen.withAlphaComponent(0.14)
    private static let removedBg = NSColor.systemRed.withAlphaComponent(0.14)
    private static let selectedAddedBg = NSColor.systemGreen.withAlphaComponent(0.30)
    private static let selectedRemovedBg = NSColor.systemRed.withAlphaComponent(0.30)
    private static let hunkBg = NSColor.systemBlue.withAlphaComponent(0.10)
    private static let fillerBg = NSColor.labelColor.withAlphaComponent(0.04)
    private static let addedFg = NSColor(srgbRed: 0.30, green: 0.75, blue: 0.40, alpha: 1)
    private static let removedFg = NSColor(srgbRed: 0.90, green: 0.33, blue: 0.33, alpha: 1)

    private func header(_ h: Hunk, _ i: Int) -> CodeLine {
        CodeLine(kind: .header(i), text: h.header.trimmingCharacters(in: .newlines), background: Self.hunkBg)
    }

    private func codeLine(_ l: DiffLine, gutter: [String], gutterColors: [NSColor?] = [], changedBg: NSColor?, stripe: NSColor? = nil) -> CodeLine {
        CodeLine(text: l.content.trimmingCharacters(in: .newlines), spans: l.spans, dim: l.origin == "\\",
                 background: l.origin == "+" || l.origin == "-" ? changedBg : nil, gutter: gutter, gutterColors: gutterColors, stripe: stripe)
    }

    private func unifiedDocument(_ d: FileDiff) -> (doc: CodeDocument, map: [Int: (hunk: Int, line: Int)]) {
        let selectable = canSelectLines
        var lines: [CodeLine] = []
        var map: [Int: (hunk: Int, line: Int)] = [:]
        for (i, h) in d.hunks.enumerated() {
            if layout == .hunk { lines.append(header(h, i)) }
            let picked = selectable ? selectedLines[i] ?? [] : []
            for (li, l) in h.lines.enumerated() {
                let docIdx = lines.count
                if selectable { map[docIdx] = (hunk: i, line: li) }
                let isSel = picked.contains(li)
                let origin = l.origin == "\\" ? "" : l.origin
                let color: NSColor? = l.origin == "+" ? Self.addedFg : l.origin == "-" ? Self.removedFg : nil
                let bg: NSColor? = l.origin == "+"
                    ? (isSel ? Self.selectedAddedBg : Self.addedBg)
                    : l.origin == "-"
                        ? (isSel ? Self.selectedRemovedBg : Self.removedBg)
                        : nil
                lines.append(codeLine(
                    l,
                    gutter: [l.oldNo.map(String.init) ?? "", l.newNo.map(String.init) ?? "", origin],
                    gutterColors: [nil, nil, color],
                    changedBg: bg,
                    stripe: isSel ? NSColor.controlAccentColor : nil
                ))
            }
        }
        // Only show number columns that have numbers (new files have no old side), sized to the digits.
        let lineList = d.hunks.flatMap(\.lines)
        let showOld = lineList.contains { $0.oldNo != nil }
        let showNew = lineList.contains { $0.newNo != nil }
        let keep = [showOld, showNew, true]
        for i in lines.indices where !lines[i].gutter.isEmpty {
            lines[i].gutter = zip(lines[i].gutter, keep).filter(\.1).map(\.0)
            lines[i].gutterColors = zip(lines[i].gutterColors, keep).filter(\.1).map(\.0)
        }
        var cols: [GutterColumn] = []
        if showOld { cols.append(Self.numberColumn(lineList.compactMap(\.oldNo).max() ?? 0)) }
        if showNew { cols.append(Self.numberColumn(lineList.compactMap(\.newNo).max() ?? 0)) }
        cols.append(GutterColumn(width: 9, alignment: .center))
        return (CodeDocument(lines: lines, columns: cols, stripeWidth: selectable ? 3 : 0), map)
    }

    /// A line-number column just wide enough for `maxNumber`.
    static func numberColumn(_ maxNumber: some BinaryInteger) -> GutterColumn {
        let digits = max(2, String(maxNumber).count)
        let advance = ("8" as NSString).size(withAttributes: [.font: NSFont.monospacedSystemFont(ofSize: 11, weight: .regular)]).width
        return GutterColumn(width: ceil(CGFloat(digits) * advance))
    }

    private func splitDocuments(_ d: FileDiff) -> (CodeDocument, CodeDocument) {
        var left: [CodeLine] = []
        var right: [CodeLine] = []
        for h in d.hunks {
            for (l, r) in pairs(h.lines) {
                left.append(l.map { codeLine($0, gutter: [$0.oldNo.map(String.init) ?? ""], changedBg: Self.removedBg) }
                            ?? CodeLine(kind: .filler, background: Self.fillerBg))
                right.append(r.map { codeLine($0, gutter: [$0.newNo.map(String.init) ?? ""], changedBg: Self.addedBg) }
                             ?? CodeLine(kind: .filler, background: Self.fillerBg))
            }
        }
        let all = d.hunks.flatMap(\.lines)
        let digits = max(all.compactMap(\.oldNo).max() ?? 0, all.compactMap(\.newNo).max() ?? 0)
        let cols = [Self.numberColumn(digits)]
        return (CodeDocument(lines: left, columns: cols), CodeDocument(lines: right, columns: cols))
    }

    /// Pairs removed and added lines side by side for split view.
    private func pairs(_ lines: [DiffLine]) -> [(DiffLine?, DiffLine?)] {
        var out: [(DiffLine?, DiffLine?)] = []
        var dels: [DiffLine] = []
        var adds: [DiffLine] = []
        func flush() {
            for i in 0..<max(dels.count, adds.count) {
                out.append((i < dels.count ? dels[i] : nil, i < adds.count ? adds[i] : nil))
            }
            dels.removeAll()
            adds.removeAll()
        }
        for l in lines {
            switch l.origin {
            case "-": dels.append(l)
            case "+": adds.append(l)
            default:
                flush()
                out.append((l, l))
            }
        }
        flush()
        return out
    }
}

struct HunkHeader: View {
    let store: RepoStore
    let header: String
    let index: Int
    let source: DiffSource?

    var body: some View {
        HStack(spacing: 8) {
            if let source {
                switch source {
                case .unstaged(let f):
                    if store.status?.conflicted.contains(where: { $0.path == f }) != true {
                        Button("Stage Hunk") { store.hunk(.stage, file: f, index: index) }
                        Button("Discard Hunk") { store.hunk(.discard, file: f, index: index) }
                    }
                case .staged(let f):
                    Button("Unstage Hunk") { store.hunk(.unstage, file: f, index: index) }
                case .commit, .compare: EmptyView()
                }
            }
            Text(header).font(.system(size: 11.5, design: .monospaced)).foregroundStyle(.secondary).lineLimit(1)
            Spacer(minLength: 0)
        }
        .controlSize(.mini)
        .padding(.horizontal, 10)
        .frame(maxWidth: .infinity, minHeight: 26, maxHeight: 26)
        .background(Palette.hunkBg)
    }
}

private func display(_ s: String) -> String { s.replacingOccurrences(of: "\t", with: "    ") }

struct UnifiedLine: View {
    let line: DiffLine

    var body: some View {
        HStack(spacing: 0) {
            Text(line.oldNo.map(String.init) ?? "").frame(width: 40, alignment: .trailing)
            Text(line.newNo.map(String.init) ?? "").frame(width: 40, alignment: .trailing)
            Text(line.origin == "\\" ? "" : line.origin).frame(width: 18, alignment: .center).foregroundStyle(color)
            Syntax.text(line.spans, plain: display(line.content))
                .foregroundStyle(line.origin == "\\" ? .secondary : .primary)
                .fixedSize(horizontal: true, vertical: false)
            Spacer(minLength: 0)
        }
        .font(.system(size: 12, design: .monospaced))
        .foregroundStyle(.secondary)
        .frame(maxWidth: .infinity, minHeight: diffRowHeight, maxHeight: diffRowHeight)
        .background(bg)
    }

    private var color: Color { line.origin == "+" ? Palette.added : line.origin == "-" ? Palette.removed : .secondary }
    private var bg: Color { line.origin == "+" ? Palette.addedBg : line.origin == "-" ? Palette.removedBg : .clear }
}

struct SplitLine: View {
    let left: DiffLine?
    let right: DiffLine?
    let width: CGFloat

    var body: some View {
        HStack(spacing: 0) {
            side(left, number: left?.oldNo, isLeft: true)
            Divider()
            side(right, number: right?.newNo, isLeft: false)
        }
        .frame(width: width, height: diffRowHeight)
    }

    private func side(_ l: DiffLine?, number: UInt64?, isLeft: Bool) -> some View {
        let changed = l.map { $0.origin != " " && $0.origin != "\\" } ?? false
        let bg: Color = l == nil ? Color.primary.opacity(0.04) : changed ? (isLeft ? Palette.removedBg : Palette.addedBg) : .clear
        return HStack(spacing: 0) {
            Text(number.map(String.init) ?? "").frame(width: 40, alignment: .trailing).foregroundStyle(.secondary)
            Syntax.text(l?.spans, plain: l.map { display($0.content) } ?? "").foregroundStyle(.primary).padding(.leading, 10).fixedSize(horizontal: true, vertical: false)
            Spacer(minLength: 0)
        }
        .font(.system(size: 12, design: .monospaced))
        .frame(width: width / 2, alignment: .leading)
        .frame(maxHeight: .infinity)
        .background(bg)
        .clipped()
    }
}

/// Detects Git LFS pointer files so the diff can explain what it shows.
struct LFSPointer {
    let oid: String
    let size: Int?

    init?(diff: FileDiff) {
        let lines = diff.hunks.flatMap(\.lines).filter { $0.origin != "-" }.map(\.content)
        guard lines.contains(where: { $0.hasPrefix("version https://git-lfs.github.com/spec/") }) else { return nil }
        oid = lines.first { $0.hasPrefix("oid ") }.map { String($0.dropFirst(4)) } ?? ""
        size = lines.first { $0.hasPrefix("size ") }.flatMap { Int($0.dropFirst(5)) }
    }
}

struct LFSBanner: View {
    let pointer: LFSPointer

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "externaldrive.badge.icloud")
            Text("Stored in Git LFS. This diff shows the pointer file, not the content.").font(.callout)
            Spacer()
            if let size = pointer.size {
                Text(ByteCountFormatter.string(fromByteCount: Int64(size), countStyle: .file)).font(.callout.monospacedDigit())
            }
            Text(String(pointer.oid.split(separator: ":").last?.prefix(12) ?? "")).font(.system(.caption, design: .monospaced)).foregroundStyle(.secondary)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background(Palette.renamed.opacity(0.14))
    }
}

extension Array {
    subscript(safe i: Int) -> Element? { indices.contains(i) ? self[i] : nil }
}
