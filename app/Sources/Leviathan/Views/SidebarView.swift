import SwiftUI

/// Compact GitKraken-style collapsible accordion section with count badge & inline actions.
struct AccordionSection<Trailing: View, Content: View>: View {
    let title: String
    let icon: String
    let count: Int?
    @Binding var isExpanded: Bool
    @ViewBuilder var trailing: Trailing
    @ViewBuilder var content: Content
    @State private var hovering = false

    init(
        title: String,
        icon: String,
        count: Int? = nil,
        isExpanded: Binding<Bool>,
        @ViewBuilder trailing: () -> Trailing = { EmptyView() },
        @ViewBuilder content: () -> Content
    ) {
        self.title = title
        self.icon = icon
        self.count = count
        self._isExpanded = isExpanded
        self.trailing = trailing()
        self.content = content()
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 6) {
                Button {
                    withAnimation(.easeInOut(duration: 0.14)) { isExpanded.toggle() }
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: isExpanded ? "chevron.down" : "chevron.right")
                            .font(.system(size: 8.5, weight: .bold))
                            .foregroundStyle(.secondary)
                            .frame(width: 10)
                        Image(systemName: icon)
                            .font(.system(size: 11))
                            .foregroundStyle(.secondary)
                            .frame(width: 14)
                        Text(title)
                            .font(.system(size: 10.5, weight: .semibold))
                            .textCase(.uppercase)
                            .tracking(0.4)
                            .foregroundStyle(.secondary)
                        Spacer(minLength: 4)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)

                if hovering {
                    trailing
                }
                if let count {
                    Text("\(count)")
                        .font(.system(size: 10.5, weight: .semibold).monospacedDigit())
                        .foregroundStyle(Color.accentColor)
                        .padding(.leading, 2)
                }
            }
            .padding(.horizontal, 10)
            .frame(height: 26)
            .background(hovering ? Color.primary.opacity(0.05) : Color.primary.opacity(0.02))
            .overlay(alignment: .top) { Rectangle().fill(Color.primary.opacity(0.08)).frame(height: 1) }
            .onHover { hovering = $0 }

            if isExpanded {
                VStack(spacing: 0) {
                    content
                }
                .padding(.vertical, 2)
            }
        }
    }
}

struct SidebarView: View {
    @Environment(\.appColors) private var colors
    let store: RepoStore
    @State private var filter = ""
    @FocusState private var filterFocused: Bool

    @AppStorage("sidebarExpanded.local") private var localExpanded = true
    @AppStorage("sidebarExpanded.remote") private var remoteExpanded = false
    @AppStorage("sidebarExpanded.worktrees") private var worktreesExpanded = false
    @AppStorage("sidebarExpanded.stashes") private var stashesExpanded = false
    @AppStorage("sidebarExpanded.tags") private var tagsExpanded = false

    private func matches(_ s: String) -> Bool { filter.isEmpty || s.localizedCaseInsensitiveContains(filter) }

    var body: some View {
        let refs = store.refs
        let localBranches = (refs?.local ?? [])
            .filter { matches($0.name) }
            .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
        let remoteBranches = (refs?.remote ?? []).filter { matches($0.name) }
        let tags = (refs?.tags ?? []).filter { matches($0.name) }
        let stashes = refs?.stashes ?? []

        VStack(spacing: 0) {
            HStack(spacing: 6) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 11))
                    .foregroundStyle(.secondary)
                TextField("Filter (⌥⌘F)", text: $filter)
                    .textFieldStyle(.plain)
                    .font(.system(size: 11.5))
                    .focused($filterFocused)
                    .onChange(of: store.focusSidebarFilterTrigger) { _, _ in filterFocused = true }
                if !filter.isEmpty {
                    Button { filter = "" } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 11))
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 8)
            .frame(height: 26)
            .background(RoundedRectangle(cornerRadius: 5).fill(Color(nsColor: .textBackgroundColor)))
            .overlay(RoundedRectangle(cornerRadius: 5).stroke(Color.primary.opacity(0.12), lineWidth: 1))
            .padding(.horizontal, 8)
            .padding(.vertical, 6)

            ScrollView {
                LazyVStack(spacing: 0) {
                    AccordionSection(
                        title: "Local",
                        icon: "laptopcomputer",
                        count: localBranches.count,
                        isExpanded: filter.isEmpty ? $localExpanded : .constant(true)
                    ) {
                        Button { store.newBranch() } label: { Image(systemName: "plus").font(.system(size: 10, weight: .semibold)) }
                            .buttonStyle(.plain)
                            .foregroundStyle(.secondary)
                            .help("New branch")
                    } content: {
                        BranchTreeView(branches: localBranches, prefixToStrip: nil, forceExpand: !filter.isEmpty, store: store)
                    }

                    AccordionSection(
                        title: "Remote",
                        icon: "cloud",
                        count: remoteBranches.count,
                        isExpanded: filter.isEmpty ? $remoteExpanded : .constant(true)
                    ) {
                        Button { store.addRemote() } label: { Image(systemName: "plus").font(.system(size: 10, weight: .semibold)) }
                            .buttonStyle(.plain)
                            .foregroundStyle(.secondary)
                            .help("Add remote")
                    } content: {
                        ForEach(refs?.remotes ?? []) { r in
                            RemoteGroup(
                                remote: r,
                                branches: remoteBranches
                                    .filter { $0.remote == r.name }
                                    .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending },
                                forceExpand: !filter.isEmpty,
                                store: store
                            )
                        }
                    }

                    WorktreeSection(store: store, filter: filter, isExpanded: filter.isEmpty ? $worktreesExpanded : .constant(true))

                    AccordionSection(
                        title: "Stashes",
                        icon: "tray.full",
                        count: stashes.count,
                        isExpanded: $stashesExpanded
                    ) {
                        Button { store.stash() } label: { Image(systemName: "plus").font(.system(size: 10, weight: .semibold)) }
                            .buttonStyle(.plain)
                            .foregroundStyle(.secondary)
                            .help("Stash changes")
                    } content: {
                        ForEach(stashes) { s in
                            StashRow(stash: s, store: store)
                        }
                    }

                    if let forge = store.forge, forge.provider != nil {
                        PullRequestSection(store: store, forge: forge)
                    }

                    AccordionSection(
                        title: "Tags",
                        icon: "tag",
                        count: tags.count,
                        isExpanded: filter.isEmpty ? $tagsExpanded : .constant(true)
                    ) {
                        EmptyView()
                    } content: {
                        ForEach(tags) { t in
                            TagRow(tag: t, store: store)
                        }
                    }

                    if !store.submodules.isEmpty {
                        SubmoduleSection(store: store)
                    }
                    if let lfs = store.lfs, lfs.installed || !lfs.patterns.isEmpty {
                        LFSSection(store: store, info: lfs)
                    }
                }
            }
            Divider()
            Button { store.openReflog() } label: {
                Label("Reflog", systemImage: "clock.arrow.circlepath")
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(10)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .background(store.center == .reflog ? Color.accentColor.opacity(0.15) : .clear)
        }
        .background(colors.panel)
    }
}

// MARK: - Hierarchical branch folder tree (matches GitKraken's feat/, release/ folders)

private struct BranchTreeNode: Identifiable {
    let id: String
    let name: String
    var branch: BranchInfo?
    var children: [BranchTreeNode]
}

private func buildBranchTree(_ branches: [BranchInfo], stripPrefix: String?) -> [BranchTreeNode] {
    var root = BranchTreeNode(id: "", name: "", branch: nil, children: [])
    for b in branches {
        let display: String
        if let p = stripPrefix, b.name.hasPrefix(p) {
            display = String(b.name.dropFirst(p.count))
        } else {
            display = b.name
        }
        let parts = display.split(separator: "/").map(String.init)
        insertBranch(b, parts: parts.isEmpty ? [display] : parts, into: &root, pathPrefix: stripPrefix ?? "")
    }
    return sortBranchTree(root.children)
}

private func insertBranch(_ branch: BranchInfo, parts: [String], into node: inout BranchTreeNode, pathPrefix: String) {
    let head = parts[0]
    let full = pathPrefix.isEmpty ? head : "\(pathPrefix)/\(head)"
    if parts.count == 1 {
        node.children.append(BranchTreeNode(id: "b:\(branch.fullName)", name: head, branch: branch, children: []))
        return
    }
    if let idx = node.children.firstIndex(where: { $0.branch == nil && $0.name == head }) {
        insertBranch(branch, parts: Array(parts.dropFirst()), into: &node.children[idx], pathPrefix: full)
    } else {
        var folder = BranchTreeNode(id: "f:\(full)", name: head, branch: nil, children: [])
        insertBranch(branch, parts: Array(parts.dropFirst()), into: &folder, pathPrefix: full)
        node.children.append(folder)
    }
}

private func sortBranchTree(_ nodes: [BranchTreeNode]) -> [BranchTreeNode] {
    nodes.map { n in
        var copy = n
        copy.children = sortBranchTree(n.children)
        return copy
    }.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
}

private struct BranchTreeView: View {
    let branches: [BranchInfo]
    let prefixToStrip: String?
    var depth: Int = 0
    let forceExpand: Bool
    let store: RepoStore

    var body: some View {
        let nodes = buildBranchTree(branches, stripPrefix: prefixToStrip)
        ForEach(nodes) { node in
            BranchNodeRow(node: node, depth: depth, forceExpand: forceExpand, store: store)
        }
    }
}

private struct BranchNodeRow: View {
    let node: BranchTreeNode
    let depth: Int
    let forceExpand: Bool
    let store: RepoStore
    @State private var expanded = false

    private var containsHead: Bool {
        if node.branch?.isHead == true { return true }
        return node.children.contains { hasHead($0) }
    }

    private func hasHead(_ n: BranchTreeNode) -> Bool {
        if n.branch?.isHead == true { return true }
        return n.children.contains { hasHead($0) }
    }

    var body: some View {
        if let branch = node.branch {
            BranchRow(branch: branch, displayName: node.name, depth: depth, store: store)
        } else {
            let isOpen = forceExpand || expanded || containsHead
            VStack(spacing: 0) {
                HStack(spacing: 6) {
                    Image(systemName: isOpen ? "folder.fill" : "folder")
                        .font(.system(size: 10.5))
                        .foregroundStyle(.secondary)
                        .frame(width: 14)
                    Text(node.name)
                        .font(.system(size: 12))
                        .lineLimit(1)
                    Spacer(minLength: 4)
                    Text("\(countLeaves(node))")
                        .font(.system(size: 10).monospacedDigit())
                        .foregroundStyle(.tertiary)
                }
                .padding(.leading, 14 + CGFloat(depth) * 14)
                .padding(.trailing, 10)
                .frame(height: 22)
                .contentShape(Rectangle())
                .rowHighlight()
                .onTapGesture {
                    withAnimation(.easeInOut(duration: 0.12)) { expanded.toggle() }
                }

                if isOpen {
                    ForEach(node.children) { child in
                        BranchNodeRow(node: child, depth: depth + 1, forceExpand: forceExpand, store: store)
                    }
                }
            }
        }
    }

    private func countLeaves(_ n: BranchTreeNode) -> Int {
        if n.branch != nil { return 1 }
        return n.children.reduce(0) { $0 + countLeaves($1) }
    }
}

struct TagMenu: View {
    let store: RepoStore
    let tag: TagInfo

    var body: some View {
        let remotes = store.refs?.remotes ?? []
        Button("Check Out") { store.checkoutCommit(tag.target) }
        Button("Create Branch Here…") { store.newBranch(from: tag.target) }
        if remotes.count > 1 {
            Menu("Push Tag to Remote") {
                ForEach(remotes) { r in
                    Button("Push to \(r.name)") { store.pushTag(tag, remote: r.name) }
                }
            }
        } else {
            Button("Push Tag") { store.pushTag(tag, remote: remotes.first?.name) }
        }
        Button("Copy Name") { store.copy(tag.name) }
        Divider()
        Button("Delete Tag Locally…", role: .destructive) { store.deleteTag(tag) }
        if remotes.count == 1, let r = remotes.first {
            Button("Delete Tag from \(r.name)…", role: .destructive) {
                store.deleteRemoteTag(tag, remotes: [r.name])
            }
        } else if remotes.count > 1 {
            Menu("Delete Tag from Remote") {
                ForEach(remotes) { r in
                    Button("Delete from \(r.name)…", role: .destructive) {
                        store.deleteRemoteTag(tag, remotes: [r.name])
                    }
                }
                Divider()
                Button("Delete from All Remotes…", role: .destructive) {
                    store.deleteRemoteTag(tag, remotes: remotes.map(\.name))
                }
            }
        }
    }
}

private struct TagRow: View {
    let tag: TagInfo
    let store: RepoStore

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "tag")
                .font(.system(size: 10.5))
                .foregroundStyle(.secondary)
                .frame(width: 14)
            Text(tag.name)
                .font(.system(size: 12))
                .lineLimit(1)
            Spacer(minLength: 4)
        }
        .padding(.leading, 14)
        .padding(.trailing, 10)
        .frame(height: 22)
        .contentShape(Rectangle())
        .rowHighlight()
        .onTapGesture { store.jumpToCommit(tag.target) }
        .contextMenu { TagMenu(store: store, tag: tag) }
    }
}

private struct StashRow: View {
    let stash: StashInfo
    let store: RepoStore

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "tray")
                .font(.system(size: 10.5))
                .foregroundStyle(.secondary)
                .frame(width: 14)
            Text(stash.message)
                .font(.system(size: 12))
                .lineLimit(1)
            Spacer(minLength: 4)
            Text("#\(stash.index)")
                .font(.system(size: 10, design: .monospaced))
                .foregroundStyle(.tertiary)
        }
        .padding(.leading, 14)
        .padding(.trailing, 10)
        .frame(height: 22)
        .contentShape(Rectangle())
        .rowHighlight()
        .onTapGesture { store.jumpToCommit(stash.target) }
        .help("stash@{\(stash.index)}: \(stash.message)")
        .contextMenu {
            Button("Apply") { store.stashOp("apply", stash) }
            Button("Pop") { store.stashOp("pop", stash) }
            Button("Create Branch from Stash…") { store.branchFromStash(stash) }
            Divider()
            Button("Drop…", role: .destructive) { store.stashOp("drop", stash) }
        }
    }
}

/// One remote, collapsed independently of the Remote section.
private struct RemoteGroup: View {
    let remote: RemoteInfo
    let branches: [BranchInfo]
    let forceExpand: Bool
    let store: RepoStore
    @AppStorage private var expanded: Bool

    init(remote: RemoteInfo, branches: [BranchInfo], forceExpand: Bool, store: RepoStore) {
        self.remote = remote
        self.branches = branches
        self.forceExpand = forceExpand
        self.store = store
        _expanded = AppStorage(wrappedValue: false, "sidebarExpanded.remote.\(remote.name)")
    }

    var body: some View {
        let isOpen = forceExpand || expanded
        VStack(spacing: 0) {
            HStack(spacing: 6) {
                Image(systemName: isOpen ? "chevron.down" : "chevron.right")
                    .font(.system(size: 8.5, weight: .bold))
                    .foregroundStyle(.secondary)
                    .frame(width: 10)
                Image(systemName: "cloud")
                    .font(.system(size: 11))
                    .foregroundStyle(.secondary)
                    .frame(width: 14)
                Text(remote.name)
                    .font(.system(size: 12, weight: .medium))
                    .lineLimit(1)
                Spacer(minLength: 4)
                Text("\(branches.count)")
                    .font(.system(size: 10).monospacedDigit())
                    .foregroundStyle(.tertiary)
            }
            .padding(.leading, 12)
            .padding(.trailing, 10)
            .frame(height: 22)
            .contentShape(Rectangle())
            .rowHighlight()
            .help(remote.url ?? "")
            .onTapGesture {
                withAnimation(.easeInOut(duration: 0.12)) { expanded.toggle() }
            }
            .dropDestination(for: String.self) { items, _ in
                guard let first = items.first, first.hasPrefix("branch:") else { return false }
                let branchName = String(first.dropFirst("branch:".count))
                store.handleBranchDropOnRemote(branch: branchName, remote: remote.name)
                return true
            }
            .contextMenu {
                Button("Fetch \(remote.name)") { store.fetch(remote: remote.name) }
                Button("Edit URL…") { store.editRemoteURL(remote) }
                if let u = remote.url { Button("Copy URL") { store.copy(u) } }
                Divider()
                Button("Remove Remote…", role: .destructive) { store.removeRemote(remote) }
            }

            if isOpen {
                BranchTreeView(branches: branches, prefixToStrip: "\(remote.name)/", depth: 1, forceExpand: forceExpand, store: store)
            }
        }
    }
}

struct BranchRow: View {
    let branch: BranchInfo
    var displayName: String? = nil
    var depth: Int = 0
    let store: RepoStore
    @State private var dropTargeted = false

    var body: some View {
        let current = store.status?.branch
        let isSolo = store.soloRefs.contains(branch.fullName)
        let isHidden = store.hiddenRefs.contains(branch.fullName)
        let linkedWT = branch.remote == nil ? store.worktree(forBranch: branch.fullName) : nil
        let labelText = displayName ?? (branch.remote.map { String(branch.name.dropFirst($0.count + 1)) } ?? branch.name)

        HStack(spacing: 6) {
            Image(systemName: branch.isHead ? "checkmark.square.fill" : (branch.worktreePath != nil ? "rectangle.stack.fill" : "arrow.triangle.branch"))
                .foregroundStyle(branch.isHead ? Palette.added : (branch.worktreePath != nil ? Palette.renamed : .secondary))
                .font(.system(size: 11))
                .frame(width: 14)
            Text(labelText)
                .font(.system(size: 12, weight: branch.isHead ? .semibold : .regular))
                .foregroundStyle(isHidden ? .tertiary : .primary)
                .lineLimit(1)
            Spacer(minLength: 4)
            if isSolo {
                Image(systemName: "eye.fill").font(.system(size: 9)).foregroundStyle(Color.accentColor).help("Soloed in graph")
            } else if isHidden {
                Image(systemName: "eye.slash").font(.system(size: 9)).foregroundStyle(.secondary).help("Hidden in graph")
            }
            if let wtPath = branch.worktreePath {
                Text(wtPath.fileName)
                    .font(.system(size: 9, weight: .semibold))
                    .padding(.horizontal, 4)
                    .padding(.vertical, 1)
                    .background(Capsule().fill(Palette.renamed.opacity(0.22)))
                    .help("Checked out in worktree: \(wtPath)")
            }
            if branch.remote == nil, let pr = store.pr(for: branch.name) {
                Text(verbatim: "#\(pr.number)").font(.system(size: 9, weight: .bold)).padding(.horizontal, 4).padding(.vertical, 1)
                    .background(Capsule().fill(Palette.lane(4).opacity(0.3)))
                    .help("\(store.forge?.noun ?? "Pull request") #\(pr.number): \(pr.title)")
            }
            if branch.ahead > 0 { Text("\(branch.ahead)↑").font(.system(size: 10).monospacedDigit()).foregroundStyle(.secondary) }
            if branch.behind > 0 { Text("\(branch.behind)↓").font(.system(size: 10).monospacedDigit()).foregroundStyle(.secondary) }
        }
        .padding(.leading, 14 + CGFloat(depth) * 14)
        .padding(.trailing, 10)
        .frame(height: 22)
        .background(dropTargeted ? Color.accentColor.opacity(0.25) : (branch.isHead ? Color.accentColor.opacity(0.16) : .clear))
        .contentShape(Rectangle())
        .rowHighlight()
        .draggable("branch:\(branch.name)")
        .dropDestination(for: String.self) { items, _ in
            guard let first = items.first, first.hasPrefix("branch:") else { return false }
            let src = String(first.dropFirst("branch:".count))
            guard src != branch.name else { return false }
            store.handleBranchDrop(source: src, target: branch.name)
            return true
        } isTargeted: { dropTargeted = $0 }
        .onTapGesture(count: 2) { if !branch.isHead { store.checkout(branch) } }
        .onTapGesture { store.jumpToCommit(branch.target) }
        .help(rowHelp)
        .contextMenu {
            if let wtPath = branch.worktreePath {
                Button("Open Worktree (\(wtPath.fileName))") { store.openWorktree(wtPath) }
            } else if !branch.isHead {
                Button("Check Out \(branch.name)") { store.checkout(branch) }
            }
            if let current, !branch.isHead, branch.name != current {
                Divider()
                Button("Merge \(branch.name) into \(current)") { store.merge(branch.name) }
                Menu("Merge Options") {
                    Button("Fast-Forward Only (--ff-only)") { store.merge(branch.name, mode: "ff-only") }
                    Button("Create Merge Commit (--no-ff)") { store.merge(branch.name, mode: "no-ff") }
                    Button("Squash Merge (--squash)") { store.merge(branch.name, mode: "squash") }
                }
                Button("Rebase \(current) onto \(branch.name)") { store.rebase(onto: branch.name) }
                Button("Compare with \(current)") { store.compare(from: current, to: branch.name) }
            }
            Divider()
            Button("Create Branch Here…") { store.newBranch(from: branch.name) }
            if branch.worktreePath == nil && !branch.isHead {
                Button("Create Worktree Here…") { store.openCreateWorktree(prefill: branch.name) }
            }
            Button("Create Tag Here…") { store.newTag(at: branch.target) }
            if branch.remote == nil {
                Button("Show Reflog…") { store.openReflog(branch.fullName) }
            }
            Divider()
            Button(store.pinnedRef == branch.fullName ? "Unpin from Left" : "Pin to Left") { store.togglePinRef(branch.fullName) }
            Button(isSolo ? "Unsolo in Graph" : "Solo in Graph") { store.toggleSolo(branch.fullName) }
            Button(isHidden ? "Show in Graph" : "Hide in Graph") { store.toggleHide(branch.fullName) }
            if branch.remote == nil {
                Divider()
                Button("Rename…") { store.renameBranch(branch) }
                if let remotes = store.refs?.remote.filter({ $0.name.hasSuffix("/" + branch.name) }), !remotes.isEmpty, branch.upstream == nil {
                    Menu("Set Upstream") {
                        ForEach(remotes) { r in Button(r.name) { store.setUpstream(branch, r.name) } }
                    }
                }
            }
            if branch.remote == nil, store.forge?.authenticated == true {
                if let pr = store.pr(for: branch.name) {
                    Button("Open \(store.forge?.noun ?? "Pull Request") #\(pr.number)") { store.openURL(pr.url) }
                } else if branch.isHead {
                    Button("Create \(store.forge?.noun ?? "Pull Request")…") { store.showCreatePR = true }
                }
            }
            Button("Copy Branch Name") { store.copy(branch.name) }
            if !branch.isHead {
                Divider()
                if let wt = linkedWT {
                    Button("Remove Worktree (\(wt.name))…", role: .destructive) { store.removeWorktree(wt, deleteBranch: false) }
                    Button("Remove Worktree & Delete \(branch.name)…", role: .destructive) { store.removeWorktree(wt, deleteBranch: true) }
                } else if branch.worktreePath == nil {
                    Button(branch.remote == nil ? "Delete \(branch.name)…" : "Delete \(branch.name) on Remote…", role: .destructive) { store.deleteBranch(branch) }
                    if branch.remote == nil, let rem = store.refs?.remote.first(where: { $0.name == branch.upstream || $0.name.hasSuffix("/" + branch.name) }) {
                        Button("Delete \(branch.name) and \(rem.name)…", role: .destructive) { store.deleteBranchBoth(local: branch, remote: rem) }
                    }
                }
            }
        }
    }

    private var rowHelp: String {
        if let wtPath = branch.worktreePath {
            return "Checked out in worktree \(wtPath). Double-click to open worktree."
        }
        return branch.upstream.map { "Tracking \($0). Double-click to check out." } ?? "Double-click to check out"
    }
}
