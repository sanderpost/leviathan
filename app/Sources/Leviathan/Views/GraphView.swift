import AppKit
import SwiftUI

private let rowHeight: CGFloat = 28
private let laneWidth: CGFloat = 18
private let lineWidth: CGFloat = 2.2
private let elbowRadius: CGFloat = 4
private let nodeRadius: CGFloat = 9
private let graphInset: CGFloat = 8
private func laneX(_ c: Int) -> CGFloat { CGFloat(c) * laneWidth + laneWidth / 2 + graphInset }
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
}

struct GraphView: View {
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

    private func resetColumns() {
        columnOrderRaw = GraphColumnID.defaultOrder.map(\.rawValue).joined(separator: ",")
        refsWidth = 190
        customGraphWidth = 0
        authorWidth = 115
        dateWidth = 88
        shaWidth = 68
        showRefs = true
        showAuthor = true
        showDate = true
        showSha = true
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
        let lanes = min(max(store.maxWidth, 1), maxLanes)
        let autoGraphWidth = max(68, CGFloat(lanes) * laneWidth + graphInset * 2)
        let effectiveGraphWidth = customGraphWidth > 0 ? CGFloat(customGraphWidth) : autoGraphWidth
        let visible = columnOrder.filter { isVisible($0, showGraph: showGraph) }
        let layout = GraphLayout(
            columns: visible,
            refsWidth: CGFloat(refsWidth),
            graphWidth: effectiveGraphWidth,
            authorWidth: CGFloat(authorWidth),
            dateWidth: CGFloat(dateWidth),
            shaWidth: CGFloat(shaWidth),
            showGraph: showGraph
        )

        VStack(spacing: 0) {
            headerBar(layout: layout, autoGraphWidth: autoGraphWidth)
            Divider()

            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(spacing: 0) {
                        if showGraph, let st = store.status, st.isDirty {
                            WIPRow(store: store, status: st, layout: layout, column: store.headRow?.column ?? 0)
                                .id("WIP")
                        }
                        ForEach(store.visibleRows) { row in
                            let isSelected: Bool = switch store.selection {
                            case .commit(let id): id == row.id
                            case .compare(let from, let to): from == row.id || to == row.id
                            default: false
                            }
                            CommitRow(store: store, row: row, selected: isSelected, layout: layout) {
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
                            Button("Load more commits") { store.loadMore() }
                                .padding()
                        }
                    }
                }
                .onChange(of: store.scrollTarget) { _, target in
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
        .background(Color(nsColor: .textBackgroundColor))
    }

    private func headerBar(layout: GraphLayout, autoGraphWidth: CGFloat) -> some View {
        let msgIdx = layout.messageIndex
        return HStack(spacing: 0) {
            ForEach(Array(layout.columns.enumerated()), id: \.element.id) { idx, col in
                let afterMessage = idx > msgIdx
                GraphHeaderCell(
                    col: col,
                    width: layout.width(for: col),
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
        .background(.bar)
        .contextMenu { columnMenuItems }
    }

    @ViewBuilder
    private var columnMenuItems: some View {
        Toggle("Branch / Tag", isOn: $showRefs)
        Toggle("Author", isOn: $showAuthor)
        Toggle("Date", isOn: $showDate)
        Toggle("SHA", isOn: $showSha)
        Divider()
        Button("Reset Column Layout") { resetColumns() }
    }
}

private enum ResizeEdge { case leading, trailing }

private struct GraphHeaderCell: View {
    let col: GraphColumnID
    let width: CGFloat?
    let resizeEdge: ResizeEdge
    let resize: (binding: Binding<Double>, range: ClosedRange<Double>, reset: (() -> Void)?)?
    let onReorder: (GraphColumnID) -> Void

    @State private var dropHover = false

    var body: some View {
        Text(col.title)
            .lineLimit(1)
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

struct WIPRow: View {
    let store: RepoStore
    let status: StatusInfo
    let layout: GraphLayout
    let column: Int

    var body: some View {
        HStack(spacing: 0) {
            ForEach(layout.columns) { col in
                switch col {
                case .graph:
                    Canvas { ctx, size in
                        let x = laneX(column)
                        let mid = size.height / 2
                        var line = Path()
                        line.move(to: CGPoint(x: x, y: mid + nodeRadius))
                        line.addLine(to: CGPoint(x: x, y: size.height))
                        ctx.stroke(line, with: .color(.secondary.opacity(0.8)), style: StrokeStyle(lineWidth: lineWidth, dash: [3, 3]))
                        let r = CGRect(x: x - nodeRadius + 1, y: mid - nodeRadius + 1, width: 2 * nodeRadius - 2, height: 2 * nodeRadius - 2)
                        ctx.stroke(Path(ellipseIn: r), with: .color(.secondary), style: StrokeStyle(lineWidth: 1.6, dash: [2.5, 2]))
                    }
                    .frame(width: layout.graphWidth, height: rowHeight)
                case .message:
                    HStack(spacing: 10) {
                        Text("// WIP").font(.system(size: 11.5, weight: .semibold, design: .monospaced)).foregroundStyle(.secondary)
                        if !status.unstaged.isEmpty { Label("\(status.unstaged.count)", systemImage: "pencil").foregroundStyle(Palette.modified) }
                        if !status.staged.isEmpty { Label("\(status.staged.count)", systemImage: "checkmark.circle").foregroundStyle(Palette.added) }
                        if !status.conflicted.isEmpty { Label("\(status.conflicted.count)", systemImage: "exclamationmark.triangle").foregroundStyle(Palette.removed) }
                    }
                    .font(.system(size: 11.5))
                    .padding(.horizontal, 8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                default:
                    Spacer().frame(width: layout.width(for: col) ?? 0)
                }
            }
            Spacer().frame(width: 24)
        }
        .frame(height: rowHeight)
        .overlay(alignment: .bottom) { Rectangle().fill(Color.primary.opacity(0.05)).frame(height: 1) }
        .contentShape(Rectangle())
        .rowHighlight(selected: store.selection == .wip)
        .onTapGesture { store.selectWIP() }
    }
}

struct CommitRow: View {
    let store: RepoStore
    let row: GraphRow
    let selected: Bool
    let layout: GraphLayout
    let onSelect: () -> Void
    @State private var refsExpanded = false

    var body: some View {
        HStack(spacing: 0) {
            ForEach(layout.columns) { col in
                cellView(for: col)
            }
            Spacer().frame(width: 24)
        }
        .font(.system(size: 12))
        .frame(height: rowHeight)
        .background {
            ZStack(alignment: .leading) {
                band
                Color.clear
                    .contentShape(Rectangle())
                    .onTapGesture(perform: onSelect)
                    .contextMenu { CommitMenu(store: store, row: row) }
            }
        }
        .overlay(alignment: .bottom) { Rectangle().fill(Color.primary.opacity(0.05)).frame(height: 1).allowsHitTesting(false) }
        .rowHighlight(selected: selected, tint: Palette.lane(row.color))
        .zIndex(refsExpanded ? 100 : 0)
    }

    @ViewBuilder
    private func cellView(for col: GraphColumnID) -> some View {
        switch col {
        case .refs:
            HStack(spacing: 0) {
                if !row.refs.isEmpty {
                    RefPills(store: store, row: row, expanded: $refsExpanded)
                        .layoutPriority(1)
                    if layout.refsImmediatelyBeforeGraph {
                        Rectangle().fill(Palette.lane(row.color).opacity(0.75)).frame(height: 1.5).frame(minWidth: 4)
                            .allowsHitTesting(false)
                    }
                }
            }
            .padding(.leading, 8)
            .padding(.trailing, layout.refsImmediatelyBeforeGraph ? 0 : 8)
            .frame(width: layout.refsWidth, height: rowHeight, alignment: .leading)
        case .graph:
            GraphCell(
                row: row,
                isHead: row.refs.contains { $0.isCurrent || $0.kind == "head" },
                showRefConnector: layout.refsImmediatelyBeforeGraph
            )
            .frame(width: layout.graphWidth, height: rowHeight)
            .clipped()
            .contentShape(Rectangle())
            .onTapGesture(perform: onSelect)
            .contextMenu { CommitMenu(store: store, row: row) }
        case .message:
            Text(row.summary)
                .lineLimit(1)
                .padding(.horizontal, 8)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .contentShape(Rectangle())
                .onTapGesture(perform: onSelect)
                .contextMenu { CommitMenu(store: store, row: row) }
        case .author:
            Text(row.author)
                .lineLimit(1)
                .foregroundStyle(.secondary)
                .padding(.horizontal, 8)
                .frame(width: layout.authorWidth, alignment: .leading)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
                .onTapGesture(perform: onSelect)
                .contextMenu { CommitMenu(store: store, row: row) }
        case .date:
            Text(Fmt.ago(row.time))
                .lineLimit(1)
                .foregroundStyle(.secondary)
                .padding(.horizontal, 8)
                .frame(width: layout.dateWidth, alignment: .leading)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
                .onTapGesture(perform: onSelect)
                .contextMenu { CommitMenu(store: store, row: row) }
        case .sha:
            Text(row.shortId)
                .font(.system(size: 11, design: .monospaced))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 8)
                .frame(width: layout.shaWidth, alignment: .leading)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
                .onTapGesture(perform: onSelect)
                .contextMenu { CommitMenu(store: store, row: row) }
        }
    }

    private var bandStartX: CGFloat {
        var x: CGFloat = 0
        for col in layout.columns {
            if col == .graph {
                return x + laneX(row.column)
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
        return HStack(spacing: 0) {
            Color.clear.frame(width: start)
            UnevenRoundedRectangle(topLeadingRadius: start > 0 ? (rowHeight - 4) / 2 : 0, bottomLeadingRadius: start > 0 ? (rowHeight - 4) / 2 : 0)
                .fill(LinearGradient(
                    colors: [color.opacity(selected ? 0.28 : 0.08), color.opacity(selected ? 0.14 : 0.02)],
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
    var head = false
    var current = false
    var worktreePath: String? = nil

    var isLocal: Bool { localBranch != nil }
    var isRemote: Bool { remoteBranch != nil }
    var isTag: Bool { tagInfo != nil }
    var primaryFullName: String? { localBranch?.fullName ?? remoteBranch?.fullName }
}

/// Combines a local branch and its remote counterpart into one pill.
struct RefPills: View {
    let store: RepoStore
    let row: GraphRow
    private var color: Color { Palette.lane(row.color) }
    @Binding var expanded: Bool
    private let pillHeight: CGFloat = 19

    private var pills: [GraphPillModel] {
        var out: [GraphPillModel] = []
        let locals = store.refs?.local ?? []
        let remotes = store.refs?.remote ?? []
        let tags = store.refs?.tags ?? []

        for r in row.refs {
            let display = r.kind == "remote" ? String(r.name.split(separator: "/", maxSplits: 1).last ?? Substring(r.name)) : r.name
            if r.kind != "tag", let i = out.firstIndex(where: { $0.name == display && !$0.isTag }) {
                if r.kind == "remote" {
                    out[i].remoteBranch = remotes.first(where: { $0.name == r.name })
                } else if r.kind == "local" {
                    out[i].localBranch = locals.first(where: { $0.name == r.name })
                    if out[i].worktreePath == nil { out[i].worktreePath = r.worktreePath }
                }
                out[i].current = out[i].current || r.isCurrent
                continue
            }
            var p = GraphPillModel(name: display)
            switch r.kind {
            case "local":
                p.localBranch = locals.first(where: { $0.name == r.name })
                p.worktreePath = r.worktreePath
            case "remote":
                p.remoteBranch = remotes.first(where: { $0.name == r.name })
            case "tag":
                p.tagInfo = tags.first(where: { $0.name == r.name })
                p.name = r.name
            default:
                p.head = true
            }
            p.current = r.isCurrent
            out.append(p)
        }
        return out
    }

    @State private var collapseTask: Task<Void, Never>?

    var body: some View {
        let all = pills
        if let first = all.first, all.count > 1 {
            HStack(spacing: 3) {
                pill(first)
                Text("+\(all.count - 1)")
                    .font(.system(size: 9.5, weight: .bold))
                    .foregroundStyle(.primary)
                    .padding(.horizontal, 5)
                    .frame(height: pillHeight)
                    .background(RoundedRectangle(cornerRadius: 4).fill(color.opacity(0.28)))
                    .overlay(RoundedRectangle(cornerRadius: 4).stroke(color.opacity(0.75), lineWidth: 1))
            }
            .frame(height: pillHeight, alignment: .leading)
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
                    VStack(alignment: .leading, spacing: 2) {
                        ForEach(all, id: \.self) { pill($0, stacked: true) }
                    }
                    .padding(2)
                    .background(
                        RoundedRectangle(cornerRadius: 6)
                            .fill(Color(nsColor: .windowBackgroundColor))
                            .shadow(color: .black.opacity(0.35), radius: 6, y: 3)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 6)
                            .stroke(color.opacity(0.65), lineWidth: 1)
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
        }
    }

    private func doubleClick(_ p: GraphPillModel) {
        if let local = p.localBranch {
            if !local.isHead { store.checkout(local) }
        } else if let remote = p.remoteBranch {
            store.checkout(remote)
        } else if let tag = p.tagInfo {
            store.checkoutCommit(tag.target)
        }
    }

    private func pill(_ p: GraphPillModel, stacked: Bool = false) -> some View {
        let shape = RoundedRectangle(cornerRadius: stacked ? 2 : 4)
        let isPinned = p.primaryFullName != nil && store.pinnedRef == p.primaryFullName
        return HStack(spacing: 3) {
            if p.current { Image(systemName: "checkmark").font(.system(size: 8, weight: .heavy)).foregroundStyle(color) }
            if isPinned { Image(systemName: "pin.fill").font(.system(size: 7.5)).foregroundStyle(color) }
            if p.worktreePath != nil { Image(systemName: "rectangle.stack.fill").font(.system(size: 8)).foregroundStyle(color) }
            if p.isTag { Image(systemName: "tag.fill").font(.system(size: 8)).foregroundStyle(color) }
            if p.head { Image(systemName: "scope").font(.system(size: 8)).foregroundStyle(color) }
            Text(p.name).lineLimit(1).truncationMode(.middle)
            if p.isLocal { Image(systemName: "laptopcomputer").font(.system(size: 8)).foregroundStyle(.secondary) }
            if p.isRemote { Image(systemName: "cloud").font(.system(size: 8)).foregroundStyle(.secondary) }
        }
        .font(.system(size: 10.5, weight: p.current ? .bold : .medium))
        .foregroundStyle(.primary)
        .padding(.horizontal, 6)
        .frame(maxWidth: stacked ? .infinity : nil, alignment: .leading)
        .frame(height: pillHeight)
        .background(shape.fill(color.opacity(p.isTag ? 0.12 : (p.current ? 0.30 : 0.18))))
        .overlay(shape.stroke(color.opacity(p.current ? 1.0 : 0.72), lineWidth: p.current ? 1.3 : 1))
        .help(pillHelp(p))
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { doubleClick(p) }
        .onTapGesture { store.selectCommit(row.id) }
        .draggable(p.localBranch.map { "branch:\($0.name)" } ?? p.remoteBranch.map { "branch:\($0.name)" } ?? "")
        .dropDestination(for: String.self) { items, _ in
            guard let targetName = p.localBranch?.name ?? p.remoteBranch?.name,
                  let first = items.first, first.hasPrefix("branch:") else { return false }
            let src = String(first.dropFirst("branch:".count))
            guard src != targetName else { return false }
            store.handleBranchDrop(source: src, target: targetName)
            return true
        }
        .contextMenu {
            if let tag = p.tagInfo {
                TagMenu(store: store, tag: tag)
            } else {
                RefPillMenu(store: store, row: row, pill: p)
            }
        }
    }

    private func pillHelp(_ p: GraphPillModel) -> String {
        if let wt = p.worktreePath {
            return "\(p.name) — checked out in worktree \(wt). Double-click to open worktree."
        }
        if p.current { return "\(p.name) (checked out)" }
        if p.isLocal || p.isRemote { return "\(p.name) — double-click to check out" }
        return p.name
    }
}

struct GraphCell: View {
    let row: GraphRow
    var isHead = false
    var showRefConnector = true

    var body: some View {
        let avatar = Prefs.avatars ? AvatarStore.shared.image(for: row.email) : nil
        Canvas { ctx, size in
            let h = size.height
            let mid = h / 2
            let bg = Color(nsColor: .textBackgroundColor)
            let style = StrokeStyle(lineWidth: lineWidth, lineCap: .round, lineJoin: .round)

            func segment(_ e: Edge, _ y0: CGFloat, _ y1: CGFloat) {
                var p = Path()
                let a = CGPoint(x: laneX(e.from), y: y0)
                let b = CGPoint(x: laneX(e.to), y: y1)
                p.move(to: a)
                if abs(a.x - b.x) < 0.5 {
                    p.addLine(to: b)
                } else {
                    let verticalFirst = y0 == 0
                    let corner = verticalFirst ? CGPoint(x: a.x, y: b.y) : CGPoint(x: b.x, y: a.y)
                    let legIn = hypot(corner.x - a.x, corner.y - a.y)
                    let legOut = hypot(b.x - corner.x, b.y - corner.y)
                    let r = min(elbowRadius, legIn / 2, legOut / 2)
                    if r >= 1 {
                        p.addArc(tangent1End: corner, tangent2End: b, radius: r)
                    } else {
                        p.addLine(to: corner)
                    }
                    p.addLine(to: b)
                }
                ctx.stroke(p, with: .color(Palette.lane(e.color)), style: style)
            }
            let cx = laneX(row.column)
            let color = Palette.lane(row.color)

            if showRefConnector && !row.refs.isEmpty {
                var p = Path()
                p.move(to: CGPoint(x: 0, y: mid))
                p.addLine(to: CGPoint(x: cx, y: mid))
                ctx.stroke(p, with: .color(color.opacity(0.75)), lineWidth: 1.5)
            }

            let touches = { (e: Edge) in e.from == row.column || e.to == row.column }
            for e in row.top where !touches(e) { segment(e, 0, mid) }
            for e in row.bottom where !touches(e) { segment(e, mid, h) }
            for e in row.top where touches(e) { segment(e, 0, mid) }
            for e in row.bottom where touches(e) { segment(e, mid, h) }

            if row.parents.count > 1 {
                let r = CGRect(x: cx - 5.5, y: mid - 5.5, width: 11, height: 11)
                ctx.fill(Path(ellipseIn: r.insetBy(dx: -2, dy: -2)), with: .color(bg))
                ctx.fill(Path(ellipseIn: r), with: .color(color))
                ctx.fill(Path(ellipseIn: r.insetBy(dx: 3, dy: 3)), with: .color(bg))
                return
            }
            let r = CGRect(x: cx - nodeRadius, y: mid - nodeRadius, width: nodeRadius * 2, height: nodeRadius * 2)
            if isHead {
                ctx.fill(Path(ellipseIn: r.insetBy(dx: -4, dy: -4)), with: .color(color.opacity(0.24)))
            }
            ctx.fill(Path(ellipseIn: r.insetBy(dx: -1.5, dy: -1.5)), with: .color(bg))
            ctx.fill(Path(ellipseIn: r), with: .color(color))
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
