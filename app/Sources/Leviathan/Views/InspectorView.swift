import SwiftUI

struct InspectorView: View {
    @Environment(\.appColors) private var colors
    let store: RepoStore

    var body: some View {
        Group {
            switch store.selection {
            case .wip: WorkingTreePanel(store: store)
            case .commit: CommitDetailPanel(store: store)
            case .compare: ComparePanel(store: store)
            case nil: ContentUnavailableView("Nothing selected", systemImage: "point.3.connected.trianglepath.dotted", description: Text("Select a commit or your work in progress."))
            }
        }
        .background(colors.surface)
    }
}

// MARK: - Working tree / commit composer

private enum WIPFileViewMode: String {
    case path, tree
}

private final class WIPTreeNode: Identifiable {
    let id: String
    let name: String
    let fullPath: String
    var folders: [WIPTreeNode]
    var files: [FileEntry]
    let fileCount: Int

    init(id: String, name: String, fullPath: String, folders: [WIPTreeNode], files: [FileEntry], fileCount: Int) {
        self.id = id
        self.name = name
        self.fullPath = fullPath
        self.folders = folders
        self.files = files
        self.fileCount = fileCount
    }

    var allFiles: [FileEntry] {
        files + folders.flatMap(\.allFiles)
    }

    var allFolderIDs: [String] {
        [id] + folders.flatMap(\.allFolderIDs)
    }

    static func build(from entries: [FileEntry], descending: Bool) -> [WIPTreeNode] {
        final class Builder {
            let name: String
            let fullPath: String
            var folders: [String: Builder] = [:]
            var files: [FileEntry] = []
            init(name: String, fullPath: String) { self.name = name; self.fullPath = fullPath }
            func freeze(descending: Bool) -> WIPTreeNode {
                let cmp: (String, String) -> Bool = descending
                    ? { $0.localizedCaseInsensitiveCompare($1) == .orderedDescending }
                    : { $0.localizedCaseInsensitiveCompare($1) == .orderedAscending }
                let sortedFolders = folders.values
                    .sorted { cmp($0.name, $1.name) }
                    .map { $0.freeze(descending: descending) }
                let sortedFiles = files.sorted { cmp($0.path.fileName, $1.path.fileName) }
                let fileCount = sortedFiles.count + sortedFolders.reduce(0) { $0 + $1.fileCount }
                return WIPTreeNode(id: fullPath, name: name, fullPath: fullPath, folders: sortedFolders, files: sortedFiles, fileCount: fileCount)
            }
        }

        let root = Builder(name: "", fullPath: "")
        for f in entries {
            let parts = f.path.split(separator: "/").map(String.init)
            if parts.count <= 1 {
                root.files.append(f)
            } else {
                var cur = root
                var acc = ""
                for dir in parts.dropLast() {
                    acc = acc.isEmpty ? dir : "\(acc)/\(dir)"
                    if let existing = cur.folders[dir] {
                        cur = existing
                    } else {
                        let next = Builder(name: dir, fullPath: acc)
                        cur.folders[dir] = next
                        cur = next
                    }
                }
                cur.files.append(f)
            }
        }
        return [root.freeze(descending: descending)]
    }
}

struct WorkingTreePanel: View {
    @Bindable var store: RepoStore
    @AppStorage("wip.viewMode") private var viewModeRaw = WIPFileViewMode.tree.rawValue
    @AppStorage("wip.sortDescending") private var sortDescending = false
    @State private var unstagedExpanded = true
    @State private var stagedExpanded = true
    /// `nil` means “use the default”: collapse folders when the list is huge.
    @State private var collapsedUnstaged: Set<String>?
    @State private var collapsedStaged: Set<String>?

    private var viewMode: WIPFileViewMode {
        WIPFileViewMode(rawValue: viewModeRaw) ?? .tree
    }

    private func sorted(_ files: [FileEntry]) -> [FileEntry] {
        files.sorted { a, b in
            let ord = a.path.localizedCaseInsensitiveCompare(b.path)
            return sortDescending ? ord == .orderedDescending : ord == .orderedAscending
        }
    }

    var body: some View {
        let st = store.status
        let unstaged = sorted(st?.unstaged ?? [])
        let staged = sorted(st?.staged ?? [])
        let conflicted = sorted(st?.conflicted ?? [])
        let branchColor = store.headRow.map { Palette.lane($0.color) } ?? Palette.lane(0)

        VStack(spacing: 0) {
            // Top summary header: discard-all trash + "N file changes on [branch]"
            ZStack {
                HStack(spacing: 5) {
                    Text("\(st?.changeCount ?? 0) file change\(st?.changeCount == 1 ? "" : "s") on")
                        .foregroundStyle(.secondary)
                    Text(st?.branch ?? "detached HEAD")
                        .font(.system(size: 11.5, weight: .semibold))
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(RoundedRectangle(cornerRadius: 4).fill(branchColor.opacity(0.24)))
                        .overlay(RoundedRectangle(cornerRadius: 4).stroke(branchColor.opacity(0.6), lineWidth: 0.8))
                }
                HStack {
                    let hasChanges = st?.isDirty == true
                    Button { store.discardAll() } label: {
                        Image(systemName: "trash")
                            .font(.system(size: 11))
                            .foregroundStyle(hasChanges ? Palette.removed : Color.secondary.opacity(0.45))
                            .frame(width: 24, height: 22)
                            .background(RoundedRectangle(cornerRadius: 4).fill(hasChanges ? Palette.removed.opacity(0.10) : Color.clear))
                            .overlay(RoundedRectangle(cornerRadius: 4).stroke(hasChanges ? Palette.removed.opacity(0.65) : Color.primary.opacity(0.12), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .disabled(!hasChanges)
                    .help("Discard all changes (staged, unstaged, and untracked)")
                    Spacer()
                }
            }
            .font(.system(size: 12))
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            Divider()

            // Sort + Path / Tree toggle toolbar
            ZStack {
                HStack(spacing: 0) {
                    modeButton(.path, icon: "list.bullet", label: "Path")
                    modeButton(.tree, icon: "list.bullet.indent", label: "Tree")
                }
                .background(RoundedRectangle(cornerRadius: 5).fill(Color.primary.opacity(0.05)))
                .overlay(RoundedRectangle(cornerRadius: 5).stroke(Color.primary.opacity(0.16), lineWidth: 0.8))

                HStack {
                    Button { sortDescending.toggle() } label: {
                        Image(systemName: sortDescending ? "arrow.up.and.line.horizontal.and.arrow.down" : "arrow.down.and.line.horizontal.and.arrow.up")
                            .font(.system(size: 11))
                            .foregroundStyle(.secondary)
                            .frame(width: 24, height: 22)
                    }
                    .buttonStyle(.plain)
                    .help(sortDescending ? "Sorted Z → A (click for A → Z)" : "Sorted A → Z (click for Z → A)")
                    Spacer()
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            Divider()

            // Conflicts (if any)
            if !conflicted.isEmpty {
                VStack(spacing: 0) {
                    SectionHeader(title: "Conflicts", count: conflicted.count) { EmptyView() }
                    ForEach(conflicted.keyed("conflict")) { k in
                        let f = k.file
                        FileRow(file: f, selected: store.diffSource == .unstaged(f.path) && store.center == .diff) { store.openDiff(.unstaged(f.path)) }
                            .contextMenu {
                                Button("Use Ours (current branch)") { store.take("ours", f) }
                                Button("Use Theirs (incoming)") { store.take("theirs", f) }
                                Button("Open Merge Editor") { store.openMerge(f.path) }
                                Button("Mark Resolved (stage)") { store.markResolved(f) }
                                Divider()
                                Button("Open File") { store.openFile(f.path) }
                            }
                            .overlay(alignment: .trailing) {
                                HStack(spacing: 4) {
                                    Button("Ours") { store.take("ours", f) }
                                    Button("Theirs") { store.take("theirs", f) }
                                    Button("Resolved") { store.markResolved(f) }
                                }
                                .controlSize(.mini)
                                .padding(.trailing, 8)
                            }
                    }
                }
                Divider()
            }

            // Vertically split Unstaged Files & Staged Files sections (GitKraken-style)
            VStack(spacing: 0) {
                WIPFileSection(
                    title: "Unstaged Files",
                    files: unstaged,
                    staged: false,
                    viewMode: viewMode,
                    sortDescending: sortDescending,
                    expanded: $unstagedExpanded,
                    collapsedFolders: $collapsedUnstaged,
                    store: store,
                    actionTitle: "Stage All Changes",
                    actionTint: Palette.added,
                    onBulkAction: { store.stageAll() },
                    fileMenu: { fileMenu($0, staged: false) }
                )
                .frame(maxHeight: unstagedExpanded ? .infinity : nil)

                Divider()

                WIPFileSection(
                    title: "Staged Files",
                    files: staged,
                    staged: true,
                    viewMode: viewMode,
                    sortDescending: sortDescending,
                    expanded: $stagedExpanded,
                    collapsedFolders: $collapsedStaged,
                    store: store,
                    actionTitle: "Unstage All Changes",
                    actionTint: Palette.removed,
                    onBulkAction: { store.unstageAll() },
                    fileMenu: { fileMenu($0, staged: true) }
                )
                .frame(maxHeight: stagedExpanded ? .infinity : nil)

                if !unstagedExpanded && !stagedExpanded {
                    Spacer(minLength: 0)
                }
            }
            .frame(maxHeight: .infinity)

            Divider()
            CommitComposer(store: store)
        }
        .onChange(of: store.status?.headId) { _, _ in
            collapsedUnstaged = nil
            collapsedStaged = nil
        }
        .onChange(of: store.status?.branch) { _, _ in
            collapsedUnstaged = nil
            collapsedStaged = nil
        }
    }

    private func modeButton(_ mode: WIPFileViewMode, icon: String, label: String) -> some View {
        let active = viewMode == mode
        return Button { viewModeRaw = mode.rawValue } label: {
            HStack(spacing: 4) {
                Image(systemName: icon).font(.system(size: 10))
                Text(label).font(.system(size: 11, weight: active ? .semibold : .regular))
            }
            .foregroundStyle(active ? Color.primary : Color.secondary)
            .padding(.horizontal, 10)
            .padding(.vertical, 4)
            .background(active ? Color.accentColor.opacity(0.28) : Color.clear)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func fileMenu(_ f: FileEntry, staged: Bool) -> some View {
        if staged {
            Button("Unstage") { store.unstage(f) }
        } else {
            Button("Stage") { store.stage(f) }
            Button("Discard Changes…", role: .destructive) { store.discard(f) }
        }
        Divider()
        if f.status != "untracked" && f.status != "added" {
            Button("Blame") { store.openBlame(f.path) }
            Button("File History") { store.openHistory(f.path) }
        }
        Button("Open File") { store.openFile(f.path) }
        Button("Reveal in Finder") { store.reveal(f.path) }
        Button("Copy Path") { store.copy(f.path) }
    }
}

/// Above this many files, folders start collapsed so SwiftUI never materializes
/// tens of thousands of rows (cargo target dirs after a branch switch, etc.).
private let wipAutoCollapseLimit = 120

private enum WIPVisibleRow: Identifiable {
    case folder(WIPTreeNode, depth: Int, expanded: Bool)
    case file(FileEntry, depth: Int)

    var id: String {
        switch self {
        case .folder(let node, _, _): return "d:\(node.id)"
        case .file(let file, _): return "f:\(file.path)"
        }
    }
}

private func wipVisibleTreeRows(root: WIPTreeNode, collapsed: Set<String>) -> [WIPVisibleRow] {
    var rows: [WIPVisibleRow] = []
    func walk(_ node: WIPTreeNode, depth: Int) {
        for folder in node.folders {
            let expanded = !collapsed.contains(folder.id)
            rows.append(.folder(folder, depth: depth, expanded: expanded))
            if expanded { walk(folder, depth: depth + 1) }
        }
        for file in node.files {
            rows.append(.file(file, depth: depth))
        }
    }
    walk(root, depth: 0)
    return rows
}

private struct WIPFileSection<MenuContent: View>: View {
    @Environment(\.appColors) private var colors
    let title: String
    let files: [FileEntry]
    let staged: Bool
    let viewMode: WIPFileViewMode
    let sortDescending: Bool
    @Binding var expanded: Bool
    @Binding var collapsedFolders: Set<String>?
    let store: RepoStore
    let actionTitle: String
    let actionTint: Color
    let onBulkAction: () -> Void
    @ViewBuilder let fileMenu: (FileEntry) -> MenuContent

    var body: some View {
        let rootNode = WIPTreeNode.build(from: files, descending: sortDescending).first
        let folderIDs = rootNode.map { $0.folders.flatMap(\.allFolderIDs) } ?? []
        let collapsed = collapsedFolders ?? (files.count > wipAutoCollapseLimit ? Set(folderIDs) : [])
        let allCollapsed = !folderIDs.isEmpty && folderIDs.allSatisfy { collapsed.contains($0) }

        VStack(spacing: 0) {
            // Section header
            HStack(spacing: 6) {
                Button { expanded.toggle() } label: {
                    HStack(spacing: 5) {
                        Image(systemName: expanded ? "chevron.down" : "chevron.right")
                            .font(.system(size: 9, weight: .semibold))
                            .foregroundStyle(.secondary)
                            .frame(width: 10)
                        Text("\(title) (\(files.count))")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(.primary)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                Spacer()
                if !files.isEmpty {
                    Button(action: onBulkAction) {
                        Text(actionTitle)
                            .font(.system(size: 11, weight: .medium))
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(RoundedRectangle(cornerRadius: 4).fill(actionTint.opacity(0.14)))
                            .overlay(RoundedRectangle(cornerRadius: 4).stroke(actionTint.opacity(0.75), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 10)
            .frame(height: 32)
            .background(colors.panel)
            Divider()

            if expanded {
                if files.isEmpty {
                    Spacer(minLength: 0)
                } else {
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 0) {
                            if viewMode == .tree, !folderIDs.isEmpty {
                                HStack {
                                    Button(allCollapsed ? "Expand All" : "Collapse All") {
                                        collapsedFolders = allCollapsed ? [] : Set(folderIDs)
                                    }
                                    .buttonStyle(.plain)
                                    .font(.system(size: 11))
                                    .foregroundStyle(.secondary)
                                    Spacer()
                                }
                                .padding(.horizontal, 12)
                                .padding(.vertical, 5)
                            }

                            if viewMode == .tree, let root = rootNode {
                                ForEach(wipVisibleTreeRows(root: root, collapsed: collapsed)) { row in
                                    switch row {
                                    case .folder(let node, let depth, let isExpanded):
                                        WIPFolderRow(
                                            node: node,
                                            depth: depth,
                                            expanded: isExpanded,
                                            staged: staged,
                                            store: store,
                                            onToggle: {
                                                var next = collapsed
                                                if isExpanded { next.insert(node.id) } else { next.remove(node.id) }
                                                collapsedFolders = next
                                            }
                                        )
                                    case .file(let file, let depth):
                                        wipTreeFileRow(file, depth: depth)
                                    }
                                }
                            } else {
                                ForEach(files.keyed(staged ? "staged" : "unstaged")) { k in
                                    let f = k.file
                                    FileRow(
                                        file: f,
                                        selected: isSelected(f),
                                        actionIcon: staged ? "minus.circle.fill" : "plus.circle.fill",
                                        actionHelp: staged ? "Unstage file" : "Stage file",
                                        action: { staged ? store.unstage(f) : store.stage(f) }
                                    ) {
                                        store.openDiff(staged ? .staged(f.path) : .unstaged(f.path))
                                    }
                                    .contextMenu { fileMenu(f) }
                                }
                            }
                        }
                        .padding(.bottom, 6)
                    }
                    .frame(maxHeight: .infinity)
                }
            }
        }
        .onChange(of: files.count) { old, new in
            // A jump into a large change set (checkout, leftover untracked trees)
            // must not keep a previously expanded tree fully open.
            if new > wipAutoCollapseLimit && old <= wipAutoCollapseLimit {
                collapsedFolders = nil
            }
        }
        .onChange(of: folderIDs) { old, new in
            guard files.count > wipAutoCollapseLimit else { return }
            let known = Set(old)
            let newcomers = new.filter { !known.contains($0) }
            guard !newcomers.isEmpty else { return }
            var next = collapsedFolders ?? Set(old)
            next.formUnion(newcomers)
            collapsedFolders = next
        }
    }

    private func isSelected(_ f: FileEntry) -> Bool {
        store.center == .diff && store.diffSource == (staged ? .staged(f.path) : .unstaged(f.path))
    }

    private func wipTreeFileRow(_ f: FileEntry, depth: Int) -> some View {
        WIPTreeFileRow(
            file: f,
            depth: depth,
            staged: staged,
            selected: isSelected(f),
            store: store
        )
        .contextMenu { fileMenu(f) }
    }
}

private struct WIPFolderRow: View {
    let node: WIPTreeNode
    let depth: Int
    let expanded: Bool
    let staged: Bool
    let store: RepoStore
    let onToggle: () -> Void
    @State private var hovering = false

    var body: some View {
        HStack(spacing: 5) {
            Image(systemName: expanded ? "chevron.down" : "chevron.right")
                .font(.system(size: 8.5, weight: .semibold))
                .foregroundStyle(.secondary)
                .frame(width: 10)
            Text(node.name)
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .lineLimit(1)
            Text("\(node.fileCount)")
                .font(.system(size: 11))
                .foregroundStyle(.tertiary)
            Spacer(minLength: 4)
            if hovering {
                Button {
                    if staged {
                        store.unstageFiles(node.allFiles, folderName: node.name)
                    } else {
                        store.stageFiles(node.allFiles, folderName: node.name)
                    }
                } label: {
                    Image(systemName: staged ? "minus.circle.fill" : "plus.circle.fill")
                        .font(.system(size: 11))
                }
                .buttonStyle(.borderless)
                .help(staged ? "Unstage folder" : "Stage folder")
            }
        }
        .padding(.leading, 12 + CGFloat(depth) * 14)
        .padding(.trailing, 10)
        .frame(height: 22)
        .contentShape(Rectangle())
        .background(hovering ? Color.primary.opacity(0.05) : .clear)
        .onHover { hovering = $0 }
        .onTapGesture(perform: onToggle)
        .contextMenu {
            if staged {
                Button("Unstage Folder (\(node.fileCount))") { store.unstageFiles(node.allFiles, folderName: node.name) }
            } else {
                Button("Stage Folder (\(node.fileCount))") { store.stageFiles(node.allFiles, folderName: node.name) }
                Button("Discard Folder Changes…", role: .destructive) { store.discardFiles(node.allFiles, folderName: node.name) }
            }
        }
    }
}

private struct WIPTreeFileRow: View {
    let file: FileEntry
    let depth: Int
    let staged: Bool
    let selected: Bool
    let store: RepoStore
    @State private var hovering = false

    var body: some View {
        HStack(spacing: 6) {
            StatusIcon(status: file.status)
            Text(file.path.fileName)
                .font(.system(size: 12))
                .lineLimit(1)
            Spacer(minLength: 4)
            if hovering || selected {
                Button {
                    staged ? store.unstage(file) : store.stage(file)
                } label: {
                    Image(systemName: staged ? "minus.circle.fill" : "plus.circle.fill")
                }
                .buttonStyle(.borderless)
                .help(staged ? "Unstage file" : "Stage file")
            }
        }
        .padding(.leading, 12 + CGFloat(depth) * 14 + 12)
        .padding(.trailing, 10)
        .frame(height: 23)
        .contentShape(Rectangle())
        .rowHighlight(selected: selected)
        .onHover { hovering = $0 }
        .onTapGesture { store.openDiff(staged ? .staged(file.path) : .unstaged(file.path)) }
        .help(file.path)
    }
}

struct EmptyHint: View {
    let text: String
    var body: some View {
        Text(text).font(.callout).foregroundStyle(.tertiary).frame(maxWidth: .infinity).padding(.vertical, 14)
    }
}

struct FileRow: View {
    let file: FileEntry
    let selected: Bool
    var actionIcon: String? = nil
    var actionHelp: String = ""
    var action: (() -> Void)? = nil
    let open: () -> Void
    @State private var hovering = false

    var body: some View {
        HStack(spacing: 6) {
            StatusIcon(status: file.status)
            Text(file.path.fileName).lineLimit(1)
            Text(file.oldPath.map { "← \($0)" } ?? file.path.directory)
                .lineLimit(1).truncationMode(.head).foregroundStyle(.secondary).font(.system(size: 11))
            Spacer(minLength: 4)
            if let actionIcon, let action, hovering || selected {
                Button(action: action) { Image(systemName: actionIcon) }
                    .buttonStyle(.borderless)
                    .help(actionHelp)
            }
        }
        .font(.system(size: 12.5))
        .padding(.horizontal, 12)
        .frame(height: 26)
        .contentShape(Rectangle())
        .rowHighlight(selected: selected)
        .onHover { hovering = $0 }
        .onTapGesture(perform: open)
    }
}

struct CommitComposer: View {
    @Bindable var store: RepoStore
    @FocusState private var summaryFocused: Bool

    private var effectiveSigned: Bool {
        store.commitSign ?? (store.status?.gpgSign ?? false)
    }

    private var canCommit: Bool {
        let stagedCount = store.status?.staged.count ?? 0
        return !store.busy && (store.amend || (stagedCount > 0 && !store.commitSummary.trimmingCharacters(in: .whitespaces).isEmpty))
    }

    var body: some View {
        let stagedCount = store.status?.staged.count ?? 0
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Text("Commit").font(.headline)
                if effectiveSigned {
                    Image(systemName: "checkmark.seal.fill")
                        .font(.caption)
                        .foregroundStyle(Palette.added)
                        .help(store.commitSign == true ? "Signing enabled for this commit (-S)" : "Commit signing enabled by git config")
                }
                if store.commitNoVerify {
                    Text("no-verify")
                        .font(.system(size: 9, weight: .semibold))
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(Capsule().fill(Palette.modified.opacity(0.25)))
                        .help("Git hooks will be skipped (--no-verify)")
                }
                Spacer()
                Toggle("Amend", isOn: $store.amend)
                    .toggleStyle(.checkbox)
                    .font(.callout)
                    .onChange(of: store.amend) { _, _ in store.prefillAmend() }
                Menu {
                    Toggle("Skip Git Hooks (--no-verify)", isOn: $store.commitNoVerify)
                    Divider()
                    Button {
                        store.commitSign = nil
                    } label: {
                        Label("Signing: Git Config Default (\(store.status?.gpgSign == true ? "On" : "Off"))", systemImage: store.commitSign == nil ? "checkmark" : "")
                    }
                    Button {
                        store.commitSign = true
                    } label: {
                        Label("Sign Commit (-S)", systemImage: store.commitSign == true ? "checkmark" : "")
                    }
                    Button {
                        store.commitSign = false
                    } label: {
                        Label("Do Not Sign (--no-gpg-sign)", systemImage: store.commitSign == false ? "checkmark" : "")
                    }
                } label: {
                    Image(systemName: "ellipsis.circle")
                }
                .menuStyle(.borderlessButton)
                .menuIndicator(.hidden)
                .fixedSize()
                .help("Commit options (hooks, GPG/SSH signing)")
            }
            HStack(alignment: .firstTextBaseline) {
                TextField("Summary", text: $store.commitSummary)
                    .textFieldStyle(.roundedBorder)
                    .focused($summaryFocused)
                    .onChange(of: store.focusCommitTrigger) { _, _ in summaryFocused = true }
                Text("\(72 - store.commitSummary.count)")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(store.commitSummary.count > 72 ? Palette.removed : .secondary)
            }
            TextEditor(text: $store.commitBody)
                .font(.system(size: 12))
                .frame(height: 70)
                .scrollContentBackground(.hidden)
                .padding(4)
                .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: .textBackgroundColor)))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(.quaternary))
                .overlay(alignment: .topLeading) {
                    if store.commitBody.isEmpty { Text("Description").foregroundStyle(.tertiary).padding(8).allowsHitTesting(false) }
                }
            HStack(spacing: 6) {
                Button {
                    store.commit(andPush: false)
                } label: {
                    Text(store.amend ? "Amend Commit" : stagedCount == 0 ? "Stage changes to commit" : "Commit \(stagedCount) file\(stagedCount == 1 ? "" : "s")")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .tint(Palette.added)
                .controlSize(.large)
                .keyboardShortcut(.return, modifiers: .command)
                .disabled(!canCommit)
                .help("Commit (⌘↩)")

                Button {
                    store.commit(andPush: true)
                } label: {
                    Image(systemName: "arrow.up.circle.fill")
                }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .keyboardShortcut(.return, modifiers: [.command, .shift])
                .disabled(!canCommit || store.status?.branch == nil)
                .help("Commit & Push (⇧⌘↩)")
            }
        }
        .padding(12)
    }
}

// MARK: - Revision comparison

struct ComparePanel: View {
    let store: RepoStore

    var body: some View {
        if let cmp = store.compareResult {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    HStack {
                        Label("Compare Revisions", systemImage: "arrow.left.arrow.right")
                            .font(.headline)
                        Spacer()
                        Button { store.swapCompare() } label: { Label("Swap", systemImage: "arrow.up.arrow.down") }
                            .controlSize(.small)
                            .help("Swap base and target revisions")
                    }

                    VStack(alignment: .leading, spacing: 6) {
                        HStack(spacing: 6) {
                            Text("Base").font(.caption.weight(.semibold)).foregroundStyle(.secondary).frame(width: 42, alignment: .leading)
                            Button(cmp.fromShortId) { store.jumpToCommit(cmp.fromId) }
                                .buttonStyle(.link)
                                .font(.system(.callout, design: .monospaced))
                            Text(cmp.fromSummary).font(.callout).lineLimit(1).foregroundStyle(.secondary)
                        }
                        HStack(spacing: 6) {
                            Text("Target").font(.caption.weight(.semibold)).foregroundStyle(.secondary).frame(width: 42, alignment: .leading)
                            Button(cmp.toShortId) { store.jumpToCommit(cmp.toId) }
                                .buttonStyle(.link)
                                .font(.system(.callout, design: .monospaced))
                            Text(cmp.toSummary).font(.callout).lineLimit(1).foregroundStyle(.secondary)
                        }
                    }
                    .padding(8)
                    .background(RoundedRectangle(cornerRadius: 6).fill(.quaternary.opacity(0.4)))

                    Divider()
                    let adds = cmp.files.reduce(0) { $0 + $1.additions }
                    let dels = cmp.files.reduce(0) { $0 + $1.deletions }
                    HStack {
                        Text("\(cmp.files.count) changed file\(cmp.files.count == 1 ? "" : "s")").font(.headline)
                        Spacer()
                        Text("+\(adds)").foregroundStyle(Palette.added)
                        Text("−\(dels)").foregroundStyle(Palette.removed)
                    }
                    .font(.callout.monospacedDigit())

                    if cmp.files.isEmpty {
                        EmptyHint(text: "No differences between these revisions")
                    } else {
                        VStack(spacing: 0) {
                            ForEach(cmp.files) { file in
                                CommitFileRow(
                                    file: file,
                                    selected: store.center == .diff && store.diffSource == .compare(from: cmp.fromId, to: cmp.toId, file: file.path)
                                ) {
                                    store.openDiff(.compare(from: cmp.fromId, to: cmp.toId, file: file.path))
                                }
                                .contextMenu {
                                    Button("Blame") { store.openBlame(file.path) }
                                    Button("File History") { store.openHistory(file.path) }
                                    Button("Copy Path") { store.copy(file.path) }
                                }
                            }
                        }
                    }
                }
                .padding(14)
            }
        } else {
            ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

// MARK: - Commit details

struct CommitDetailPanel: View {
    let store: RepoStore

    var body: some View {
        if let d = store.detail {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    HStack(spacing: 6) {
                        Text("commit").foregroundStyle(.secondary)
                        Text(d.shortId).font(.system(.body, design: .monospaced)).textSelection(.enabled)
                        Button { store.copy(d.id) } label: { Image(systemName: "doc.on.doc") }.buttonStyle(.borderless).help("Copy full SHA")
                        Spacer()
                    }
                    .font(.callout)
                    if !d.parents.isEmpty {
                        HStack(spacing: 6) {
                            Text(d.parents.count > 1 ? "parents" : "parent").foregroundStyle(.secondary)
                            ForEach(d.parents, id: \.self) { p in
                                Button(String(p.prefix(7))) { store.jumpToCommit(p) }
                                    .buttonStyle(.link)
                                    .font(.system(.callout, design: .monospaced))
                                    .fixedSize()
                            }
                            if d.parents.count > 1 { Text("· merge").foregroundStyle(.secondary) }
                        }
                        .font(.callout)
                        .lineLimit(1)
                    }

                    Text(d.summary).font(.title3.weight(.semibold)).textSelection(.enabled)
                    if !d.body.isEmpty {
                        Text(d.body).font(.callout).foregroundStyle(.secondary).textSelection(.enabled)
                    }

                    HStack(spacing: 10) {
                        Avatar(name: d.author, email: d.email, size: 30)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(d.author).fontWeight(.medium)
                            Text("authored \(Fmt.date(d.time))").font(.caption).foregroundStyle(.secondary)
                        }
                        Spacer()
                    }
                    .help(d.email)
                    if d.committer != d.author || abs(d.commitTime - d.time) > 60 {
                        Text("committed by \(d.committer) · \(Fmt.date(d.commitTime))").font(.caption).foregroundStyle(.secondary)
                    }

                    HStack {
                        Button("Cherry-pick") { store.cherryPick(d.id) }
                        Button("Revert") { store.revert(d.id) }
                        Button("Branch…") { store.newBranch(from: d.id) }
                        Menu("More") {
                            Button("Check Out (detached)") { store.checkoutCommit(d.id) }
                            Button("Create Tag…") { store.newTag(at: d.id) }
                            Divider()
                            Button("Reset Soft") { store.reset(d.id, mode: "soft") }
                            Button("Reset Mixed") { store.reset(d.id, mode: "mixed") }
                            Button("Reset Hard…") { store.reset(d.id, mode: "hard") }
                            Divider()
                            Button("Copy SHA") { store.copy(d.id) }
                            Button("Copy Message") { store.copy(d.message) }
                        }
                        .fixedSize()
                    }
                    .controlSize(.small)

                    Divider()
                    let adds = d.files.reduce(0) { $0 + $1.additions }
                    let dels = d.files.reduce(0) { $0 + $1.deletions }
                    HStack {
                        Text("\(d.files.count) changed file\(d.files.count == 1 ? "" : "s")").font(.headline)
                        Spacer()
                        Text("+\(adds)").foregroundStyle(Palette.added)
                        Text("−\(dels)").foregroundStyle(Palette.removed)
                    }
                    .font(.callout.monospacedDigit())

                    CommitFileBrowser(store: store, commitID: d.id, files: d.files)
                }
                .padding(14)
            }
        } else {
            ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// Path list or folder tree for the files in a commit.
struct CommitFileBrowser: View {
    let store: RepoStore
    let commitID: String
    let files: [FileStat]
    @AppStorage("commitFileLayout") private var layout = "path"
    @State private var preparedFor = ""
    @State private var expanded: Set<String> = []

    var body: some View {
        let tree = commitFileTree(files)
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Spacer(minLength: 0)
                Picker("File list", selection: $layout) {
                    Label("Path", systemImage: "list.bullet").tag("path")
                    Label("Tree", systemImage: "list.bullet.indent").tag("tree")
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .frame(width: 168)
                Spacer(minLength: 0)
            }
            .controlSize(.small)

            if layout == "tree" {
                Button("Expand All") { expanded = directoryPaths(in: files) }
                    .buttonStyle(.plain)
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                VStack(spacing: 0) {
                    ForEach(visibleRows(tree, depth: 0)) { row in
                        if let file = row.node.file {
                            fileRow(file, indent: CGFloat(row.depth) * 14 + 12)
                        } else {
                            folderRow(row)
                        }
                    }
                }
            } else {
                VStack(spacing: 0) {
                    ForEach(files) { f in fileRow(f) }
                }
            }
        }
        .onChange(of: commitID, initial: true) { _, id in
            guard preparedFor != id else { return }
            preparedFor = id
            expanded = files.count > wipAutoCollapseLimit ? [] : directoryPaths(in: files)
        }
    }

    private func fileRow(_ file: FileStat, indent: CGFloat = 0) -> some View {
        CommitFileRow(file: file, selected: store.center == .diff && store.diffSource == .commit(id: commitID, file: file.path), showDirectory: indent == 0, indent: indent) {
            store.openDiff(.commit(id: commitID, file: file.path))
        }
        .contextMenu {
            Button("Blame") { store.openBlame(file.path) }
            Button("File History") { store.openHistory(file.path) }
            Button("Open File") { store.openFile(file.path) }
            Button("Copy Path") { store.copy(file.path) }
        }
    }

    private func folderRow(_ row: CommitFileRowModel) -> some View {
        let open = expanded.contains(row.node.path)
        return HStack(spacing: 4) {
            Image(systemName: open ? "chevron.down" : "chevron.right")
                .font(.system(size: 9, weight: .bold))
                .foregroundStyle(.secondary)
                .frame(width: 12)
            Text(row.node.name).lineLimit(1)
            Spacer(minLength: 4)
            Image(systemName: "pencil")
                .font(.system(size: 10))
                .foregroundStyle(Palette.modified)
            Text("\(row.node.fileCount)")
                .foregroundStyle(.secondary)
        }
        .font(.system(size: 12.5).monospacedDigit())
        .padding(.leading, 6 + CGFloat(row.depth) * 14)
        .padding(.trailing, 6)
        .frame(height: 26)
        .contentShape(Rectangle())
        .rowHighlight()
        .onTapGesture {
            if open { expanded.remove(row.node.path) } else { expanded.insert(row.node.path) }
        }
    }

    private func visibleRows(_ nodes: [CommitFileNode], depth: Int) -> [CommitFileRowModel] {
        var rows: [CommitFileRowModel] = []
        for node in nodes {
            rows.append(CommitFileRowModel(node: node, depth: depth))
            if node.file == nil, expanded.contains(node.path) {
                rows.append(contentsOf: visibleRows(node.children, depth: depth + 1))
            }
        }
        return rows
    }
}

private struct CommitFileRowModel: Identifiable {
    let node: CommitFileNode
    let depth: Int
    var id: String { node.path }
}

private struct CommitFileNode {
    var name: String
    var path: String
    var file: FileStat?
    var children: [CommitFileNode]

    var fileCount: Int {
        if file != nil { return 1 }
        return children.reduce(0) { $0 + $1.fileCount }
    }
}

private func commitFileTree(_ files: [FileStat]) -> [CommitFileNode] {
    var root = CommitFileNode(name: "", path: "", file: nil, children: [])
    for file in files {
        let parts = file.path.split(separator: "/", omittingEmptySubsequences: true).map(String.init)
        guard !parts.isEmpty else { continue }
        insertCommitFile(file, parts: parts, into: &root, prefix: "")
    }
    return sortedCommitNodes(root.children)
}

private func insertCommitFile(_ file: FileStat, parts: [String], into node: inout CommitFileNode, prefix: String) {
    let name = parts[0]
    let path = prefix.isEmpty ? name : prefix + "/" + name
    if parts.count == 1 {
        node.children.append(CommitFileNode(name: name, path: file.path, file: file, children: []))
        return
    }
    if let i = node.children.firstIndex(where: { $0.file == nil && $0.name == name }) {
        insertCommitFile(file, parts: Array(parts.dropFirst()), into: &node.children[i], prefix: path)
    } else {
        var dir = CommitFileNode(name: name, path: path, file: nil, children: [])
        insertCommitFile(file, parts: Array(parts.dropFirst()), into: &dir, prefix: path)
        node.children.append(dir)
    }
}

private func sortedCommitNodes(_ nodes: [CommitFileNode]) -> [CommitFileNode] {
    nodes.map { node in
        var copy = node
        copy.children = sortedCommitNodes(node.children)
        return copy
    }.sorted { a, b in
        let ad = a.file == nil, bd = b.file == nil
        if ad != bd { return ad }
        return a.name.localizedStandardCompare(b.name) == .orderedAscending
    }
}

private func directoryPaths(in files: [FileStat]) -> Set<String> {
    var dirs: Set<String> = []
    for file in files {
        let parts = file.path.split(separator: "/", omittingEmptySubsequences: true).dropLast()
        var path = ""
        for part in parts {
            path = path.isEmpty ? String(part) : path + "/" + part
            dirs.insert(path)
        }
    }
    return dirs
}

struct CommitFileRow: View {
    let file: FileStat
    let selected: Bool
    var showDirectory = true
    var indent: CGFloat = 0
    let open: () -> Void

    var body: some View {
        HStack(spacing: 6) {
            StatusIcon(status: file.status)
            Text(file.path.fileName).lineLimit(1)
            if showDirectory {
                Text(file.path.directory).lineLimit(1).truncationMode(.head).foregroundStyle(.secondary).font(.system(size: 11))
            }
            Spacer(minLength: 4)
            if file.additions > 0 { Text("+\(file.additions)").foregroundStyle(Palette.added) }
            if file.deletions > 0 { Text("−\(file.deletions)").foregroundStyle(Palette.removed) }
        }
        .font(.system(size: 12.5).monospacedDigit())
        .padding(.leading, 6 + indent)
        .padding(.trailing, 6)
        .frame(height: 26)
        .contentShape(Rectangle())
        .rowHighlight(selected: selected)
        .onTapGesture(perform: open)
        .help(file.oldPath.map { "Renamed from \($0)" } ?? file.path)
    }
}

/// Files appear in several lists of one lazy stack; give each list its own identities
/// so a file moving between lists doesn't reuse the wrong row.
struct KeyedFile: Identifiable {
    let section: String
    let file: FileEntry
    var id: String { section + ":" + file.path }
}

extension Array where Element == FileEntry {
    func keyed(_ section: String) -> [KeyedFile] { map { KeyedFile(section: section, file: $0) } }
}
