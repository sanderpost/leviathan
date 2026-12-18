import SwiftUI

struct SidebarView: View {
    let store: RepoStore
    @State private var filter = ""
    @FocusState private var filterFocused: Bool
    // Owned here so a refs refresh cannot pop the groups back open.
    @AppStorage("sidebarExpanded.local") private var localExpanded = true
    @AppStorage("sidebarExpanded.remote") private var remoteExpanded = true
    @AppStorage("sidebarExpanded.tags") private var tagsExpanded = true
    @AppStorage("sidebarExpanded.stashes") private var stashesExpanded = true

    private func matches(_ s: String) -> Bool { filter.isEmpty || s.localizedCaseInsensitiveContains(filter) }

    var body: some View {
        let refs = store.refs
        VStack(spacing: 0) {
            TextField("Filter", text: $filter)
                .textFieldStyle(.roundedBorder)
                .focused($filterFocused)
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
                .onChange(of: store.focusSidebarFilterTrigger) { _, _ in filterFocused = true }
            List {
                Section(isExpanded: $localExpanded) {
                    ForEach((refs?.local ?? []).filter { matches($0.name) }) { b in
                        BranchRow(branch: b, store: store)
                    }
                } header: {
                    HStack {
                        Label("Local", systemImage: "laptopcomputer")
                        Spacer()
                        Button { store.newBranch() } label: { Image(systemName: "plus") }.buttonStyle(.borderless).help("New branch")
                    }
                }

                Section(isExpanded: $remoteExpanded) {
                    ForEach(refs?.remotes ?? []) { r in
                        RemoteGroup(remote: r, branches: (refs?.remote ?? []).filter { $0.remote == r.name && matches($0.name) }, store: store)
                    }
                } header: {
                    HStack {
                        Label("Remote", systemImage: "cloud")
                        Spacer()
                        Button { store.addRemote() } label: { Image(systemName: "plus") }.buttonStyle(.borderless).help("Add remote")
                    }
                }

                WorktreeSection(store: store, filter: filter)

                if let forge = store.forge, forge.provider != nil {
                    PullRequestSection(store: store, forge: forge)
                }

                Section(isExpanded: $tagsExpanded) {
                    ForEach((refs?.tags ?? []).filter { matches($0.name) }.reversed()) { t in
                        Label(t.name, systemImage: "tag")
                            .lineLimit(1)
                            .contentShape(Rectangle())
                            .onTapGesture { store.jumpToCommit(t.target) }
                            .contextMenu { TagMenu(store: store, tag: t) }
                    }
                } header: { Label("Tags", systemImage: "tag") }

                Section(isExpanded: $stashesExpanded) {
                    ForEach(refs?.stashes ?? []) { s in
                        VStack(alignment: .leading, spacing: 1) {
                            Text(s.message).lineLimit(1)
                            Text("stash@{\(s.index)}").font(.caption2).foregroundStyle(.secondary)
                        }
                        .contentShape(Rectangle())
                        .onTapGesture { store.selectCommit(s.target) }
                        .contextMenu {
                            Button("Apply") { store.stashOp("apply", s) }
                            Button("Pop") { store.stashOp("pop", s) }
                            Button("Create Branch from Stash…") { store.branchFromStash(s) }
                            Divider()
                            Button("Drop…", role: .destructive) { store.stashOp("drop", s) }
                        }
                    }
                } header: { Label("Stashes", systemImage: "tray.full") }

                if !store.submodules.isEmpty {
                    SubmoduleSection(store: store)
                }
                if let lfs = store.lfs, lfs.installed || !lfs.patterns.isEmpty {
                    LFSSection(store: store, info: lfs)
                }
            }
            .listStyle(.sidebar)
        }
    }
}

struct TagMenu: View {
    let store: RepoStore
    let tag: TagInfo

    var body: some View {
        Button("Check Out") { store.checkoutCommit(tag.target) }
        Button("Push Tag") { store.pushTag(tag) }
        Button("Copy Name") { store.copy(tag.name) }
        Divider()
        Button("Delete Tag…", role: .destructive) { store.deleteTag(tag) }
    }
}

/// One remote, collapsed independently of the Remote section.
private struct RemoteGroup: View {
    let remote: RemoteInfo
    let branches: [BranchInfo]
    let store: RepoStore
    @AppStorage private var expanded: Bool

    init(remote: RemoteInfo, branches: [BranchInfo], store: RepoStore) {
        self.remote = remote
        self.branches = branches
        self.store = store
        _expanded = AppStorage(wrappedValue: true, "sidebarExpanded.remote.\(remote.name)")
    }

    var body: some View {
        DisclosureGroup(isExpanded: $expanded) {
            ForEach(branches) { b in
                BranchRow(branch: b, store: store)
            }
        } label: {
            Label(remote.name, systemImage: "cloud")
                .help(remote.url ?? "")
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
        }
    }
}

struct BranchRow: View {
    let branch: BranchInfo
    let store: RepoStore
    @State private var dropTargeted = false

    var body: some View {
        let current = store.status?.branch
        let isSolo = store.soloRefs.contains(branch.fullName)
        let isHidden = store.hiddenRefs.contains(branch.fullName)
        let linkedWT = branch.remote == nil ? store.worktree(forBranch: branch.fullName) : nil

        HStack(spacing: 6) {
            Image(systemName: branch.isHead ? "checkmark.circle.fill" : (branch.worktreePath != nil ? "rectangle.stack.fill" : "arrow.triangle.branch"))
                .foregroundStyle(branch.isHead ? Palette.added : (branch.worktreePath != nil ? Palette.renamed : .secondary))
                .font(.system(size: 11))
            Text(branch.remote.map { String(branch.name.dropFirst($0.count + 1)) } ?? branch.name)
                .fontWeight(branch.isHead ? .semibold : .regular)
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
            if branch.ahead > 0 { Text("↑\(branch.ahead)").font(.caption2.monospacedDigit()).foregroundStyle(.secondary) }
            if branch.behind > 0 { Text("↓\(branch.behind)").font(.caption2.monospacedDigit()).foregroundStyle(.secondary) }
        }
        .padding(.horizontal, 2)
        .background(dropTargeted ? Color.accentColor.opacity(0.22) : .clear, in: RoundedRectangle(cornerRadius: 4))
        .contentShape(Rectangle())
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
