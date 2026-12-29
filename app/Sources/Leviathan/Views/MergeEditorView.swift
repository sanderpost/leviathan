import SwiftUI

private enum MergeSide: Hashable { case a, b }

private enum MergeColors {
    // Matches GitKraken's 3-pane merge conflict editor palette.
    static let sideA = Color(red: 0.082, green: 0.627, blue: 0.749)       // #15a0bf
    static let sideB = Color(red: 0.949, green: 0.792, blue: 0.200)       // #f2ca33
    static let unresolved = Color(red: 0.659, green: 0.220, blue: 0.624)  // #a8389f
}

private struct SidePaneRow: Identifiable {
    let id: Int
    let lineNumber: Int?
    let text: String
    let conflictSegIndex: Int?
    let conflictOrdinal: Int?
    let isFirstInConflict: Bool
    let isPlaceholder: Bool
}

private struct OutputPaneRow: Identifiable {
    enum Source { case common, a, b, unresolved }
    let id: Int
    let lineNumber: Int?
    let text: String
    let source: Source
    let conflictOrdinal: Int?
    let isFirstInConflict: Bool
    let isPlaceholder: Bool
}

/// GitKraken-style 3-pane merge conflict editor: full-file A (ours) and B (theirs)
/// side-by-side on top with per-conflict gutter checkboxes, and live color-coded
/// full-file Output on the bottom with conflict navigation and optional manual editing.
struct MergeEditorView: View {
    let store: RepoStore
    let file: String

    @State private var data: ConflictFile?
    /// Per conflict segment index, ordered list of selected sides (e.g. [.a], [.b], [.a, .b], [.b, .a]).
    @State private var selections: [Int: [MergeSide]] = [:]
    @State private var leftRows: [SidePaneRow] = []
    @State private var rightRows: [SidePaneRow] = []
    @State private var outputRows: [OutputPaneRow] = []
    @State private var outputText = ""
    @State private var manualEditMode = false
    @State private var editedByHand = false
    @State private var applyingText = false
    @State private var currentConflict = 0
    @State private var scrollToken = 0
    @State private var error: String?

    private var conflictIndices: [Int] {
        guard let data else { return [] }
        return data.segments.indices.filter { i in
            if case .conflict = data.segments[i] { return true }
            return false
        }
    }

    private var unresolvedCount: Int {
        conflictIndices.filter { (selections[$0] ?? []).isEmpty }.count
    }

    private var allASelected: Bool {
        !conflictIndices.isEmpty && conflictIndices.allSatisfy { (selections[$0] ?? []).contains(.a) }
    }

    private var allBSelected: Bool {
        !conflictIndices.isEmpty && conflictIndices.allSatisfy { (selections[$0] ?? []).contains(.b) }
    }

    private var hasAnyChanges: Bool {
        editedByHand || conflictIndices.contains { !(selections[$0] ?? []).isEmpty }
    }

    var body: some View {
        VStack(spacing: 0) {
            topBar
            Divider()
            if let error {
                ContentUnavailableView("Can't open merge editor", systemImage: "exclamationmark.triangle", description: Text(error))
            } else if let data {
                VSplitView {
                    HSplitView {
                        sidePane(
                            side: .a,
                            badge: "A",
                            accent: MergeColors.sideA,
                            commit: data.oursCommit,
                            branch: data.oursBranch ?? firstLabel(ours: true) ?? "HEAD",
                            allSelected: allASelected,
                            rows: leftRows
                        )
                        .frame(minWidth: 220, maxWidth: .infinity, maxHeight: .infinity)

                        sidePane(
                            side: .b,
                            badge: "B",
                            accent: MergeColors.sideB,
                            commit: data.theirsCommit,
                            branch: data.theirsBranch ?? firstLabel(ours: false) ?? "theirs",
                            allSelected: allBSelected,
                            rows: rightRows
                        )
                        .frame(minWidth: 220, maxWidth: .infinity, maxHeight: .infinity)
                    }
                    .frame(minHeight: 180)

                    outputPane
                        .frame(minHeight: 160)
                }
            } else {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task(id: file) { await load() }
    }

    // MARK: - Top Toolbar

    private var topBar: some View {
        HStack(spacing: 10) {
            Button { store.center = .graph } label: { Image(systemName: "chevron.left") }
                .buttonStyle(.borderless)
                .help("Back to graph")

            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(MergeColors.sideB)
                .font(.system(size: 13))

            Text(file.fileName)
                .font(.system(size: 13, weight: .semibold))
                .lineLimit(1)
                .help(file)

            if data != nil {
                let total = conflictIndices.count
                Text("(\(total) \(total == 1 ? "conflict" : "conflicts"))")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
            }

            Spacer()

            Button {
                store.openFile(file)
            } label: {
                Label("Open in external editor", systemImage: "arrow.up.forward.square")
            }
            .help("Open \(file) in default external editor")

            Button {
                Task { await load() }
            } label: {
                Image(systemName: "arrow.clockwise")
            }
            .help("Reload file from disk")

            Button {
                save(resolve: true)
            } label: {
                Label("Save", systemImage: "square.and.arrow.down")
            }
            .buttonStyle(.borderedProminent)
            .tint(Palette.added)
            .keyboardShortcut("s", modifiers: .command)
            .help("Save output and mark file resolved")

            CloseCenterButton(store: store)
        }
        .controlSize(.small)
        .padding(.horizontal, 12)
        .frame(height: 36)
        .background(.bar)
    }

    // MARK: - Side Pane (A / B)

    private func sidePane(
        side: MergeSide,
        badge: String,
        accent: Color,
        commit: String?,
        branch: String,
        allSelected: Bool,
        rows: [SidePaneRow]
    ) -> some View {
        VStack(spacing: 0) {
            // Pane header: [checkbox] [A/B] Commit <sha> on <branch>
            HStack(spacing: 8) {
                Button {
                    toggleAll(side)
                } label: {
                    Image(systemName: allSelected ? "checkmark.square.fill" : "square")
                        .font(.system(size: 13))
                        .foregroundStyle(allSelected ? accent : .secondary)
                }
                .buttonStyle(.plain)
                .help(allSelected ? "Unselect all \(badge) hunks" : "Select all \(badge) hunks")

                Text(badge)
                    .font(.system(size: 11, weight: .bold, design: .monospaced))
                    .foregroundStyle(accent)
                    .frame(width: 20, height: 20)
                    .background(accent.opacity(0.14), in: RoundedRectangle(cornerRadius: 4))
                    .overlay(RoundedRectangle(cornerRadius: 4).stroke(accent, lineWidth: 1.2))

                HStack(spacing: 4) {
                    if let commit, !commit.isEmpty {
                        Text("Commit \(commit) on")
                            .font(.system(size: 12))
                            .foregroundStyle(.primary.opacity(0.85))
                    } else {
                        Text("Side \(badge):")
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                    }
                    Text(branch)
                        .font(.system(size: 12, weight: .semibold))
                        .italic()
                        .foregroundStyle(accent)
                        .lineLimit(1)
                        .truncationMode(.middle)
                }

                Spacer()
            }
            .padding(.horizontal, 10)
            .frame(height: 32)
            .background(.bar)

            Divider()

            ScrollViewReader { proxy in
                ScrollView([.vertical, .horizontal]) {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(rows) { row in
                            sideRowView(row: row, side: side, accent: accent)
                                .id(row.isFirstInConflict && row.conflictOrdinal != nil ? "c-\(row.conflictOrdinal!)" : "r-\(row.id)")
                        }
                    }
                    .padding(.vertical, 4)
                    .frame(minWidth: 260, alignment: .leading)
                }
                .background(Color(nsColor: .textBackgroundColor))
                .onChange(of: scrollToken) { _, _ in
                    scrollToCurrentConflict(proxy)
                }
            }
        }
    }

    private func sideRowView(row: SidePaneRow, side: MergeSide, accent: Color) -> some View {
        let isConflict = row.conflictSegIndex != nil
        let isSelected = row.conflictSegIndex.map { (selections[$0] ?? []).contains(side) } ?? false
        let isCurrent = row.conflictOrdinal == currentConflict

        return HStack(spacing: 0) {
            // Left accent stripe
            Rectangle()
                .fill(isConflict ? accent : Color.clear)
                .frame(width: 3)

            // Conflict checkbox gutter (shown on first line of each conflict hunk)
            ZStack {
                if let segIdx = row.conflictSegIndex, row.isFirstInConflict {
                    Button {
                        toggleSide(segIdx, side)
                        if let ord = row.conflictOrdinal { currentConflict = ord }
                    } label: {
                        Image(systemName: isSelected ? "checkmark.square.fill" : "square")
                            .font(.system(size: 12))
                            .foregroundStyle(isSelected ? accent : accent.opacity(0.85))
                            .frame(width: 22, height: 18)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .help(isSelected ? "Remove from output" : "Include in output")
                }
            }
            .frame(width: 22)

            // Line number
            Text(row.lineNumber.map(String.init) ?? "")
                .font(.system(size: 11, design: .monospaced))
                .foregroundStyle(.secondary.opacity(0.75))
                .frame(width: 44, alignment: .trailing)
                .padding(.trailing, 10)

            // Code text
            Text(row.isPlaceholder ? "(no lines on this side)" : displayLine(row.text))
                .font(.system(size: 12, design: .monospaced))
                .italic(row.isPlaceholder)
                .foregroundStyle(row.isPlaceholder ? .secondary : .primary)
                .lineLimit(1)
                .padding(.trailing, 16)

            Spacer(minLength: 0)
        }
        .frame(height: 18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            isConflict
                ? accent.opacity(isSelected ? 0.25 : (isCurrent ? 0.17 : 0.12))
                : Color.clear
        )
        .contentShape(Rectangle())
        .onTapGesture {
            if let segIdx = row.conflictSegIndex {
                toggleSide(segIdx, side)
                if let ord = row.conflictOrdinal { currentConflict = ord }
            }
        }
    }

    // MARK: - Output Pane

    private var outputPane: some View {
        VStack(spacing: 0) {
            ZStack {
                HStack(spacing: 8) {
                    Text("Output")
                        .font(.system(size: 13, weight: .semibold))
                    if editedByHand {
                        Text("edited")
                            .font(.caption2.weight(.medium))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(Color.accentColor.opacity(0.18), in: Capsule())
                            .foregroundStyle(Color.accentColor)
                    }
                    Spacer()

                    Button {
                        manualEditMode.toggle()
                    } label: {
                        Label(manualEditMode ? "Preview" : "Edit", systemImage: manualEditMode ? "eye" : "pencil")
                    }
                    .help(manualEditMode ? "Return to color-coded output preview" : "Edit output text directly")

                    if hasAnyChanges {
                        Button("Reset") { resetAll() }
                            .help("Reset all conflict selections and edits")
                    }
                }

                // Centered conflict counter + prev/next buttons (matches GitKraken)
                if !conflictIndices.isEmpty {
                    HStack(spacing: 6) {
                        Text("conflict \(min(currentConflict + 1, conflictIndices.count)) of \(conflictIndices.count)")
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(MergeColors.sideA)

                        HStack(spacing: 2) {
                            Button { navigateConflict(-1) } label: {
                                Image(systemName: "chevron.up")
                                    .frame(width: 20, height: 18)
                            }
                            .buttonStyle(.bordered)
                            .help("Previous conflict")

                            Button { navigateConflict(1) } label: {
                                Image(systemName: "chevron.down")
                                    .frame(width: 20, height: 18)
                            }
                            .buttonStyle(.bordered)
                            .help("Next conflict")
                        }
                    }
                }
            }
            .controlSize(.small)
            .padding(.horizontal, 12)
            .frame(height: 34)
            .background(.bar)

            Divider()

            if manualEditMode {
                TextEditor(text: $outputText)
                    .font(.system(size: 12, design: .monospaced))
                    .scrollContentBackground(.hidden)
                    .background(Color(nsColor: .textBackgroundColor))
                    .onChange(of: outputText) { _, _ in
                        if !applyingText { editedByHand = true }
                    }
            } else {
                ScrollViewReader { proxy in
                    ScrollView([.vertical, .horizontal]) {
                        LazyVStack(alignment: .leading, spacing: 0) {
                            ForEach(outputRows) { row in
                                outputRowView(row)
                                    .id(row.isFirstInConflict && row.conflictOrdinal != nil ? "c-\(row.conflictOrdinal!)" : "o-\(row.id)")
                            }
                        }
                        .padding(.vertical, 4)
                        .frame(minWidth: 320, alignment: .leading)
                    }
                    .background(Color(nsColor: .textBackgroundColor))
                    .onChange(of: scrollToken) { _, _ in
                        scrollToCurrentConflict(proxy)
                    }
                }
            }
        }
    }

    private func outputRowView(_ row: OutputPaneRow) -> some View {
        let accent: Color? = switch row.source {
        case .common: nil
        case .a: MergeColors.sideA
        case .b: MergeColors.sideB
        case .unresolved: MergeColors.unresolved
        }

        return HStack(spacing: 0) {
            Rectangle()
                .fill(accent ?? .clear)
                .frame(width: 3)

            Text(row.lineNumber.map(String.init) ?? "")
                .font(.system(size: 11, design: .monospaced))
                .foregroundStyle(.secondary.opacity(0.75))
                .frame(width: 52, alignment: .trailing)
                .padding(.trailing, 12)

            Text(row.isPlaceholder ? "(unresolved conflict)" : displayLine(row.text))
                .font(.system(size: 12, design: .monospaced))
                .italic(row.isPlaceholder)
                .foregroundStyle(row.isPlaceholder ? .secondary : .primary)
                .lineLimit(1)
                .padding(.trailing, 16)

            Spacer(minLength: 0)
        }
        .frame(height: 18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(accent.map { $0.opacity(row.source == .unresolved ? 0.26 : 0.18) } ?? Color.clear)
    }

    // MARK: - Actions & Model Building

    private func load() async {
        do {
            let loaded = try await store.loadConflict(file)
            data = loaded
            selections = [:]
            editedByHand = false
            manualEditMode = false
            currentConflict = 0
            error = nil
            rebuildSideRows()
            rebuildOutput()
            // Jump all 3 panes to the first conflict right after layout.
            if !conflictIndices.isEmpty {
                DispatchQueue.main.async { scrollToken += 1 }
            }
        } catch {
            self.error = error.localizedDescription
        }
    }

    private func toggleSide(_ segIdx: Int, _ side: MergeSide) {
        var list = selections[segIdx] ?? []
        if let idx = list.firstIndex(of: side) {
            list.remove(at: idx)
        } else {
            list.append(side)
        }
        selections[segIdx] = list
        rebuildOutput()
    }

    private func toggleAll(_ side: MergeSide) {
        let shouldRemove = (side == .a) ? allASelected : allBSelected
        for segIdx in conflictIndices {
            var list = selections[segIdx] ?? []
            if shouldRemove {
                list.removeAll { $0 == side }
            } else if !list.contains(side) {
                list.append(side)
            }
            selections[segIdx] = list
        }
        rebuildOutput()
    }

    private func resetAll() {
        selections = [:]
        editedByHand = false
        manualEditMode = false
        rebuildOutput()
    }

    private func navigateConflict(_ delta: Int) {
        let count = conflictIndices.count
        guard count > 0 else { return }
        currentConflict = ((currentConflict + delta) % count + count) % count
        scrollToken += 1
    }

    private func scrollToCurrentConflict(_ proxy: ScrollViewProxy) {
        guard !conflictIndices.isEmpty else { return }
        withAnimation(.easeInOut(duration: 0.18)) {
            proxy.scrollTo("c-\(currentConflict)", anchor: .center)
        }
    }

    private func firstLabel(ours: Bool) -> String? {
        guard let data else { return nil }
        for seg in data.segments {
            if case let .conflict(_, _, _, oursLabel, theirsLabel) = seg {
                let label = ours ? oursLabel : theirsLabel
                if !label.isEmpty { return label }
            }
        }
        return nil
    }

    private func rebuildSideRows() {
        guard let data else { leftRows = []; rightRows = []; return }
        var aRows: [SidePaneRow] = []
        var bRows: [SidePaneRow] = []
        var aLine = 1, bLine = 1
        var aId = 0, bId = 0
        var conflictOrd = 0

        for (segIdx, seg) in data.segments.enumerated() {
            if case let .common(lines) = seg {
                for l in lines {
                    aRows.append(SidePaneRow(id: aId, lineNumber: aLine, text: l, conflictSegIndex: nil, conflictOrdinal: nil, isFirstInConflict: false, isPlaceholder: false))
                    bRows.append(SidePaneRow(id: bId, lineNumber: bLine, text: l, conflictSegIndex: nil, conflictOrdinal: nil, isFirstInConflict: false, isPlaceholder: false))
                    aLine += 1; bLine += 1; aId += 1; bId += 1
                }
            } else if case let .conflict(ours, _, theirs, _, _) = seg {
                if ours.isEmpty {
                    aRows.append(SidePaneRow(id: aId, lineNumber: nil, text: "", conflictSegIndex: segIdx, conflictOrdinal: conflictOrd, isFirstInConflict: true, isPlaceholder: true))
                    aId += 1
                } else {
                    for (idx, l) in ours.enumerated() {
                        aRows.append(SidePaneRow(id: aId, lineNumber: aLine, text: l, conflictSegIndex: segIdx, conflictOrdinal: conflictOrd, isFirstInConflict: idx == 0, isPlaceholder: false))
                        aLine += 1; aId += 1
                    }
                }
                if theirs.isEmpty {
                    bRows.append(SidePaneRow(id: bId, lineNumber: nil, text: "", conflictSegIndex: segIdx, conflictOrdinal: conflictOrd, isFirstInConflict: true, isPlaceholder: true))
                    bId += 1
                } else {
                    for (idx, l) in theirs.enumerated() {
                        bRows.append(SidePaneRow(id: bId, lineNumber: bLine, text: l, conflictSegIndex: segIdx, conflictOrdinal: conflictOrd, isFirstInConflict: idx == 0, isPlaceholder: false))
                        bLine += 1; bId += 1
                    }
                }
                conflictOrd += 1
            }
        }
        leftRows = aRows
        rightRows = bRows
    }

    private func rebuildOutput() {
        guard let data else { outputRows = []; outputText = ""; return }
        var rows: [OutputPaneRow] = []
        var textLines: [String] = []
        var lineNum = 1
        var rowId = 0
        var conflictOrd = 0

        for (segIdx, seg) in data.segments.enumerated() {
            if case let .common(lines) = seg {
                for l in lines {
                    rows.append(OutputPaneRow(id: rowId, lineNumber: lineNum, text: l, source: .common, conflictOrdinal: nil, isFirstInConflict: false, isPlaceholder: false))
                    textLines.append(l)
                    lineNum += 1; rowId += 1
                }
                continue
            }
            guard case let .conflict(ours, base, theirs, oursLabel, theirsLabel) = seg else { continue }

            let chosen = selections[segIdx] ?? []
            if chosen.isEmpty {
                // Unresolved: display ancestor/base lines in purple if available (GitKraken style),
                // otherwise show a purple unresolved block; keep standard conflict markers in textLines.
                if let base, !base.isEmpty {
                    for (idx, l) in base.enumerated() {
                        rows.append(OutputPaneRow(id: rowId, lineNumber: lineNum, text: l, source: .unresolved, conflictOrdinal: conflictOrd, isFirstInConflict: idx == 0, isPlaceholder: false))
                        lineNum += 1; rowId += 1
                    }
                } else {
                    rows.append(OutputPaneRow(id: rowId, lineNumber: nil, text: "", source: .unresolved, conflictOrdinal: conflictOrd, isFirstInConflict: true, isPlaceholder: true))
                    rowId += 1
                }
                textLines.append("<<<<<<< \(oursLabel.isEmpty ? "HEAD" : oursLabel)")
                textLines += ours
                if let base {
                    textLines.append("|||||||")
                    textLines += base
                }
                textLines.append("=======")
                textLines += theirs
                textLines.append(">>>>>>> \(theirsLabel.isEmpty ? "theirs" : theirsLabel)")
            } else {
                var first = true
                for side in chosen {
                    let sideLines = (side == .a) ? ours : theirs
                    let source: OutputPaneRow.Source = (side == .a) ? .a : .b
                    for l in sideLines {
                        rows.append(OutputPaneRow(id: rowId, lineNumber: lineNum, text: l, source: source, conflictOrdinal: conflictOrd, isFirstInConflict: first, isPlaceholder: false))
                        textLines.append(l)
                        lineNum += 1; rowId += 1; first = false
                    }
                }
                if first {
                    // User selected a side that deleted all lines in this hunk; keep a scroll anchor.
                    let deletedSource: OutputPaneRow.Source = (chosen.first == .a) ? .a : .b
                    rows.append(OutputPaneRow(id: rowId, lineNumber: nil, text: "(deleted)", source: deletedSource, conflictOrdinal: conflictOrd, isFirstInConflict: true, isPlaceholder: false))
                    rowId += 1
                }
            }
            conflictOrd += 1
        }

        outputRows = rows
        applyingText = true
        outputText = textLines.joined(separator: "\n") + (data.trailingNewline ? "\n" : "")
        editedByHand = false
        DispatchQueue.main.async { applyingText = false }
    }

    private func displayLine(_ l: String) -> String {
        l.isEmpty ? " " : l.replacingOccurrences(of: "\t", with: "    ")
    }

    private func save(resolve: Bool) {
        let hasMarkers = outputText.split(separator: "\n", omittingEmptySubsequences: false).contains {
            $0.hasPrefix("<<<<<<<") || $0.hasPrefix(">>>>>>>")
        }
        let go = { Task { _ = await store.saveMerge(file, content: outputText, resolve: resolve) } }
        if resolve && hasMarkers {
            store.ask(
                "Unresolved conflicts remain",
                "Some conflicts have not been resolved yet. Save and mark the file resolved anyway?",
                confirm: "Save & Resolve"
            ) { _ = go() }
        } else {
            _ = go()
        }
    }
}
