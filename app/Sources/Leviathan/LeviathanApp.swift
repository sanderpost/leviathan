import AppKit
import Sparkle
import SwiftUI

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        Prefs.theme.apply()
        NSApp.activate(ignoringOtherApps: true)
        // Developer aid: LEVIATHAN_SNAPSHOT=/path/out.png renders the window to a PNG after launch.
        if let out = ProcessInfo.processInfo.environment["LEVIATHAN_SNAPSHOT"] {
            let delay = Double(ProcessInfo.processInfo.environment["LEVIATHAN_SNAPSHOT_DELAY"] ?? "") ?? 4
            DispatchQueue.main.asyncAfter(deadline: .now() + delay) { Self.snapshot(to: out) }
            if ProcessInfo.processInfo.environment["LEVIATHAN_SNAPSHOT_REPEAT"] != nil {
                Timer.scheduledTimer(withTimeInterval: 1.5, repeats: true) { _ in MainActor.assumeIsolated { Self.snapshot(to: out) } }
            }
        }
    }

    static func snapshot(to path: String) {
        guard let window = NSApp.keyWindow ?? NSApp.windows.first(where: { $0.isVisible }),
              let view = window.contentView?.superview ?? window.contentView,
              let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return }
        view.cacheDisplay(in: view.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    /// Set by the first window; opens a repository in a new tab.
    @MainActor static var openInTab: ((String) -> Void)?
    @MainActor static var pendingOpens: [String] = []

    /// `open -a Leviathan <folder>` or dropping a folder on the Dock icon.
    func application(_ application: NSApplication, open urls: [URL]) {
        MainActor.assumeIsolated {
            for url in urls where url.hasDirectoryPath || (try? url.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) == true {
                if let open = Self.openInTab { open(url.path) } else { Self.pendingOpens.append(url.path) }
            }
        }
    }
}

struct RepoStoreKey: FocusedValueKey { typealias Value = RepoStore }
struct TabManagerKey: FocusedValueKey { typealias Value = TabManager }

extension FocusedValues {
    var repoStore: RepoStore? {
        get { self[RepoStoreKey.self] }
        set { self[RepoStoreKey.self] = newValue }
    }
    var tabManager: TabManager? {
        get { self[TabManagerKey.self] }
        set { self[TabManagerKey.self] = newValue }
    }
}

@main
struct LeviathanApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    private let updater = Bundle.main.object(forInfoDictionaryKey: "SUFeedURL") == nil ? nil :
        SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)

    var body: some Scene {
        Window("Leviathan", id: "main") {
            RootView()
                .modifier(AppAppearance())
        }
        .windowStyle(.hiddenTitleBar)
        .windowToolbarStyle(.unified(showsTitle: false))
        .commands {
            CommandGroup(replacing: .appInfo) {
                Button("About Leviathan") {
                    let credits = NSAttributedString(
                        string: "Built by Rico & Sander",
                        attributes: [
                            .font: NSFont.systemFont(ofSize: NSFont.smallSystemFontSize),
                            .foregroundColor: NSColor.secondaryLabelColor,
                        ]
                    )
                    NSApp.orderFrontStandardAboutPanel(options: [.credits: credits])
                }
            }
            CommandGroup(after: .appInfo) {
                if let updater {
                    Button("Check for Updates…") { updater.checkForUpdates(nil) }
                }
            }
            RepoCommands()
        }

        Settings { SettingsView().modifier(AppAppearance()) }
    }
}

struct RepoCommands: Commands {
    @FocusedValue(\.repoStore) var store
    @FocusedValue(\.tabManager) var tabs

    var body: some Commands {
        CommandGroup(after: .newItem) {
            Button("New Tab") { tabs?.newTab() }
                .keyboardShortcut("t")
            Button("Open Repository…") { tabs?.pickFolder(inNewTab: true) }
                .keyboardShortcut("o")
                .disabled(tabs == nil)
            Button("Close Tab") {
                if let id = tabs?.activeID { tabs?.closeTab(id) }
            }
            .keyboardShortcut("w")
            .disabled(tabs == nil)
            Divider()
            Button("Previous Tab") { tabs?.selectRelative(-1) }
                .keyboardShortcut("[", modifiers: [.command, .shift])
            Button("Next Tab") { tabs?.selectRelative(1) }
                .keyboardShortcut("]", modifiers: [.command, .shift])
            ForEach(0..<9, id: \.self) { idx in
                Button("Tab \(idx + 1)") { tabs?.selectIndex(idx) }
                    .keyboardShortcut(KeyEquivalent(Character("\(idx + 1)")), modifiers: .command)
            }
        }
        CommandMenu("Repository") {
            Button(store?.undoLabel.map { "Undo \($0)" } ?? "Undo Git Action") { store?.undo() }
                .keyboardShortcut("z", modifiers: [.command, .option])
                .disabled(store?.canUndo != true)
            Button(store?.redoLabel.map { "Redo \($0)" } ?? "Redo Git Action") { store?.redo() }
                .keyboardShortcut("z", modifiers: [.command, .option, .shift])
                .disabled(store?.canRedo != true)
            Button("Show Reflog…") { store?.openReflog() }
                .disabled(store == nil)
            Divider()
            Button("Refresh") { Task { await store?.refresh() } }.keyboardShortcut("r")
            Divider()
            Button("Fetch All") { store?.fetch() }.keyboardShortcut("f", modifiers: [.command, .shift])
            Button("Pull") { store?.pull() }.keyboardShortcut("p", modifiers: [.command, .shift])
            Button("Push") { store?.push() }.keyboardShortcut("u", modifiers: [.command, .shift])
            Divider()
            Button("New Branch…") { store?.newBranch() }.keyboardShortcut("b", modifiers: [.command, .shift])
            Button("New Worktree…") { store?.openCreateWorktree() }.keyboardShortcut("w", modifiers: [.command, .option])
            Button("Prune Stale Worktrees") { store?.pruneWorktrees() }
            Button("Create Pull Request…") { store?.showCreatePR = true }
                .disabled(store?.forge?.authenticated != true)
            Button("Stash…") { store?.stash() }.keyboardShortcut("s", modifiers: [.command, .shift])
            Button("Pop Latest Stash") { store?.popLatest() }
            Divider()
            Button("Stage All") { store?.stageAll() }.keyboardShortcut("a", modifiers: [.command, .shift])
            Button("Unstage All") { store?.unstageAll() }.keyboardShortcut("u", modifiers: [.command, .option])
            Button("Show Working Changes") { store?.selectWIP() }.keyboardShortcut("0")
            Button("Focus Commit Message") { store?.selectWIP(); store?.focusCommitTrigger += 1 }.keyboardShortcut("m", modifiers: [.command, .shift])
            Button("Filter Sidebar") { store?.focusSidebarFilterTrigger += 1 }.keyboardShortcut("f", modifiers: [.command, .option])
            Divider()
            Button("Add Submodule…") { store?.addSubmodule() }
            Button("Track Files with Git LFS…") { store?.lfsTrack() }.disabled(store?.lfs?.installed != true)
        }
    }
}

enum Recents {
    private static let key = "recentRepositories"
    static var all: [String] { UserDefaults.standard.stringArray(forKey: key) ?? [] }
    static func add(_ path: String) {
        var list = all.filter { $0 != path }
        list.insert(path, at: 0)
        UserDefaults.standard.set(Array(list.prefix(15)), forKey: key)
    }
    static func remove(_ path: String) { UserDefaults.standard.set(all.filter { $0 != path }, forKey: key) }
}

@MainActor private var handledLaunchArgument = false

struct RootView: View {
    @State private var tabs = TabManager()
    @StateObject private var chrome = WindowChromeState()

    var body: some View {
        VStack(spacing: 0) {
            RepoTabBar(manager: tabs, connectedToContent: tabs.activeTab?.displayStore != nil)
                .padding(.leading, chrome.isFullScreen ? 8 : WindowChrome.trafficLightInset)
            Group {
                if let tab = tabs.activeTab, let store = tab.displayStore {
                    RepoView(store: store, isOpening: tab.isOpening) {
                        tabs.newTab()
                    }
                } else {
                    WelcomeView(
                        open: { path in Task { await tabs.openRepo(path, inNewTab: false) } },
                        openInNewTab: { path in Task { await tabs.openRepo(path, inNewTab: true) } },
                        pick: { tabs.pickFolder(inNewTab: false) }
                    )
                    .navigationTitle("Leviathan")
                    .navigationSubtitle("")
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .background(WindowChromeConfigurator())
        .toolbar(.hidden, for: .windowToolbar)
        .ignoresSafeArea(.container, edges: .top)
        .frame(minWidth: 1080, minHeight: 660)
        .task {
            AppDelegate.openInTab = { p in
                Task { await tabs.openRepo(p, inNewTab: true) }
            }
            var isDir: ObjCBool = false
            var launchArg: String?
            if !handledLaunchArgument, let arg = CommandLine.arguments.dropFirst().last(where: { !$0.hasPrefix("-") }),
               FileManager.default.fileExists(atPath: arg, isDirectory: &isDir), isDir.boolValue {
                handledLaunchArgument = true
                launchArg = arg
            }
            if let launchArg { await tabs.openRepo(launchArg, inNewTab: true) }
            for p in AppDelegate.pendingOpens {
                await tabs.openRepo(p, inNewTab: true)
            }
            AppDelegate.pendingOpens = []
            tabs.loadActiveIfNeeded()
        }
        .focusedSceneValue(\.repoStore, tabs.activeStore)
        .focusedSceneValue(\.tabManager, tabs)
        .alert("Could not open repository", isPresented: Binding(get: { tabs.error != nil }, set: { if !$0 { tabs.error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(tabs.error ?? "") }
    }
}
