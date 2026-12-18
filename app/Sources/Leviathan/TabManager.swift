import AppKit
import Foundation
import Observation
import SwiftUI

@MainActor @Observable
final class RepoTab: Identifiable {
    let id: UUID
    var store: RepoStore?

    init(id: UUID = UUID(), store: RepoStore? = nil) {
        self.id = id
        self.store = store
    }

    var title: String { store?.name ?? "New Tab" }
    var path: String? { store?.path }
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
        let initial = RepoTab()
        tabs = [initial]
        activeID = initial.id
    }

    var activeTab: RepoTab? { tabs.first { $0.id == activeID } }
    var activeStore: RepoStore? { activeTab?.store }

    func restoreSavedTabs(launchArg: String?) async {
        var openedAny = false
        if Prefs.rememberTabs {
            let saved = UserDefaults.standard.stringArray(forKey: Self.tabsKey) ?? []
            let savedIndex = UserDefaults.standard.integer(forKey: Self.activeKey)

            for path in saved where FileManager.default.fileExists(atPath: path) {
                await openRepo(path, inNewTab: openedAny, persist: false)
                openedAny = true
            }
            if openedAny, savedIndex >= 0, savedIndex < tabs.count {
                activeID = tabs[savedIndex].id
            }
        }
        if let arg = launchArg {
            await openRepo(arg, inNewTab: openedAny, persist: false)
        }
        saveTabs()
    }

    func saveTabs() {
        guard Prefs.rememberTabs else {
            UserDefaults.standard.removeObject(forKey: Self.tabsKey)
            UserDefaults.standard.removeObject(forKey: Self.activeKey)
            return
        }
        let paths = tabs.compactMap(\.path)
        UserDefaults.standard.set(paths, forKey: Self.tabsKey)
        let activeIdx = tabs.firstIndex { $0.id == activeID } ?? 0
        UserDefaults.standard.set(activeIdx, forKey: Self.activeKey)
    }

    func newTab() {
        // If current tab is already empty, just keep it focused.
        if let cur = activeTab, cur.store == nil { return }
        let t = RepoTab()
        tabs.append(t)
        activeID = t.id
        saveTabs()
    }

    func select(_ id: UUID) {
        guard tabs.contains(where: { $0.id == id }) else { return }
        activeID = id
        saveTabs()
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
            tabs[0].store = nil
            saveTabs()
            return
        }
        let wasActive = tabs[idx].id == activeID
        tabs.remove(at: idx)
        if wasActive {
            let nextIdx = min(idx, tabs.count - 1)
            activeID = tabs[nextIdx].id
        }
        saveTabs()
    }

    func closeOtherTabs(keeping id: UUID) {
        tabs.removeAll { $0.id != id }
        activeID = id
        saveTabs()
    }

    func moveTab(sourceID: UUID, before targetID: UUID) {
        guard sourceID != targetID,
              let from = tabs.firstIndex(where: { $0.id == sourceID }),
              let to = tabs.firstIndex(where: { $0.id == targetID }) else { return }
        let item = tabs.remove(at: from)
        tabs.insert(item, at: to)
        saveTabs()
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

    func openRepo(_ path: String, inNewTab: Bool = false, persist: Bool = true) async {
        do {
            let info: RepoInfo = try await Core.call("repo.open", ["path": path])
            // Focus existing tab if this repository/worktree is already open.
            if let existing = tabs.first(where: { $0.store?.path == info.path }) {
                // Drop empty placeholder tab if we came from one.
                if let cur = activeTab, cur.id != existing.id, cur.store == nil, tabs.count > 1 {
                    tabs.removeAll { $0.id == cur.id }
                }
                activeID = existing.id
                if persist { saveTabs() }
                return
            }
            Recents.add(info.path)
            let store = RepoStore(info: info)
            store.openInNewTab = { [weak self] p in
                Task { await self?.openRepo(p, inNewTab: true) }
            }

            if !inNewTab, let cur = activeTab, cur.store == nil {
                cur.store = store
            } else if !inNewTab, let cur = activeTab {
                cur.store = store
            } else {
                // Reuse empty current tab if user asked for a new tab while on an empty tab.
                if let cur = activeTab, cur.store == nil {
                    cur.store = store
                } else {
                    let tab = RepoTab(store: store)
                    tabs.append(tab)
                    activeID = tab.id
                }
            }
            if persist { saveTabs() }
            await store.refresh()
        } catch {
            self.error = error.localizedDescription
        }
    }
}

struct RepoTabBar: View {
    let manager: TabManager

    var body: some View {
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
                    ForEach(manager.tabs) { tab in
                        RepoTabItem(
                            tab: tab,
                            active: tab.id == manager.activeID,
                            select: { manager.select(tab.id) },
                            close: { manager.closeTab(tab.id) },
                            closeOthers: { manager.closeOtherTabs(keeping: tab.id) }
                        )
                        .draggable("repotab:\(tab.id.uuidString)")
                        .dropDestination(for: String.self) { items, _ in
                            guard let raw = items.first, raw.hasPrefix("repotab:"),
                                  let uuid = UUID(uuidString: String(raw.dropFirst("repotab:".count))) else { return false }
                            manager.moveTab(sourceID: uuid, before: tab.id)
                            return true
                        }
                    }
                }
                .padding(.horizontal, 4)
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
        }
        .frame(height: 30)
        .background(.bar)
        .overlay(alignment: .bottom) { Divider() }
    }
}

private struct RepoTabItem: View {
    let tab: RepoTab
    let active: Bool
    let select: () -> Void
    let close: () -> Void
    let closeOthers: () -> Void
    @State private var hovering = false

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: tab.store == nil ? "plus.square" : (tab.isWorktree ? "rectangle.stack" : "arrow.triangle.branch"))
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
        .background(active ? Color(nsColor: .textBackgroundColor) : (hovering ? Color.primary.opacity(0.06) : .clear))
        .overlay(alignment: .top) {
            if active {
                Rectangle().fill(Color.accentColor).frame(height: 2)
            }
        }
        .overlay(alignment: .trailing) {
            Rectangle().fill(Color.primary.opacity(0.08)).frame(width: 1).padding(.vertical, 5)
        }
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
