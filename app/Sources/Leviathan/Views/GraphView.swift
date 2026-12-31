import AppKit
import SwiftUI

struct GraphMetrics: Equatable {
    let compact: Bool

    var rowHeight: CGFloat { compact ? 22 : 28 }
    var laneWidth: CGFloat { compact ? 10 : 18 }
    var lineWidth: CGFloat { compact ? 1.5 : 2.2 }
    var elbowRadius: CGFloat { compact ? 3 : 4 }
    var nodeRadius: CGFloat { compact ? 3.5 : 9 }
    var graphInset: CGFloat { 8 }
    var pillHeight: CGFloat { compact ? 16 : 20 }
    var dashStyle: StrokeStyle {
        StrokeStyle(lineWidth: lineWidth, lineCap: .round, dash: compact ? [1.2, 3] : [1.5, 4])
    }

    func laneX(_ c: UInt64) -> CGFloat { CGFloat(c) * laneWidth + laneWidth / 2 + graphInset }
}

private let maxLanes = 24

enum GraphColumnID: String, CaseIterable, Identifiable {
    case refs, graph, message, author, date, sha
    var id: String { rawValue }

    var title: String {
        switch self {
        case .refs: "BRANCH / TAG"
        case .graph: "GRAPH"
        case .message: "COMMIT MESSAGE"
        case .author: "AUTHOR"
        case .date: "DATE"
        case .sha: "SHA"
        }
    }

    var menuTitle: String {
        switch self {
        case .refs: "Branch / Tag"
        case .graph: "Graph"
        case .message: "Commit Message"
        case .author: "Author"
        case .date: "Date"
        case .sha: "SHA"
        }
    }

    static let defaultOrder: [GraphColumnID] = [.refs, .graph, .message, .author, .date, .sha]
}

struct GraphLayout {
    let columns: [GraphColumnID]
    let refsWidth: CGFloat
    let graphWidth: CGFloat
    let authorWidth: CGFloat
    let dateWidth: CGFloat
    let shaWidth: CGFloat
    let showGraph: Bool
    let metrics: GraphMetrics
    var dateCompact = false
    var authorHeaderIcon = false
    var messageHeaderIcon = false
    var dateHeaderIcon = false

    var refsImmediatelyBeforeGraph: Bool {
        guard let r = columns.firstIndex(of: .refs), let g = columns.firstIndex(of: .graph) else { return false }
        return r + 1 == g
    }

    var messageIndex: Int { columns.firstIndex(of: .message) ?? 2 }

    func width(for col: GraphColumnID) -> CGFloat? {
        switch col {
        case .refs: refsWidth
        case .graph: graphWidth
        case .message: nil
        case .author: authorWidth
        case .date: dateWidth
        case .sha: shaWidth
        }
    }

    /// Left edge of the selection highlight: GitKraken starts the streak at the
    /// commit-node center, with the node itself forming the rounded cap.
    func selectionHighlightStartX(in size: CGSize, nodeColumn: UInt64?) -> CGFloat? {
        guard showGraph, let nodeColumn else { return nil }
        let gear: CGFloat = 24
        let fixed = columns.reduce(CGFloat(0)) { $0 + (width(for: $1) ?? 0) }
        let messageWidth = max(0, size.width - fixed - gear)
        var x: CGFloat = 0
        for col in columns {
            if col == .graph { return x + metrics.laneX(nodeColumn) }
            x += col == .message ? messageWidth : (width(for: col) ?? 0)
        }
        return nil
    }

    /// Selection highlight covers every visible column except BRANCH / TAG,
    /// and begins at the commit node when the graph column is visible.
    func selectionHighlightRects(in size: CGSize, nodeColumn: UInt64?) -> [CGRect] {
        let gear: CGFloat = 24
        let fixed = columns.reduce(CGFloat(0)) { $0 + (width(for: $1) ?? 0) }
        let messageWidth = max(0, size.width - fixed - gear)
        func colWidth(_ col: GraphColumnID) -> CGFloat {
            col == .message ? messageWidth : (width(for: col) ?? 0)
        }
        var rects: [CGRect] = []
        var x: CGFloat = 0
        var spanStart: CGFloat?
        func closeSpan(at end: CGFloat) {
            if let start = spanStart, end > start {
                rects.append(CGRect(x: start, y: 0, width: end - start, height: size.height))
            }
            spanStart = nil
        }
        for col in columns {
            if col == .refs {
                closeSpan(at: x)
            } else if spanStart == nil {
                spanStart = x
            }
            x += colWidth(col)
        }
        if spanStart == nil { spanStart = x }
        closeSpan(at: x + gear)

        guard let startX = selectionHighlightStartX(in: size, nodeColumn: nodeColumn) else { return rects }
        var graphX: CGFloat = 0
        for col in columns {
            if col == .graph { break }
            graphX += colWidth(col)
        }
        let graphMaxX = graphX + graphWidth
        return rects.compactMap { r in
            if r.maxX <= graphX || r.minX >= graphMaxX { return r }
            let start = max(r.minX, startX)
            guard start < r.maxX else { return nil }
            return CGRect(x: start, y: r.minY, width: r.maxX - start, height: r.height)
        }
    }
}

private struct GraphSelectionShape: View {
    @Environment(\.appColors) private var colors
    let layout: GraphLayout
    let nodeColumn: UInt64?
    let fill: Bool
    let stroke: Bool

    var body: some View {
        GeometryReader { geo in
            let rects = layout.selectionHighlightRects(in: geo.size, nodeColumn: nodeColumn)
            let startX = layout.selectionHighlightStartX(in: geo.size, nodeColumn: nodeColumn)
            let radius = layout.metrics.nodeRadius
            ZStack(alignment: .topLeading) {
                ForEach(Array(rects.enumerated()), id: \.offset) { _, r in
                    let roundLeading = startX.map { abs(r.minX - $0) < 0.5 } ?? false
                    let shape = UnevenRoundedRectangle(
                        topLeadingRadius: roundLeading ? radius : 0,
                        bottomLeadingRadius: roundLeading ? radius : 0
                    )
                    if fill {
                        shape
                            .fill(Color.accentColor.opacity(0.16))
                            .frame(width: r.width, height: r.height)
                            .offset(x: r.minX, y: r.minY)
                    }
                    if stroke {
                        shape
                            .strokeBorder(Color.accentColor, lineWidth: colors.highContrast ? 2 : 1)
                            .frame(width: r.width, height: r.height)
                            .offset(x: r.minX, y: r.minY)
                    }
                }
            }
        }
        .allowsHitTesting(false)
    }
}

private struct GraphRowHighlight: ViewModifier {
    @Environment(\.appColors) private var colors
    let selected: Bool
    let layout: GraphLayout
    let nodeColumn: UInt64?
    @State private var hovering = false

    func body(content: Content) -> some View {
        content
            .background {
                if selected {
                    GraphSelectionShape(layout: layout, nodeColumn: nodeColumn, fill: true, stroke: false)
                } else if hovering {
                    Color.primary.opacity(colors.highContrast ? 0.12 : 0.05)
                }
            }
            .overlay {
                if selected {
                    GraphSelectionShape(layout: layout, nodeColumn: nodeColumn, fill: false, stroke: true)
                }
            }
            .onHover { hovering = $0 }
    }
}

private extension View {
    func graphRowHighlight(selected: Bool, layout: GraphLayout, nodeColumn: UInt64?) -> some View {
        modifier(GraphRowHighlight(selected: selected, layout: layout, nodeColumn: nodeColumn))
    }
}

struct GraphView: View {
    @Environment(\.appColors) private var colors
    let store: RepoStore
    @FocusState private var focused: Bool

    @AppStorage("graphCol.order") private var columnOrderRaw = "refs,graph,message,author,date,sha"
    @AppStorage("graphCol.refs.width") private var refsWidth: Double = 190
    @AppStorage("graphCol.graph.width") private var customGraphWidth: Double = 0
    @AppStorage("graphCol.author.width") private var authorWidth: Double = 115
    @AppStorage("graphCol.date.width") private var dateWidth: Double = 88
    @AppStorage("graphCol.sha.width") private var shaWidth: Double = 68

    @AppStorage("graphCol.refs.show") private var showRefs = true
    @AppStorage("graphCol.author.show") private var showAuthor = true
    @AppStorage("graphCol.date.show") private var showDate = true
    @AppStorage("graphCol.sha.show") private var showSha = true
    @AppStorage("graphCol.compact") private var compactGraph = false
    @State private var tableWidth: CGFloat = 0

    private var columnOrder: [GraphColumnID] {
        let parsed = columnOrderRaw.split(separator: ",").compactMap { GraphColumnID(rawValue: String($0)) }
        var result: [GraphColumnID] = []
        for c in parsed where !result.contains(c) { result.append(c) }
        for c in GraphColumnID.defaultOrder where !result.contains(c) { result.append(c) }
        return result
    }

    private func isVisible(_ col: GraphColumnID, showGraph: Bool) -> Bool {
        switch col {
        case .refs: showRefs
        case .graph: showGraph
        case .message: true
        case .author: showAuthor
        case .date: showDate
        case .sha: showSha
        }
    }

    private func moveColumn(_ source: GraphColumnID, before target: GraphColumnID) {
        guard source != target else { return }
        var order = columnOrder
        guard let from = order.firstIndex(of: source), let to = order.firstIndex(of: target) else { return }
        order.remove(at: from)
        order.insert(source, at: to)
        columnOrderRaw = order.map(\.rawValue).joined(separator: ",")
    }

    private func resetColumns(compact: Bool = false) {
        columnOrderRaw = GraphColumnID.defaultOrder.map(\.rawValue).joined(separator: ",")
        refsWidth = compact ? 150 : 190
        customGraphWidth = 0
        authorWidth = compact ? 90 : 115
        dateWidth = 88
        shaWidth = 68
        showRefs = true
        showAuthor = true
        showDate = !compact
        showSha = true
        compactGraph = compact
    }

    private func widthBinding(for col: GraphColumnID, autoGraphWidth: CGFloat) -> (binding: Binding<Double>, range: ClosedRange<Double>, reset: (() -> Void)?)? {
        switch col {
        case .refs: return ($refsWidth, 80...420, nil)
        case .graph:
            return (
                Binding(
                    get: { customGraphWidth > 0 ? customGraphWidth : Double(autoGraphWidth) },
                    set: { customGraphWidth = $0 }
                ),
                64...520,
                { customGraphWidth = 0 }
            )
        case .message: return nil
        case .author: return ($authorWidth, 60...260, nil)
        case .date: return ($dateWidth, 60...180, nil)
        case .sha: return ($shaWidth, 54...120, nil)
        }
    }

    var body: some View {
        let showGraph = store.searchIDs == nil
        let metrics = GraphMetrics(compact: compactGraph)
        let lanes = min(max(store.maxWidth, 1), maxLanes)
        let autoGraphWidth = max(compactGraph ? 48 : 68, CGFloat(lanes) * metrics.laneWidth + metrics.graphInset * 2)
        let effectiveGraphWidth = customGraphWidth > 0 ? CGFloat(customGraphWidth) : autoGraphWidth
        let visible = columnOrder.filter { isVisible($0, showGraph: showGraph) }
        let collapsed = GraphColumnLayout.collapse(
            available: tableWidth,
            refs: CGFloat(refsWidth),
            graph: effectiveGraphWidth,
            author: CGFloat(authorWidth),
            date: CGFloat(dateWidth),
            sha: CGFloat(shaWidth),
            showRefs: showRefs,
            showGraph: showGraph,
            showAuthor: showAuthor,
            showDate: showDate,
            showSha: showSha
        )
        let layout = GraphLayout(
            columns: visible,
            refsWidth: CGFloat(collapsed.refs),
            graphWidth: CGFloat(collapsed.graph),
            authorWidth: CGFloat(collapsed.author),
            dateWidth: CGFloat(collapsed.date),
            shaWidth: CGFloat(collapsed.sha),
            showGraph: showGraph,
            metrics: metrics,
            dateCompact: collapsed.dateCompact,
            authorHeaderIcon: collapsed.authorHeader.isIcon,
            messageHeaderIcon: collapsed.messageHeader.isIcon,
            dateHeaderIcon: collapsed.dateHeader.isIcon
        )

        VStack(spacing: 0) {
            headerBar(layout: layout, autoGraphWidth: autoGraphWidth)
            Divider()

            ScrollViewReader { proxy in
                ScrollView {
                    let visibleRows = store.visibleRows
                    let showWIP = showGraph && (store.status?.isDirty == true)
                    let headRow = store.headRow
                    let wipColumn = headRow?.column ?? 0
                    let wipColor = headRow.map { Palette.lane($0.color) } ?? .secondary
                    let headRowIndex: Int? = showWIP ? visibleRows.firstIndex(where: { $0.id == store.headID }) : nil

                    LazyVStack(spacing: 0) {
                        if showWIP, let st = store.status {
                            WIPRow(store: store, status: st, layout: layout, column: wipColumn, color: wipColor)
                                .id("WIP")
                        }
                        ForEach(Array(visibleRows.enumerated()), id: \.element.id) { idx, row in
                            let isSelected: Bool = switch store.selection {
                            case .commit(let id): id == row.id
                            case .compare(let from, let to): from == row.id || to == row.id
                            default: false
                            }
                            let wipConn: WIPConnector = {
                                guard let hIdx = headRowIndex else { return .none }
                                if idx < hIdx { return .through(column: wipColumn, color: wipColor) }
                                if idx == hIdx { return .intoHead(column: wipColumn, color: wipColor) }
                                return .none
                            }()
                            CommitRow(store: store, row: row, selected: isSelected, layout: layout, wipConnector: wipConn) {
                                focused = true
                                if NSEvent.modifierFlags.contains(.command), case .commit(let cur) = store.selection, cur != row.id {
                                    store.compare(from: cur, to: row.id)
                                } else {
                                    store.selectCommit(row.id)
                                }
                            }
                            .id(row.id)
                        }
                        if store.hasMore, showGraph {
                            if Prefs.lazyLoadCommitsInGraph {
                                HStack(spacing: 6) {
                                    ProgressView().controlSize(.small)
                                    Text("Loading more commits…").font(.caption).foregroundStyle(.secondary)
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 10)
                                .onAppear { store.loadMore() }
                            } else {
                                Button("Load more commits") { store.loadMore() }
                                    .padding()
                            }
                        }
                    }
                }
                .onChange(of: store.scrollTarget, initial: true) { _, target in
                    guard let target else { return }
                    withAnimation(.easeOut(duration: 0.2)) { proxy.scrollTo(target, anchor: .center) }
                    store.scrollTarget = nil
                }
            }
            .focusable()
            .focused($focused)
            .focusEffectDisabled()
            .onKeyPress(.upArrow) { store.moveSelection(-1); return .handled }
            .onKeyPress(.downArrow) { store.moveSelection(1); return .handled }
        }
        .background(colors.surface)
        .background {
            GeometryReader { geo in
                Color.clear.preference(key: GraphTableWidthKey.self, value: geo.size.width)
            }
        }
        .onPreferenceChange(GraphTableWidthKey.self) { tableWidth = $0 }
        .animation(.easeInOut(duration: 0.16), value: layout.dateCompact)
        .animation(.easeInOut(duration: 0.16), value: layout.authorHeaderIcon)
        .animation(.easeInOut(duration: 0.16), value: layout.messageHeaderIcon)
    }

    private func headerBar(layout: GraphLayout, autoGraphWidth: CGFloat) -> some View {
        let msgIdx = layout.messageIndex
        return HStack(spacing: 0) {
            ForEach(Array(layout.columns.enumerated()), id: \.element.id) { idx, col in
                let afterMessage = idx > msgIdx
                GraphHeaderCell(
                    col: col,
                    width: layout.width(for: col),
                    iconHeader: (col == .author && layout.authorHeaderIcon)
                        || (col == .message && layout.messageHeaderIcon)
                        || (col == .date && layout.dateHeaderIcon),
                    resizeEdge: afterMessage ? .leading : .trailing,
                    resize: widthBinding(for: col, autoGraphWidth: autoGraphWidth),
                    onReorder: { src in moveColumn(src, before: col) }
                )
            }
            Menu {
                columnMenuItems
            } label: {
                Image(systemName: "slider.horizontal.3")
                    .font(.system(size: 10))
                    .foregroundStyle(.secondary)
                    .frame(width: 24, height: 24)
            }
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .fixedSize()
            .help("Configure graph columns (drag headers to reorder)")
        }
        .font(.system(size: 10, weight: .semibold))
        .foregroundStyle(.secondary)
        .frame(height: 24)
        .background(colors.panel)
        .contextMenu { columnMenuItems }
    }

    @ViewBuilder
    private var columnMenuItems: some View {
        Toggle("Branch / Tag", isOn: $showRefs)
        Toggle("Author", isOn: $showAuthor)
        Toggle("Date", isOn: $showDate)
        Toggle("SHA", isOn: $showSha)
        Divider()
        Toggle("Compact Graph Column", isOn: $compactGraph)
        Divider()
        Button("Reset Columns to Default Layout") { resetColumns(compact: false) }
        Button("Reset Columns to Compact Layout") { resetColumns(compact: true) }
    }
}

private enum ResizeEdge { case leading, trailing }

private struct GraphTableWidthKey: PreferenceKey {
    static var defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

private struct GraphHeaderCell: View {
    let col: GraphColumnID
    let width: CGFloat?
    var iconHeader = false
    let resizeEdge: ResizeEdge
    let resize: (binding: Binding<Double>, range: ClosedRange<Double>, reset: (() -> Void)?)?
    let onReorder: (GraphColumnID) -> Void

    @State private var dropHover = false

    private var iconName: String {
        switch col {
        case .author: "person"
        case .message: "text.bubble"
        case .date: "clock"
        default: "circle"
        }
    }

    var body: some View {
        Group {
            if iconHeader {
                Image(systemName: iconName)
                    .font(.system(size: 10, weight: .semibold))
                    .help(col.menuTitle)
            } else {
                Text(col.title)
                    .lineLimit(1)
            }
        }
            .padding(.horizontal, 8)
            .frame(maxWidth: width == nil ? .infinity : nil, alignment: .leading)
            .frame(width: width, alignment: .leading)
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .draggable("graphcol:\(col.rawValue)")
            .dropDestination(for: String.self) { items, _ in
                guard let raw = items.first, raw.hasPrefix("graphcol:"),
                      let src = GraphColumnID(rawValue: String(raw.dropFirst("graphcol:".count))),
                      src != col else { return false }
                onReorder(src)
                return true
            } isTargeted: { dropHover = $0 }
            .overlay(alignment: .leading) {
                if dropHover {
                    Rectangle().fill(Color.accentColor).frame(width: 2)
                }
            }
            .overlay(alignment: resizeEdge == .leading ? .leading : .trailing) {
                if let r = resize {
                    ColumnResizeHandle(
                        width: r.binding,
                        range: r.range,
                        invert: resizeEdge == .leading,
                        onReset: r.reset
                    )
                }
            }
            .help("Drag to reorder column")
    }
}

private struct ColumnResizeHandle: View {
    @Binding var width: Double
    let range: ClosedRange<Double>
    var invert: Bool = false
    var onReset: (() -> Void)? = nil

    @State private var startWidth: Double?
    @State private var hovering = false

    var body: some View {
        ZStack {
            Rectangle()
                .fill(hovering || startWidth != nil ? Color.accentColor.opacity(0.75) : Color.primary.opacity(0.14))
                .frame(width: 1)
        }
        .frame(width: 7)
        .frame(maxHeight: .infinity)
        .contentShape(Rectangle())
        .onHover { inside in
            hovering = inside
            if inside { NSCursor.resizeLeftRight.push() } else { NSCursor.pop() }
        }
        .onTapGesture(count: 2) { onReset?() }
        .gesture(
            DragGesture(minimumDistance: 1, coordinateSpace: .global)
                .onChanged { value in
                    let base = startWidth ?? width
                    if startWidth == nil { startWidth = width }
                    let delta = invert ? -Double(value.translation.width) : Double(value.translation.width)
                    width = min(max(base + delta, range.lowerBound), range.upperBound)
                }
                .onEnded { _ in startWidth = nil }
        )
    }
}

enum WIPConnector: Equatable {
    case none
    case through(column: UInt64, color: Color)
    case intoHead(column: UInt64, color: Color)
}

struct WIPRow: View {
    @Environment(\.appColors) private var colors
    let store: RepoStore
    let status: StatusInfo
    let layout: GraphLayout
    let column: UInt64
    let color: Color

    private var bandStartX: CGFloat {
        var x: CGFloat = 0
        for col in layout.columns {
            if col == .graph { return x + layout.metrics.laneX(column) }
            if let w = layout.width(for: col) { x += w } else { return 0 }
        }
        return 0
    }

    var body: some View {
        let m = layout.metrics
        let selected = store.selection == .wip
        HStack(spacing: 0) {
            ForEach(layout.columns) { col in
                switch col {
                case .graph:
                    Canvas { ctx, size in
                        let x = m.laneX(column)
                        let mid = size.height / 2
                        let wr: CGFloat = m.compact ? 4.5 : m.nodeRadius - 1
                        var line = Path()
                        line.move(to: CGPoint(x: x, y: mid + wr + 1.5))
                        line.addLine(to: CGPoint(x: x, y: size.height))
                        ctx.stroke(line, with: .color(color.opacity(0.9)), style: m.dashStyle)
                        let r = CGRect(x: x - wr, y: mid - wr, width: 2 * wr, height: 2 * wr)
                        ctx.fill(Path(ellipseIn: r), with: .color(colors.surface))
                        ctx.stroke(Path(ellipseIn: r), with: .color(color), style: StrokeStyle(lineWidth: m.compact ? 1.4 : 1.8, lineCap: .round, dash: m.compact ? [2, 2] : [2.5, 2.5]))
                    }
                    .frame(width: layout.graphWidth, height: m.rowHeight)
                case .message:
                    HStack(spacing: 10) {
                        Text("// WIP").font(.system(size: m.compact ? 11 : 11.5, weight: .semibold, design: .monospaced)).foregroundStyle(.primary.opacity(0.85))
                        if !status.unstaged.isEmpty { Label("\(status.unstaged.count)", systemImage: "pencil").foregroundStyle(Palette.modified) }
                        if !status.staged.isEmpty { Label("\(status.staged.count)", systemImage: "checkmark.circle").foregroundStyle(Palette.added) }
                        if !status.conflicted.isEmpty { Label("\(status.conflicted.count)", systemImage: "exclamationmark.triangle").foregroundStyle(Palette.removed) }
                    }
                    .font(.system(size: m.compact ? 11 : 11.5))
                    .padding(.horizontal, 8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                default:
                    Spacer().frame(width: layout.width(for: col) ?? 0)
                }
            }
            Spacer().frame(width: 24)
        }
        .frame(height: m.rowHeight)
        .background {
            let start = layout.showGraph ? bandStartX : 0
            HStack(spacing: 0) {
                Color.clear.frame(width: start)
                UnevenRoundedRectangle(
                    topLeadingRadius: start > 0 ? (m.rowHeight - 4) / 2 : 0,
                    bottomLeadingRadius: start > 0 ? (m.rowHeight - 4) / 2 : 0
                )
                .fill(LinearGradient(
                    colors: [color.opacity(0.14), color.opacity(0.04)],
                    startPoint: .leading,
                    endPoint: .trailing
                ))
                .padding(.vertical, 2)
            }
            .allowsHitTesting(false)
        }
        .overlay(alignment: .bottom) { Rectangle().fill(colors.separator).frame(height: 1) }
        .contentShape(Rectangle())
        .graphRowHighlight(selected: selected, layout: layout, nodeColumn: column)
        .onTapGesture { store.selectWIP() }
    }
}

struct CommitRow: View {
    @Environment(\.appColors) private var colors
    let store: RepoStore
    let row: GraphRow
    let selected: Bool
    let layout: GraphLayout
    var wipConnector: WIPConnector = .none
    let onSelect: () -> Void
    @State private var refsExpanded = false

    @ViewBuilder
    private var rowContextMenu: some View {
        if let idx = row.stashIndex,
           let stash = store.refs?.stashes.first(where: { $0.index == idx || $0.target == row.id }) {
            Button("Apply Stash") { store.applyStash(stash) }
            Button("Pop Stash") { store.popStash(stash) }
            Button("Create Branch from Stash…") { store.branchFromStash(stash) }
            Divider()
            Button("Copy Stash SHA") { store.copy(row.id) }
            Divider()
            Button("Drop Stash…", role: .destructive) { store.dropStash(stash) }
        } else {
            CommitMenu(store: store, row: row)
        }
    }

    var body: some View {
        HStack(spacing: 0) {
            ForEach(layout.columns) { col in
                cellView(for: col)
            }
            Spacer().frame(width: 24)
        }
        .font(.system(size: layout.metrics.compact ? 11.5 : 12))
        .frame(height: layout.metrics.rowHeight)
        .background {
            ZStack(alignment: .leading) {
                band
                Color.clear
                    .contentShape(Rectangle())
                    .onTapGesture(perform: onSelect)
                    .contextMenu { rowContextMenu }
            }
        }
        .overlay(alignment: .bottom) { Rectangle().fill(colors.separator).frame(height: 1).allowsHitTesting(false) }
        .graphRowHighlight(selected: selected, layout: layout, nodeColumn: row.column)
        .zIndex(refsExpanded ? 100 : 0)
    }

    private var hasRowRefs: Bool {
        !row.refs.isEmpty || store.worktrees.contains { $0.detached && !$0.isCurrent && $0.head == row.id }
    }

    @ViewBuilder
    private func cellView(for col: GraphColumnID) -> some View {
        switch col {
        case .refs:
            HStack(spacing: 0) {
                if hasRowRefs {
                    RefPills(store: store, row: row, compact: layout.metrics.compact, expanded: $refsExpanded)
                        .layoutPriority(1)
                    if layout.refsImmediatelyBeforeGraph {
                        Rectangle().fill(Palette.lane(row.color).opacity(0.75)).frame(height: layout.metrics.compact ? 1.2 : 1.5).frame(minWidth: 4)
                            .allowsHitTesting(false)
                    }
                }
            }
            .padding(.leading, 8)
            .padding(.trailing, layout.refsImmediatelyBeforeGraph ? 0 : 8)
            .frame(width: layout.refsWidth, height: layout.metrics.rowHeight, alignment: .leading)
        case .graph:
            GraphCell(
                row: row,
                isHead: row.refs.contains { $0.isCurrent || $0.kind == "head" },
                showRefConnector: layout.refsImmediatelyBeforeGraph && hasRowRefs,
                wipConnector: wipConnector,
                metrics: layout.metrics
            )
            .frame(width: layout.graphWidth, height: layout.metrics.rowHeight)
            .clipped()
            .contentShape(Rectangle())
            .onTapGesture(perform: onSelect)
            .contextMenu { rowContextMenu }
        case .message:
            Text(row.summary)
                .lineLimit(1)
                .truncationMode(.tail)
                .padding(.horizontal, 8)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .contentShape(Rectangle())
                .onTapGesture(perform: onSelect)
                .contextMenu { rowContextMenu }
        case .author:
            Text(row.author)
                .lineLimit(1)
                .truncationMode(.tail)
                .foregroundStyle(.secondary)
                .padding(.horizontal, 8)
                .frame(width: layout.authorWidth, alignment: .leading)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
                .onTapGesture(perform: onSelect)
                .contextMenu { rowContextMenu }
        case .date:
            Text(layout.dateCompact ? Fmt.shortDay(row.time) : Fmt.ago(row.time))
                .lineLimit(1)
                .truncationMode(.tail)
                .foregroundStyle(.secondary)
                .padding(.horizontal, 8)
                .frame(width: layout.dateWidth, alignment: .leading)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
                .onTapGesture(perform: onSelect)
                .contextMenu { rowContextMenu }
        case .sha:
            Text(row.shortId)
                .font(.system(size: 11, design: .monospaced))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 8)
                .frame(width: layout.shaWidth, alignment: .leading)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
                .onTapGesture(perform: onSelect)
                .contextMenu { rowContextMenu }
        }
    }

    private var bandStartX: CGFloat {
        var x: CGFloat = 0
        for col in layout.columns {
            if col == .graph {
                return x + layout.metrics.laneX(row.column)
            }
            if let w = layout.width(for: col) {
                x += w
            } else {
                // Graph sits after the flexible message column; start tint from row left.
                return 0
            }
        }
        return 0
    }

    private var band: some View {
        let start = layout.showGraph ? bandStartX : 0
        let color = Palette.lane(row.color)
        let r = (layout.metrics.rowHeight - 4) / 2
        return HStack(spacing: 0) {
            Color.clear.frame(width: start)
            UnevenRoundedRectangle(topLeadingRadius: start > 0 ? r : 0, bottomLeadingRadius: start > 0 ? r : 0)
                .fill(LinearGradient(
                    colors: [color.opacity(0.08), color.opacity(0.02)],
                    startPoint: .leading,
                    endPoint: .trailing
                ))
                .padding(.vertical, 2)
        }
        .allowsHitTesting(false)
    }
}

struct GraphPillModel: Hashable {
    var name: String
    var localBranch: BranchInfo? = nil
    var remoteBranch: BranchInfo? = nil
    var tagInfo: TagInfo? = nil
    var hasLocal = false
    var hasRemote = false
    var remoteRefName: String? = nil
    var head = false
    var current = false
    var worktree: WorktreeInfo? = nil
    var worktreePath: String? = nil
    var detachedWorktree = false

    var isLocal: Bool { hasLocal || localBranch != nil }
    var isRemote: Bool { hasRemote || remoteBranch != nil }
    var isRemoteOnly: Bool { isRemote && !isLocal }
    var isTag: Bool { tagInfo != nil }
    var primaryFullName: String? { localBranch?.fullName ?? remoteBranch?.fullName }
    var displayName: String { isRemoteOnly ? (remoteBranch?.name ?? remoteRefName ?? name) : name }
    var showWorktreeBadge: Bool {
        if let wt = worktree { return !wt.isMain || !wt.isCurrent }
        return worktreePath != nil
    }
    var worktreeBadgeLabel: String {
        if let wt = worktree { return wt.isMain ? "main" : "WT" }
        return "WT"
    }
    var worktreeBadgeColor: Color {
        if let wt = worktree {
            if wt.isCurrent { return Palette.added }
            return wt.isMain ? Palette.renamed : Palette.lane(4)
        }
        return Palette.lane(4)
    }
}

/// Combines a local branch and its remote counterpart into one pill.
struct RefPills: View {
    let store: RepoStore
    let row: GraphRow
    var compact: Bool = false
    private var color: Color { Palette.lane(row.color) }
    @Binding var expanded: Bool
    private var pillHeight: CGFloat { compact ? 16 : 20 }

    private var pills: [GraphPillModel] {
        var out: [GraphPillModel] = []
        let locals = store.refs?.local ?? []
        let remotes = store.refs?.remote ?? []
        let tags = store.refs?.tags ?? []
        let worktrees = store.worktrees

        for r in row.refs {
            let display = r.kind == "remote" ? String(r.name.split(separator: "/", maxSplits: 1).last ?? Substring(r.name)) : r.name
            if r.kind != "tag", r.kind != "head", let i = out.firstIndex(where: { $0.name == display && !$0.isTag && !$0.head }) {
                if r.kind == "remote" {
                    out[i].hasRemote = true
                    out[i].remoteRefName = r.name
                    out[i].remoteBranch = remotes.first(where: { $0.name == r.name })
                } else if r.kind == "local" {
                    out[i].hasLocal = true
                    out[i].localBranch = locals.first(where: { $0.name == r.name })
                    let wt = worktrees.first(where: { $0.branch == "refs/heads/\(r.name)" })
                    if out[i].worktree == nil { out[i].worktree = wt }
                    if out[i].worktreePath == nil {
                        out[i].worktreePath = r.worktreePath ?? (wt.flatMap { $0.isCurrent ? nil : $0.path })
                    }
                }
                out[i].current = out[i].current || r.isCurrent
                continue
            }
            var p = GraphPillModel(name: display)
            switch r.kind {
            case "local":
                p.hasLocal = true
                p.localBranch = locals.first(where: { $0.name == r.name })
                let wt = worktrees.first(where: { $0.branch == "refs/heads/\(r.name)" })
                p.worktree = wt
                p.worktreePath = r.worktreePath ?? (wt.flatMap { $0.isCurrent ? nil : $0.path })
            case "remote":
                p.hasRemote = true
                p.remoteRefName = r.name
                p.remoteBranch = remotes.first(where: { $0.name == r.name })
            case "tag":
                p.tagInfo = tags.first(where: { $0.name == r.name })
                p.name = r.name
            default:
                p.head = true
                if store.isLinkedWorktree {
                    p.worktree = worktrees.first(where: { $0.isCurrent })
                }
            }
            p.current = r.isCurrent
            out.append(p)
        }
        for wt in worktrees where wt.detached && !wt.isCurrent && wt.head == row.id {
            var p = GraphPillModel(name: wt.name)
            p.worktree = wt
            p.worktreePath = wt.path
            p.detachedWorktree = true
            out.append(p)
        }
        return out
    }

    @State private var collapseTask: Task<Void, Never>?
    @State private var collapsedWidth: CGFloat = 0
    @State private var hoveredPill: GraphPillModel?

    var body: some View {
        let all = pills
        if let first = all.first, all.count > 1 {
            let hiddenHasWorktree = all.dropFirst().contains { $0.showWorktreeBadge }
            let stackShape = RoundedRectangle(cornerRadius: 4)
            let hasCurrent = all.contains { $0.current }
            HStack(spacing: 3) {
                pill(first)
                HStack(spacing: 2) {
                    if hiddenHasWorktree {
                        Image(systemName: "rectangle.stack.fill")
                            .font(.system(size: 8, weight: .bold))
                            .foregroundStyle(Palette.lane(4))
                    }
                    Text("+\(all.count - 1)")
                        .font(.system(size: 9.5, weight: .bold))
                        .foregroundStyle(.primary)
                }
                .padding(.horizontal, 5)
                .frame(height: pillHeight)
                .background(RoundedRectangle(cornerRadius: 4).fill((hiddenHasWorktree ? Palette.lane(4) : color).opacity(0.26)))
                .overlay(RoundedRectangle(cornerRadius: 4).stroke((hiddenHasWorktree ? Palette.lane(4) : color).opacity(0.8), lineWidth: 1))
            }
            .frame(height: pillHeight, alignment: .leading)
            .background {
                GeometryReader { geo in
                    Color.clear
                        .onAppear { collapsedWidth = geo.size.width }
                        .onChange(of: geo.size.width) { _, w in collapsedWidth = w }
                }
            }
            .opacity(expanded ? 0 : 1)
            .onHover { inside in
                if inside {
                    collapseTask?.cancel()
                    expanded = true
                } else {
                    scheduleCollapse()
                }
            }
            .overlay(alignment: .topLeading) {
                if expanded {
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(Array(all.enumerated()), id: \.element) { idx, p in
                            if idx > 0 {
                                Rectangle()
                                    .fill(color.opacity(0.32))
                                    .frame(height: 1)
                            }
                            pill(p, stacked: true)
                        }
                    }
                    .clipShape(stackShape)
                    .background(
                        stackShape
                            .fill(Color(nsColor: .textBackgroundColor))
                            .shadow(color: .black.opacity(0.45), radius: 6, y: 3)
                    )
                    .overlay(
                        stackShape.stroke(
                            color.opacity(hasCurrent ? 1.0 : 0.72),
                            lineWidth: hasCurrent ? 1.4 : 1
                        )
                    )
                    .fixedSize(horizontal: true, vertical: true)
                    .onHover { inside in
                        if inside {
                            collapseTask?.cancel()
                        } else {
                            scheduleCollapse()
                        }
                    }
                }
            }
        } else if let first = all.first {
            pill(first)
        }
    }

    private func scheduleCollapse() {
        collapseTask?.cancel()
        collapseTask = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
            expanded = false
            hoveredPill = nil
        }
    }

    private func doubleClick(_ p: GraphPillModel) {
        if p.detachedWorktree, let wt = p.worktreePath {
            store.openWorktree(wt)
        } else if let local = p.localBranch {
            if !local.isHead { store.checkout(local) }
        } else if let remote = p.remoteBranch {
            store.checkout(remote)
        } else if let tag = p.tagInfo {
            store.checkoutCommit(tag.target)
        }
    }

    @ViewBuilder
    private func pillContent(_ p: GraphPillModel, isPinned: Bool) -> some View {
        HStack(spacing: 3.5) {
            if p.current {
                Image(systemName: "checkmark")
                    .font(.system(size: 8.5, weight: .heavy))
                    .foregroundStyle(color)
            }
            if isPinned {
                Image(systemName: "pin.fill")
                    .font(.system(size: 8))
                    .foregroundStyle(color)
            }
            if p.isTag {
                Image(systemName: "tag.fill")
                    .font(.system(size: 8.5))
                    .foregroundStyle(color)
            }
            if p.head {
                Image(systemName: "scope")
                    .font(.system(size: 8.5))
                    .foregroundStyle(color)
            }
            Text(p.displayName)
                .lineLimit(1)
                .truncationMode(.middle)
            if p.isLocal || p.isRemote {
                HStack(spacing: 2) {
                    if p.isLocal {
                        Image(systemName: "laptopcomputer")
                            .font(.system(size: 9.5, weight: .semibold))
                            .foregroundStyle(.primary.opacity(0.88))
                    }
                    if p.isRemote {
                        Image(systemName: "cloud.fill")
                            .font(.system(size: 9.5, weight: .semibold))
                            .foregroundStyle(Palette.renamed)
                    }
                }
            }
            if p.showWorktreeBadge {
                HStack(spacing: 2) {
                    Image(systemName: p.worktree?.isMain == true ? "house.fill" : "rectangle.stack.fill")
                        .font(.system(size: 7.5, weight: .bold))
                    Text(p.worktreeBadgeLabel)
                        .font(.system(size: 7.5, weight: .heavy))
                }
                .foregroundStyle(.white)
                .padding(.horizontal, 4)
                .padding(.vertical, 1)
                .background(Capsule().fill(p.worktreeBadgeColor))
            }
        }
    }

    private func handleDrop(_ items: [String], on p: GraphPillModel) -> Bool {
        guard let targetName = p.localBranch?.name ?? p.remoteBranch?.name,
              let first = items.first, first.hasPrefix("branch:") else { return false }
        let src = String(first.dropFirst("branch:".count))
        guard src != targetName else { return false }
        store.handleBranchDrop(source: src, target: targetName)
        return true
    }

    @ViewBuilder
    private func pillMenu(_ p: GraphPillModel) -> some View {
        if p.detachedWorktree, let wt = p.worktree {
            Button("Open Worktree (\(wt.name))") { store.openWorktree(wt.path) }
            Button("Reveal in Finder") { NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: wt.path)]) }
            Divider()
            Button("Remove Worktree…", role: .destructive) { store.removeWorktree(wt) }
        } else if let tag = p.tagInfo {
            TagMenu(store: store, tag: tag)
        } else {
            RefPillMenu(store: store, row: row, pill: p)
        }
    }

    private func pill(_ p: GraphPillModel, stacked: Bool = false) -> some View {
        let shape = RoundedRectangle(cornerRadius: 4)
        let isPinned = p.primaryFullName != nil && store.pinnedRef == p.primaryFullName
        let borderColor: Color = p.showWorktreeBadge && !p.current ? p.worktreeBadgeColor : color
        let baseFillOpacity: Double = p.isTag ? 0.12 : (p.current ? 0.30 : (p.isRemoteOnly ? 0.09 : 0.18))
        let fillOpacity: Double = stacked && hoveredPill == p ? min(baseFillOpacity + 0.12, 0.45) : baseFillOpacity
        let strokeOpacity: Double = p.current ? 1.0 : (p.showWorktreeBadge ? 0.92 : 0.72)
        let strokeStyle = p.isRemoteOnly
            ? StrokeStyle(lineWidth: 1, dash: [3.5, 2])
            : StrokeStyle(lineWidth: p.current ? 1.4 : (p.showWorktreeBadge ? 1.2 : 1))
        let dragPayload: String = p.localBranch.map { "branch:\($0.name)" } ?? p.remoteBranch.map { "branch:\($0.name)" } ?? ""

        let styled = pillContent(p, isPinned: isPinned)
            .font(.system(size: compact ? 9.5 : 10.5, weight: p.current ? .bold : .medium))
            .foregroundStyle(Color.primary.opacity(p.isRemoteOnly ? 0.88 : 1.0))
            .padding(.horizontal, 5.5)
            .frame(minWidth: stacked ? collapsedWidth : nil, maxWidth: stacked ? .infinity : nil, alignment: .leading)
            .frame(height: pillHeight)
            .background {
                if stacked {
                    Rectangle().fill(color.opacity(fillOpacity))
                } else {
                    shape.fill(color.opacity(fillOpacity))
                }
            }
            .overlay {
                if !stacked {
                    shape.stroke(borderColor.opacity(strokeOpacity), style: strokeStyle)
                }
            }
            .help(pillHelp(p))
            .contentShape(Rectangle())

        return styled
            .onHover { inside in
                if stacked {
                    hoveredPill = inside ? p : (hoveredPill == p ? nil : hoveredPill)
                }
            }
            .onTapGesture(count: 2) { doubleClick(p) }
            .onTapGesture { store.selectCommit(row.id) }
            .draggable(dragPayload)
            .dropDestination(for: String.self) { items, _ in handleDrop(items, on: p) }
            .contextMenu { pillMenu(p) }
    }

    private func pillHelp(_ p: GraphPillModel) -> String {
        if p.detachedWorktree, let wt = p.worktree {
            return "Detached worktree '\(wt.name)' (\(wt.path)). Double-click to open."
        }
        var kindParts: [String] = []
        if p.isLocal { kindParts.append("Local") }
        if p.isRemote { kindParts.append("Remote") }
        let kindTag = kindParts.isEmpty ? "" : " [\(kindParts.joined(separator: " + "))]"
        if let wt = p.worktree, p.showWorktreeBadge {
            if wt.isCurrent {
                return "\(p.displayName)\(kindTag) — checked out in this worktree '\(wt.name)' (\(wt.path))."
            }
            let whereText = wt.isMain ? "main worktree '\(wt.name)'" : "worktree '\(wt.name)'"
            return "\(p.displayName)\(kindTag) — checked out in \(whereText) (\(wt.path)). Double-click to open."
        }
        if let wtPath = p.worktreePath {
            return "\(p.displayName)\(kindTag) — checked out in worktree \(wtPath). Double-click to open worktree."
        }
        if p.current { return "\(p.displayName)\(kindTag) — checked out" }
        if p.isLocal || p.isRemote { return "\(p.displayName)\(kindTag) — double-click to check out" }
        return p.displayName
    }
}

struct GraphCell: View {
    @Environment(\.appColors) private var colors
    let row: GraphRow
    var isHead = false
    var showRefConnector = true
    var wipConnector: WIPConnector = .none
    var metrics = GraphMetrics(compact: false)

    var body: some View {
        let m = metrics
        let avatar = (!m.compact && Prefs.avatars) ? AvatarStore.shared.image(for: row.email) : nil
        Canvas { ctx, size in
            let h = size.height
            let mid = h / 2
            let bg = colors.surface
            let style = StrokeStyle(lineWidth: m.lineWidth, lineCap: .round, lineJoin: .round)

            func segment(_ e: Edge, _ y0: CGFloat, _ y1: CGFloat) {
                var p = Path()
                let a = CGPoint(x: m.laneX(e.from), y: y0)
                let b = CGPoint(x: m.laneX(e.to), y: y1)
                p.move(to: a)
                if abs(a.x - b.x) < 0.5 {
                    p.addLine(to: b)
                } else {
                    let verticalFirst = y0 == 0
                    let corner = verticalFirst ? CGPoint(x: a.x, y: b.y) : CGPoint(x: b.x, y: a.y)
                    let legIn = hypot(corner.x - a.x, corner.y - a.y)
                    let legOut = hypot(b.x - corner.x, b.y - corner.y)
                    let r = min(m.elbowRadius, legIn / 2, legOut / 2)
                    if r >= 1 {
                        p.addArc(tangent1End: corner, tangent2End: b, radius: r)
                    } else {
                        p.addLine(to: corner)
                    }
                    p.addLine(to: b)
                }
                ctx.stroke(p, with: .color(Palette.lane(e.color)), style: e.isDashed ? m.dashStyle : style)
            }
            let cx = m.laneX(row.column)
            let color = Palette.lane(row.color)

            switch wipConnector {
            case .none:
                break
            case .through(let wCol, let wColor):
                let wx = m.laneX(wCol)
                let topHasDash = row.top.contains { $0.from == wCol && $0.to == wCol && $0.isDashed }
                let botHasDash = row.bottom.contains { $0.from == wCol && $0.to == wCol && $0.isDashed }
                if !topHasDash {
                    var wp = Path()
                    wp.move(to: CGPoint(x: wx, y: 0))
                    wp.addLine(to: CGPoint(x: wx, y: mid))
                    ctx.stroke(wp, with: .color(wColor.opacity(0.9)), style: m.dashStyle)
                }
                if !botHasDash {
                    var wp = Path()
                    wp.move(to: CGPoint(x: wx, y: mid))
                    wp.addLine(to: CGPoint(x: wx, y: h))
                    ctx.stroke(wp, with: .color(wColor.opacity(0.9)), style: m.dashStyle)
                }
            case .intoHead(let wCol, let wColor):
                let topHasDash = row.top.contains { $0.from == wCol && $0.to == wCol && $0.isDashed }
                if !topHasDash {
                    let wx = m.laneX(wCol)
                    var wp = Path()
                    wp.move(to: CGPoint(x: wx, y: 0))
                    wp.addLine(to: CGPoint(x: wx, y: mid))
                    ctx.stroke(wp, with: .color(wColor.opacity(0.9)), style: m.dashStyle)
                }
            }

            if showRefConnector {
                var p = Path()
                p.move(to: CGPoint(x: 0, y: mid))
                p.addLine(to: CGPoint(x: cx, y: mid))
                ctx.stroke(p, with: .color(color.opacity(0.75)), lineWidth: m.compact ? 1.2 : 1.5)
            }

            let touches = { (e: Edge) in e.from == row.column || e.to == row.column }
            for e in row.top where !touches(e) { segment(e, 0, mid) }
            for e in row.bottom where !touches(e) { segment(e, mid, h) }
            for e in row.top where touches(e) { segment(e, 0, mid) }
            for e in row.bottom where touches(e) { segment(e, mid, h) }

            if row.isStash {
                let half: CGFloat = m.compact ? 5.5 : 8
                let box = CGRect(x: cx - half, y: mid - half, width: half * 2, height: half * 2)
                let boxPath = Path(roundedRect: box, cornerRadius: m.compact ? 2 : 3)
                ctx.fill(boxPath, with: .color(bg))
                ctx.fill(boxPath, with: .color(color.opacity(0.16)))
                ctx.stroke(boxPath, with: .color(color), style: StrokeStyle(lineWidth: m.compact ? 1.2 : 1.6, lineCap: .round, dash: m.compact ? [1.6, 1.8] : [2, 2.2]))
                ctx.draw(
                    Text(Image(systemName: "tray"))
                        .font(.system(size: m.compact ? 6.5 : 8.5, weight: .semibold))
                        .foregroundColor(color),
                    at: CGPoint(x: cx, y: mid)
                )
                return
            }

            if row.parents.count > 1 {
                let mr: CGFloat = m.compact ? 4 : 5.5
                let r = CGRect(x: cx - mr, y: mid - mr, width: mr * 2, height: mr * 2)
                ctx.fill(Path(ellipseIn: r.insetBy(dx: -1.5, dy: -1.5)), with: .color(bg))
                ctx.fill(Path(ellipseIn: r), with: .color(color))
                ctx.fill(Path(ellipseIn: r.insetBy(dx: m.compact ? 1.6 : 3, dy: m.compact ? 1.6 : 3)), with: .color(bg))
                return
            }
            let nr = m.nodeRadius
            let r = CGRect(x: cx - nr, y: mid - nr, width: nr * 2, height: nr * 2)
            if isHead {
                let halo: CGFloat = m.compact ? 2.5 : 4
                ctx.fill(Path(ellipseIn: r.insetBy(dx: -halo, dy: -halo)), with: .color(color.opacity(0.28)))
            }
            ctx.fill(Path(ellipseIn: r.insetBy(dx: m.compact ? -1 : -1.5, dy: m.compact ? -1 : -1.5)), with: .color(bg))
            ctx.fill(Path(ellipseIn: r), with: .color(color))
            if !m.compact {
                let inner = r.insetBy(dx: 1.8, dy: 1.8)
                if let avatar {
                    ctx.drawLayer { layer in
                        layer.clip(to: Path(ellipseIn: inner))
                        layer.draw(Image(nsImage: avatar), in: inner)
                    }
                } else {
                    ctx.draw(Text(Fmt.initials(row.author)).font(.system(size: 8.5, weight: .heavy)).foregroundColor(.black.opacity(0.82)), at: CGPoint(x: cx, y: mid))
                }
            }
        }
    }
}

/// Context-dependent menu when right-clicking a branch/remote ref pill on the commit graph.
struct RefPillMenu: View {
    let store: RepoStore
    let row: GraphRow
    let pill: GraphPillModel

    var body: some View {
        let current = store.status?.branch ?? "HEAD"
        let local = pill.localBranch
        let remote = pill.remoteBranch
        let isHeadBranch = local?.isHead == true
        let linkedWT = local.flatMap { store.worktree(forBranch: $0.fullName) }
        let targetName = local?.name ?? remote?.name ?? pill.name

        if isHeadBranch {
            Button("Pull (fast-forward if possible)") { store.pull("merge") }
            Button("Pull (fast-forward only)") { store.pull("ff-only") }
            Button("Pull (rebase)") { store.pull("rebase") }
            Button("Push \(targetName)") { store.push() }
            Button("Force Push \(targetName) (with lease)") { store.push(force: true) }
            if let local {
                let candidates = store.refs?.remote ?? []
                if !candidates.isEmpty {
                    Menu("Set Upstream") {
                        ForEach(candidates) { r in Button(r.name) { store.setUpstream(local, r.name) } }
                    }
                }
            }
            Divider()
        } else {
            if let wtPath = pill.worktreePath {
                Button("Open Worktree (\(wtPath.fileName))") { store.openWorktree(wtPath) }
            } else if let local {
                Button("Check Out \(local.name)") { store.checkout(local) }
            } else if let remote {
                Button("Check Out \(remote.name)") { store.checkout(remote) }
            }
            Button("Check Out Commit (detached)") { store.checkoutCommit(row.id) }
            Divider()
            Button("Merge \(targetName) into \(current)") { store.merge(targetName) }
            Menu("Merge Options") {
                Button("Fast-Forward Only (--ff-only)") { store.merge(targetName, mode: "ff-only") }
                Button("Create Merge Commit (--no-ff)") { store.merge(targetName, mode: "no-ff") }
                Button("Squash Merge (--squash)") { store.merge(targetName, mode: "squash") }
            }
            Button("Rebase \(current) onto \(targetName)") { store.rebase(onto: targetName) }
            Divider()
        }

        if pill.worktreePath == nil && !isHeadBranch {
            Menu("Create Worktree From") {
                Button(targetName) { store.openCreateWorktree(prefill: targetName) }
                Button("Commit \(row.shortId)") { store.openCreateWorktree(prefill: row.id) }
            }
        } else {
            Button("Create Worktree Here…") { store.openCreateWorktree(prefill: row.id) }
        }

        Divider()
        Button("Create Branch Here…") { store.newBranch(from: row.id) }
        Menu("Reset \(current) to This Commit") {
            Button("Soft: keep all changes staged") { store.reset(row.id, mode: "soft") }
            Button("Mixed: keep working copy, unstage") { store.reset(row.id, mode: "mixed") }
            Button("Hard: discard all changes") { store.reset(row.id, mode: "hard") }
        }
        if row.id == store.headID {
            Button("Edit Commit Message…") { store.editCommitMessage(row) }
        }
        Button("Interactive Rebase from Here…") { store.interactiveRebase(from: row) }
        Button("Cherry-pick Commit") { store.cherryPick(row.id) }
        Button("Revert Commit") { store.revert(row.id) }
        if row.parents.count <= 1 {
            Button("Drop Commit…", role: .destructive) { store.dropCommit(row) }
        }

        if let local, store.forge?.authenticated == true {
            Divider()
            if let pr = store.pr(for: local.name) {
                Button("Open \(store.forge?.noun ?? "Pull Request") #\(pr.number)") { store.openURL(pr.url) }
            } else if local.isHead {
                Button("Create \(store.forge?.noun ?? "Pull Request")…") { store.showCreatePR = true }
            }
        }

        Divider()
        Button("Apply Patch…") { store.applyPatch() }
        Button("Create Patch from Commit…") { store.createPatchFromCommit(row) }

        if local != nil || remote != nil {
            Divider()
            if let local {
                Button("Rename \(local.name)…") { store.renameBranch(local) }
            }
            if let wt = linkedWT, let local {
                Button("Remove Worktree (\(wt.name))…", role: .destructive) { store.removeWorktree(wt, deleteBranch: false) }
                Button("Remove Worktree & Delete \(local.name)…", role: .destructive) { store.removeWorktree(wt, deleteBranch: true) }
            } else if let local, !local.isHead {
                Button("Delete \(local.name)…", role: .destructive) { store.deleteBranch(local) }
            }
            if let remote {
                Button("Delete \(remote.name)…", role: .destructive) { store.deleteBranch(remote) }
            }
            if let local, let remote, !local.isHead, linkedWT == nil {
                Button("Delete \(local.name) and \(remote.name)…", role: .destructive) { store.deleteBranchBoth(local: local, remote: remote) }
            }
        }

        Divider()
        Button("Copy Branch Name") { store.copy(targetName) }
        Button("Copy Commit SHA") { store.copy(row.id) }
        Button("Copy Commit Message") { store.copy(row.summary) }

        if let fullName = pill.primaryFullName {
            Divider()
            let isPinned = store.pinnedRef == fullName
            let isSolo = store.soloRefs.contains(fullName)
            let isHidden = store.hiddenRefs.contains(fullName)
            Button(isPinned ? "Unpin from Left" : "Pin to Left") { store.togglePinRef(fullName) }
            Button(isSolo ? "Unsolo \(targetName)" : "Solo \(targetName)") { store.toggleSolo(fullName) }
            Button(isHidden ? "Show \(targetName)" : "Hide \(targetName)") { store.toggleHide(fullName) }
        }

        Divider()
        Button("Create Tag Here…") { store.newTag(at: row.id, annotated: false) }
        Button("Create Annotated Tag Here…") { store.newTag(at: row.id, annotated: true) }
    }
}

struct CommitMenu: View {
    let store: RepoStore
    let row: GraphRow

    var body: some View {
        let current = store.status?.branch ?? "HEAD"
        let branches = row.refs.filter { $0.kind == "local" && !$0.isCurrent }
        let remotes = row.refs.filter { $0.kind == "remote" }

        ForEach(branches, id: \.self) { b in
            if let wtPath = b.worktreePath {
                Button("Open Worktree for \(b.name) (\(wtPath.fileName))") { store.openWorktree(wtPath) }
            } else if let info = store.refs?.local.first(where: { $0.name == b.name }) {
                Button("Check Out \(b.name)") { store.checkout(info) }
            }
        }
        Button("Check Out Commit (detached)") { store.checkoutCommit(row.id) }
        Button("Create Branch Here…") { store.newBranch(from: row.id) }
        Button("Create Worktree Here…") { store.openCreateWorktree(prefill: row.id) }
        Divider()
        if let head = store.headID, head != row.id {
            Button("Compare with HEAD") { store.compare(from: row.id, to: head) }
        }
        if case .commit(let sel) = store.selection, sel != row.id {
            Button("Compare with Selected (\(sel.prefix(7)))") { store.compare(from: sel, to: row.id) }
        }
        Divider()
        ForEach(branches, id: \.self) { b in
            Button("Merge \(b.name) into \(current)") { store.merge(b.name) }
            Menu("Merge \(b.name) Options") {
                Button("Fast-Forward Only (--ff-only)") { store.merge(b.name, mode: "ff-only") }
                Button("Create Merge Commit (--no-ff)") { store.merge(b.name, mode: "no-ff") }
                Button("Squash Merge (--squash)") { store.merge(b.name, mode: "squash") }
            }
            Button("Rebase \(current) onto \(b.name)") { store.rebase(onto: b.name) }
        }
        if row.id == store.headID {
            Button("Edit Commit Message…") { store.editCommitMessage(row) }
        }
        Button("Interactive Rebase from Here…") { store.interactiveRebase(from: row) }
        Button("Cherry-pick Commit") { store.cherryPick(row.id) }
        Button("Cherry-pick (No Commit)") { store.cherryPick(row.id, noCommit: true) }
        Button("Revert Commit") { store.revert(row.id) }
        Button("Revert (No Commit)") { store.revert(row.id, noCommit: true) }
        if row.parents.count <= 1 {
            Button("Drop Commit…", role: .destructive) { store.dropCommit(row) }
        }
        Menu("Reset \(current) to This Commit") {
            Button("Soft: keep all changes staged") { store.reset(row.id, mode: "soft") }
            Button("Mixed: keep working copy, unstage") { store.reset(row.id, mode: "mixed") }
            Button("Hard: discard all changes") { store.reset(row.id, mode: "hard") }
        }
        if !branches.isEmpty || !remotes.isEmpty {
            Divider()
            ForEach(branches, id: \.self) { b in
                if let info = store.refs?.local.first(where: { $0.name == b.name }), b.worktreePath == nil {
                    Button("Delete \(b.name)…", role: .destructive) { store.deleteBranch(info) }
                    if let rem = store.refs?.remote.first(where: { $0.name.hasSuffix("/" + b.name) }) {
                        Button("Delete \(b.name) and \(rem.name)…", role: .destructive) { store.deleteBranchBoth(local: info, remote: rem) }
                    }
                }
            }
        }
        Divider()
        Button("Create Patch from Commit…") { store.createPatchFromCommit(row) }
        Button("Apply Patch…") { store.applyPatch() }
        Divider()
        Button("Copy SHA") { store.copy(row.id) }
        Button("Copy Message") { store.copy(row.summary) }
        Divider()
        Button("Create Tag Here…") { store.newTag(at: row.id, annotated: false) }
        Button("Create Annotated Tag Here…") { store.newTag(at: row.id, annotated: true) }
    }
}
