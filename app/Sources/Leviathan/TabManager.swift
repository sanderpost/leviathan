import AppKit
import Foundation
import Observation
import SwiftUI

@MainActor @Observable
final class RepoTab: Identifiable {
    let id = UUID()
    var store: RepoStore? {
        didSet { pendingStore = nil }
    }
    let savedPath: String?
    var isLoading = false

    // Keep the split view and toolbar mounted while readRepoOpen validates the saved path.
    @ObservationIgnored private lazy var pendingStore = savedPath.map { RepoStore(path: $0, name: $0.fileName) }
    var displayStore: RepoStore? { store ?? pendingStore }
    var isOpening: Bool { store == nil || (isLoading && store?.status == nil && store?.errorMessage == nil) }

    init(savedPath: String? = nil) {
        self.savedPath = savedPath
    }

    var title: String { store?.name ?? savedPath?.fileName ?? "New Tab" }
    var path: String? { store?.path ?? savedPath }
    var isWorktree: Bool { store?.isLinkedWorktree ?? false }
}

/// Manages GitKraken-style in-window repository tabs.
@MainActor @Observable
final class TabManager {
    private static let tabsKey = "openRepoTabs"
    private static let activeKey = "activeRepoTabIndex"

    var tabs: [RepoTab] = []
    var activeID: UUID
    var error: String?

    init() {
        let saved = Prefs.rememberTabs ? UserDefaults.standard.stringArray(forKey: Self.tabsKey) ?? [] : []
        let index = UserDefaults.standard.integer(forKey: Self.activeKey)
        let restored = saved.map { RepoTab(savedPath: $0) }
        let initial = restored.isEmpty ? [RepoTab()] : restored
        tabs = initial
        activeID = initial[initial.indices.contains(index) ? index : 0].id
    }

    var activeTab: RepoTab? { tabs.first { $0.id == activeID } }
    var activeStore: RepoStore? {
        guard let tab = activeTab, !tab.isOpening else { return nil }
        return tab.store
    }

    func loadActiveIfNeeded() {
        guard let tab = activeTab, let path = tab.savedPath, tab.store == nil, !tab.isLoading else { return }
        tab.isLoading = true
        Task {
            defer { tab.isLoading = false }
            do {
                let info = try await Core.call { try readRepoOpen(path: path) }
                guard tabs.contains(where: { $0 === tab }), tab.store == nil else { return }
                if let existing = tabs.first(where: { $0 !== tab && $0.path == info.path }) {
                    tabs.removeAll { $0 === tab }
                    if activeID == tab.id { select(existing.id) } else { saveTabs() }
                    return
                }
                await load(info, into: tab)
            } catch {
                guard tabs.contains(where: { $0 === tab }), tab.store == nil else { return }
                if activeID == tab.id && FileManager.default.fileExists(atPath: path) {
                    self.error = error.localizedDescription
                }
                closeTab(tab.id)
            }
        }
    }

    func saveTabs() {
        guard Prefs.rememberTabs else {
            UserDefaults.standard.removeObject(forKey: Self.tabsKey)
            UserDefaults.standard.removeObject(forKey: Self.activeKey)
            return
        }
        let paths = tabs.compactMap(\.path)
        UserDefaults.standard.set(paths, forKey: Self.tabsKey)
        let activeIdx = activeTab?.path.flatMap { paths.firstIndex(of: $0) } ?? 0
        UserDefaults.standard.set(activeIdx, forKey: Self.activeKey)
    }

    func newTab() {
        // If current tab is already empty, just keep it focused.
        if let cur = activeTab, cur.path == nil { return }
        let t = RepoTab()
        tabs.append(t)
        activeID = t.id
        saveTabs()
    }

    func select(_ id: UUID) {
        guard tabs.contains(where: { $0.id == id }) else { return }
        activeID = id
        saveTabs()
        loadActiveIfNeeded()
    }

    func selectIndex(_ idx: Int) {
        guard idx >= 0, idx < tabs.count else { return }
        select(tabs[idx].id)
    }

    func selectRelative(_ delta: Int) {
        guard tabs.count > 1, let idx = tabs.firstIndex(where: { $0.id == activeID }) else { return }
        let next = (idx + delta + tabs.count) % tabs.count
        select(tabs[next].id)
    }

    func closeTab(_ id: UUID) {
        guard let idx = tabs.firstIndex(where: { $0.id == id }) else { return }
        if tabs.count == 1 {
            let empty = RepoTab()
            tabs = [empty]
            activeID = empty.id
            saveTabs()
            return
        }
        let wasActive = tabs[idx].id == activeID
        tabs.remove(at: idx)
        if wasActive {
            let nextIdx = min(idx, tabs.count - 1)
            select(tabs[nextIdx].id)
            return
        }
        saveTabs()
    }

    func closeOtherTabs(keeping id: UUID) {
        tabs.removeAll { $0.id != id }
        select(id)
    }

    func pickFolder(inNewTab: Bool = false) {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.prompt = "Open Repository"
        if panel.runModal() == .OK, let url = panel.url {
            Task { await openRepo(url.path, inNewTab: inNewTab) }
        }
    }

    func openRepo(_ path: String, inNewTab: Bool = false) async {
        do {
            let info = try await Core.call { try readRepoOpen(path: path) }
            // Focus existing tab if this repository/worktree is already open.
            if let existing = tabs.first(where: { $0.path == info.path }) {
                // Drop empty placeholder tab if we came from one.
                if let cur = activeTab, cur.id != existing.id, cur.path == nil, tabs.count > 1 {
                    tabs.removeAll { $0.id == cur.id }
                }
                activeID = existing.id
                if existing.store == nil && !existing.isLoading {
                    await load(info, into: existing)
                } else {
                    saveTabs()
                }
                return
            }
            if let cur = activeTab, !inNewTab || cur.path == nil {
                await load(info, into: cur)
            } else {
                let tab = RepoTab()
                tabs.append(tab)
                activeID = tab.id
                await load(info, into: tab)
            }
        } catch {
            self.error = error.localizedDescription
        }
    }

    private func load(_ info: RepoInfo, into tab: RepoTab) async {
        Recents.add(info.path)
        let store: RepoStore
        if tab.store == nil, tab.savedPath == info.path, let pending = tab.displayStore {
            store = pending
        } else {
            store = RepoStore(path: info.path, name: info.name)
        }
        store.start(info: info)
        store.openInNewTab = { [weak self] p in
            Task { await self?.openRepo(p, inNewTab: true) }
        }
        tab.store = store
        saveTabs()
        await store.refresh()
    }
}

struct RepoTabBar: View {
    @Environment(\.appColors) private var colors
    let manager: TabManager
    var connectedToContent = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @GestureState private var drag: (id: UUID, distance: CGFloat)?
    @State private var widths: [UUID: CGFloat] = [:]
    @State private var dropArea = CGRect.zero

    private func preview(_ id: UUID, distance: CGFloat) -> [RepoTab] {
        var tabs = manager.tabs
        guard let from = tabs.firstIndex(where: { $0.id == id }) else { return tabs }
        let step = distance > 0 ? 1 : -1
        var remaining = abs(distance)
        var to = from
        // Use the original order so animated labels can't move their own thresholds.
        while tabs.indices.contains(to + step), let width = widths[tabs[to + step].id] {
            guard remaining > (width + 1) / 2 else { break }
            remaining -= width + 1
            to += step
        }
        let tab = tabs.remove(at: from)
        tabs.insert(tab, at: to)
        return tabs
    }

    private func reorder(_ id: UUID) -> some Gesture {
        DragGesture(minimumDistance: 5, coordinateSpace: .named("repoTabs"))
            .updating($drag) { value, state, _ in
                state = dropArea.contains(value.location) ? (id, value.translation.width) : nil
            }
            .onEnded { value in
                guard dropArea.contains(value.location) else { return }
                let order = preview(id, distance: value.translation.width)
                guard order.map(\.id) != manager.tabs.map(\.id) else { return }
                manager.tabs = order
                manager.saveTabs()
            }
    }

    var body: some View {
        let tabs = drag.map { preview($0.id, distance: $0.distance) } ?? manager.tabs
        HStack(spacing: 0) {
            Button { manager.pickFolder(inNewTab: true) } label: {
                Image(systemName: "folder")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                    .frame(width: 28, height: 28)
            }
            .buttonStyle(.plain)
            .help("Open Repository (⌘O)")

            Divider().frame(height: 16).padding(.vertical, 6)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 1) {
                    ForEach(tabs) { tab in
                        RepoTabItem(
                            tab: tab,
                            active: tab.id == manager.activeID,
                            select: { manager.select(tab.id) },
                            close: { manager.closeTab(tab.id) },
                            closeOthers: { manager.closeOtherTabs(keeping: tab.id) }
                        )
                        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: {
                            widths[tab.id] = $0
                        }
                        .overlay {
                            if drag?.id == tab.id {
                                RoundedRectangle(cornerRadius: 4)
                                    .strokeBorder(Color.accentColor, lineWidth: 1.5)
                                    .allowsHitTesting(false)
                            }
                        }
                        .zIndex(drag?.id == tab.id ? 1 : 0)
                        .simultaneousGesture(reorder(tab.id))
                    }
                }
                .animation(reduceMotion || drag == nil ? nil : .snappy(duration: 0.2), value: tabs.map(\.id))
                .padding(.horizontal, 4)
            }
            .coordinateSpace(name: "repoTabs")
            .onGeometryChange(for: CGSize.self) { $0.size } action: {
                dropArea = CGRect(origin: .zero, size: $0)
            }

            Divider().frame(height: 16).padding(.vertical, 6)

            Button { manager.newTab() } label: {
                Image(systemName: "plus")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .frame(width: 28, height: 28)
            }
            .buttonStyle(.plain)
            .help("New Tab (⌘T)")

            Menu {
                Section("Open Tabs") {
                    ForEach(Array(manager.tabs.enumerated()), id: \.element.id) { idx, tab in
                        Button {
                            manager.select(tab.id)
                        } label: {
                            let label = tab.store?.status?.branch.map { "\(tab.title) (\($0))" } ?? tab.title
                            Label("\(idx + 1). \(label)", systemImage: tab.id == manager.activeID ? "checkmark" : (tab.isWorktree ? "rectangle.stack" : "arrow.triangle.branch"))
                        }
                    }
                }
                let recents = Recents.all.filter { path in !manager.tabs.contains { $0.path == path } }
                if !recents.isEmpty {
                    Divider()
                    Section("Recent Repositories") {
                        ForEach(recents.prefix(10), id: \.self) { path in
                            Button(path.fileName) {
                                Task { await manager.openRepo(path, inNewTab: true) }
                            }
                        }
                    }
                }
            } label: {
                Image(systemName: "chevron.down")
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .frame(width: 26, height: 28)
            }
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .fixedSize()
            .help("Switch repository tab")

            Spacer(minLength: 24)
        }
        .frame(height: WindowChrome.tabBarHeight)
        .background(WindowDragRegion())
        .background(colors.panel)
        .overlay(alignment: .bottom) {
            if !connectedToContent { Divider() }
        }
    }
}

private struct RepoTabItem: View {
    @Environment(\.appColors) private var colors
    let tab: RepoTab
    let active: Bool
    let select: () -> Void
    let close: () -> Void
    let closeOthers: () -> Void
    @State private var hovering = false

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: tab.path == nil ? "plus.square" : (tab.isWorktree ? "rectangle.stack" : "arrow.triangle.branch"))
                .font(.system(size: 10))
                .foregroundStyle(active ? Color.accentColor : .secondary)
            Text(tab.title)
                .font(.system(size: 11.5, weight: active ? .semibold : .regular))
                .foregroundStyle(active ? .primary : .secondary)
                .lineLimit(1)
                .truncationMode(.tail)
            if let branch = tab.store?.status?.branch, active {
                Text(branch)
                    .font(.system(size: 10))
                    .foregroundStyle(.tertiary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(maxWidth: 90, alignment: .leading)
            }
            Button(action: close) {
                Image(systemName: "xmark")
                    .font(.system(size: 8.5, weight: .bold))
                    .foregroundStyle(.secondary)
                    .frame(width: 14, height: 14)
                    .background(hovering ? Color.primary.opacity(0.10) : .clear, in: Circle())
            }
            .buttonStyle(.plain)
            .opacity(active || hovering ? 1 : 0)
            .help("Close Tab (⌘W)")
        }
        .padding(.horizontal, 10)
        .frame(minWidth: 110, maxWidth: 220, maxHeight: .infinity)
        .background(active ? colors.surface : (hovering ? Color.primary.opacity(0.06) : Color.primary.opacity(0.03)), ignoresSafeAreaEdges: [])
        .overlay(alignment: .top) {
            if active {
                Rectangle().fill(Color.accentColor).frame(height: 2)
            }
        }
        .overlay(alignment: .trailing) {
            Rectangle().fill(Color.primary.opacity(0.08)).frame(width: 1).padding(.vertical, 5)
        }
        .opacity(active ? 1 : 0.82)
        .contentShape(Rectangle())
        .onHover { hovering = $0 }
        .onTapGesture(perform: select)
        .help(tab.path ?? "New Tab")
        .contextMenu {
            Button("Close Tab", action: close)
            Button("Close Other Tabs", action: closeOthers)
            if let path = tab.path {
                Divider()
                Button("Reveal in Finder") {
                    NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)])
                }
            }
        }
    }
}
