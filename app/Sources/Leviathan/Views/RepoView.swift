import SwiftUI

struct RepoView: View {
    @Bindable var store: RepoStore
    @FocusState private var searchFocused: Bool
    @State private var columnVisibility: NavigationSplitViewVisibility = .all
    @Environment(\.appColors) private var colors
    let isOpening: Bool
    let close: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            actionBar
            NavigationSplitView(columnVisibility: $columnVisibility) {
                SidebarView(store: store)
                    .id(store.path)
                    .navigationSplitViewColumnWidth(min: 200, ideal: 250, max: 380)
            } detail: {
                VStack(spacing: 0) {
                    if let st = store.status, st.state != "clean" { OperationBanner(store: store, state: st.state) }
                    if store.center != .reflog && store.hasGraphFilter {
                        GraphFilterBanner(solo: store.soloRefs.count, hidden: store.hiddenRefs.count) { store.clearGraphFilters() }
                    }
                    if store.center != .reflog, let ids = store.searchIDs { SearchBanner(count: ids.count) { store.search = ""; store.searchIDs = nil } }
                    HSplitView {
                        CenterView(store: store)
                            .id(store.path)
                            .frame(minWidth: 520, maxWidth: .infinity, maxHeight: .infinity)
                            .opacity(isOpening ? 0 : 1)
                            .overlay {
                                if isOpening {
                                    ProgressView("Opening \(store.name)…").controlSize(.small)
                                }
                            }
                            .layoutPriority(1)
                        InspectorView(store: store)
                            .id(store.path)
                            .frame(minWidth: 300, idealWidth: 340, maxWidth: 560, maxHeight: .infinity)
                    }
                }
            }
        }
        .navigationTitle(store.name)
        .navigationSubtitle(subtitle)
        .disabled(isOpening)
        .onChange(of: store.search) { _, new in if new.isEmpty { store.searchIDs = nil } }
        .overlay(alignment: .bottom) { ToastView(store: store) }
        .alert("Git reported a problem", isPresented: Binding(get: { store.errorMessage != nil }, set: { if !$0 { store.errorMessage = nil } })) {
            Button("OK", role: .cancel) {}
            Button("Copy Message") { store.copy(store.errorMessage ?? "") }
        } message: {
            Text(store.errorMessage ?? "")
        }
        .alert(store.confirm?.title ?? "", isPresented: Binding(get: { store.confirm != nil }, set: { if !$0 { store.confirm = nil } }), presenting: store.confirm) { c in
            Button(c.confirm, role: .destructive) { c.action() }
            Button("Cancel", role: .cancel) {}
        } message: { c in Text(c.message) }
        .confirmationDialog(
            store.upstreamSync.map { $0.diverged ? "Reset local \($0.local) to \($0.remote)?" : "Your local \($0.local) is behind \($0.remote)." } ?? "",
            isPresented: Binding(get: { store.upstreamSync != nil }, set: { if !$0 { store.upstreamSync = nil } }),
            presenting: store.upstreamSync
        ) { req in
            if req.diverged {
                Button("Cancel", role: .cancel) {}
                if req.dirty {
                    Button("Stash and Reset", role: .destructive) { store.applyUpstreamSync(req, stash: true) }
                } else {
                    Button("Reset local \(req.local) to \(req.remote)", role: .destructive) { store.applyUpstreamSync(req, stash: false) }
                }
            } else {
                if req.dirty {
                    Button("Stash and Fast-forward local \(req.local)") { store.applyUpstreamSync(req, stash: true) }
                } else {
                    Button("Fast-forward local \(req.local)") { store.applyUpstreamSync(req, stash: false) }
                }
                Button("Cancel", role: .cancel) {}
            }
        } message: { req in
            Text(upstreamSyncMessage(req))
        }
        .sheet(item: $store.prompt) { PromptSheet(request: $0) }
        .sheet(item: $store.rebaseRequest) { InteractiveRebaseSheet(store: store, request: $0) }
        .sheet(isPresented: $store.showCreatePR) { CreatePRSheet(store: store) }
        .sheet(isPresented: $store.showCreateWorktree) { CreateWorktreeSheet(store: store, prefillRef: store.createWorktreePrefillRef) }
        .confirmationDialog(
            dropBranchTitle,
            isPresented: Binding(get: { store.dropBranch != nil }, set: { if !$0 { store.dropBranch = nil } }),
            presenting: store.dropBranch
        ) { req in
            let cur = store.status?.branch
            if cur == req.target {
                Button("Merge \(req.source) into \(req.target)") { store.merge(req.source) }
                Button("Fast-Forward \(req.target) to \(req.source)") { store.merge(req.source, mode: "ff-only") }
                Button("Rebase \(req.target) onto \(req.source)") { store.rebase(onto: req.source) }
            } else if cur == req.source {
                Button("Merge \(req.target) into \(req.source)") { store.merge(req.target) }
                Button("Rebase \(req.source) onto \(req.target)") { store.rebase(onto: req.target) }
            } else {
                Button("Check Out \(req.target) & Merge \(req.source)") {
                    if let b = store.refs?.local.first(where: { $0.name == req.target }) {
                        store.act(.checkout(target: b.name, remote: false, autoStash: true), label: "Checkout") {
                            store.merge(req.source)
                        }
                    }
                }
                Button("Compare \(req.source) ↔ \(req.target)") { store.compare(from: req.source, to: req.target) }
            }
            Button("Cancel", role: .cancel) {}
        }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            if !isOpening { store.scheduleRefresh() }
        }
    }

    private func upstreamSyncMessage(_ req: UpstreamSyncRequest) -> String {
        var lines: [String] = []
        if req.diverged {
            lines.append("Local \(req.local) has commits that are not on \(req.remote). Resetting discards them:")
            lines.append(contentsOf: req.lost)
        } else {
            lines.append("Fast-forward local \(req.local) to \(req.remote)? This only moves the branch forward.")
        }
        if req.dirty {
            lines.append("The working tree has uncommitted changes. Stash them first; they will not be discarded silently.")
        } else if !req.checkedOut {
            lines.append("\(req.local) is not checked out, so only the branch ref will move.")
        }
        return lines.joined(separator: "\n")
    }

    private var dropBranchTitle: String {
        guard let d = store.dropBranch else { return "" }
        return "Drop \(d.source) onto \(d.target)"
    }

    private var subtitle: String {
        guard let st = store.status else { return isOpening ? "Opening…" : "" }
        let base = st.branch ?? "detached HEAD"
        var parts = [base]
        if store.isLinkedWorktree { parts.append("worktree") }
        if st.ahead > 0 { parts.append("↑\(st.ahead)") }
        if st.behind > 0 { parts.append("↓\(st.behind)") }
        return parts.joined(separator: "  ")
    }

    private var fileViewOpen: Bool {
        switch store.center {
        case .diff, .blame, .history, .merge: true
        case .graph, .reflog: false
        }
    }

    private var actionBar: some View {
        HStack(spacing: 0) {
            HStack(spacing: 10) {
                Button {
                    columnVisibility = columnVisibility == .detailOnly ? .all : .detailOnly
                } label: {
                    Label("Toggle sidebar", systemImage: "sidebar.left")
                }
                .labelStyle(.iconOnly)
                .help("Toggle sidebar")
                Button(action: close) { Label("Repositories", systemImage: "square.grid.2x2") }
                    .labelStyle(.iconOnly)
                    .help("Back to repositories")
                VStack(alignment: .leading, spacing: 0) {
                    Text(store.name).font(.headline).lineLimit(1)
                    Text(subtitle).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
                .frame(minWidth: 80, maxWidth: 220, alignment: .leading)
                Spacer(minLength: 0)
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            HStack(spacing: 8) {
                Button { store.undo() } label: { Label("Undo", systemImage: "arrow.uturn.backward") }
                    .help(store.undoLabel.map { "Undo \($0) (⌥⌘Z)" } ?? "Nothing to undo")
                    .disabled(!store.canUndo)
                Button { store.redo() } label: { Label("Redo", systemImage: "arrow.uturn.forward") }
                    .help(store.redoLabel.map { "Redo \($0) (⇧⌥⌘Z)" } ?? "Nothing to redo")
                    .disabled(!store.canRedo)
                Button { store.fetch() } label: { Label("Fetch", systemImage: "arrow.triangle.2.circlepath") }
                    .help("Fetch all remotes")
                HStack(spacing: 2) {
                    Button { store.pull() } label: {
                        Label(store.status.map { $0.behind > 0 ? "Pull \($0.behind)" : "Pull" } ?? "Pull", systemImage: "arrow.down.circle")
                    }
                    .help("Pull")
                    Menu {
                        Button("Pull (merge if needed)") { store.pull("merge") }
                        Button("Pull (fast-forward only)") { store.pull("ff-only") }
                        Button("Pull (rebase)") { store.pull("rebase") }
                    } label: {
                        Image(systemName: "chevron.down")
                    }
                    .menuIndicator(.hidden)
                    .help("Pull options")
                }
                HStack(spacing: 2) {
                    Button { store.push() } label: {
                        Label(store.status.map { $0.ahead > 0 ? "Push \($0.ahead)" : "Push" } ?? "Push", systemImage: "arrow.up.circle")
                    }
                    .help("Push")
                    Menu {
                        Button("Push") { store.push() }
                        Button("Force Push (with lease)") { store.push(force: true) }
                        Button("Force Push (--force)") { store.push(force: true, skipLease: true) }
                    } label: {
                        Image(systemName: "chevron.down")
                    }
                    .menuIndicator(.hidden)
                    .help("Push options")
                }
                if store.showForcePushOverride {
                    Button {
                        if store.pushRejectedStaleLease {
                            store.push(force: true, skipLease: true)
                        } else {
                            store.push(force: true, skipConfirm: true)
                        }
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "exclamationmark.triangle.fill")
                            Text(store.pushRejectedStaleLease ? "Force Push (--force)" : "Force Push")
                                .fontWeight(.semibold)
                        }
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(store.pushRejectedStaleLease ? Palette.removed : Palette.modified)
                    .help(store.pushRejectedReason ?? "Push was rejected — click to force push (--force-with-lease)")
                    .transition(.scale(scale: 0.85).combined(with: .opacity))
                    .contextMenu {
                        Button("Force Push (with lease)") { store.push(force: true, skipConfirm: true) }
                        Button("Force Push (--force)") { store.push(force: true, skipLease: true) }
                        Divider()
                        Button("Pull Instead") { store.pull() }
                        Button("Dismiss") { store.clearPushRejected() }
                    }
                }
                Button { store.newBranch() } label: { Label("Branch", systemImage: "arrow.triangle.branch") }
                    .help("Create a branch at HEAD")
                HStack(spacing: 2) {
                    Button { store.quickStash() } label: {
                        Label("Stash", systemImage: "tray.and.arrow.down")
                    }
                    .help("Stash all changes")
                    Menu {
                        Button("Stash with message…") { store.stash() }
                        Button("Pop latest stash") { store.popLatest() }.disabled(store.refs?.stashes.isEmpty ?? true)
                    } label: {
                        Image(systemName: "chevron.down")
                    }
                    .menuIndicator(.hidden)
                    .help("Stash options")
                }
                .disabled(store.status?.isDirty != true && store.refs?.stashes.isEmpty != false)
                Button { store.popLatest() } label: { Label("Pop", systemImage: "tray.and.arrow.up") }
                    .help("Pop the latest stash")
                    .disabled(store.refs?.stashes.isEmpty ?? true)
                if let forge = store.forge, forge.provider != nil {
                    Button { store.showCreatePR = true } label: { Label(forge.noun, systemImage: "arrow.triangle.pull") }
                        .help(forge.authenticated == true ? "Create a \(forge.noun.lowercased()) for \(store.status?.branch ?? "this branch")" : "Sign in with \(forge.cli ?? "gh") auth login to create \(forge.noun.lowercased())s")
                        .disabled(forge.authenticated != true || store.status?.branch == nil)
                }
            }
            .fixedSize()

            HStack(spacing: 10) {
                Spacer(minLength: 0)
                if store.busy {
                    HStack(spacing: 6) {
                        ProgressView().controlSize(.small)
                        Text(store.busyLabel + "…").font(.callout).foregroundStyle(.secondary)
                    }
                }
                HStack(spacing: 8) {
                    Button { searchFocused = true } label: {
                        Label("Search commits", systemImage: "magnifyingglass")
                    }
                    .keyboardShortcut("f")
                    .help("Search commits (⌘F)")
                    TextField("Search commits, authors, SHAs", text: $store.search)
                        .textFieldStyle(.plain)
                        .frame(minWidth: 140, idealWidth: 230, maxWidth: 260)
                        .focused($searchFocused)
                        .onSubmit { store.runSearch() }
                        .onExitCommand { store.search = ""; searchFocused = false }
                    if !store.search.isEmpty {
                        Button { store.search = "" } label: {
                            Label("Clear search", systemImage: "xmark.circle.fill")
                        }
                    }
                }
                .labelStyle(.iconOnly)
                .buttonStyle(.plain)
                .padding(.horizontal, 6)
                settingsButton
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
        }
        .labelStyle(.titleAndIcon)
        .buttonStyle(.borderless)
        .tint(.primary)
        .controlSize(.small)
        .padding(.horizontal, 10)
        .frame(height: 40)
        .background(colors.surface)
        .overlay(alignment: .bottom) { Divider() }
        .opacity(fileViewOpen ? 0.45 : 1)
    }

    private var settingsButton: some View {
        SettingsLink { Label("Open Settings", systemImage: "gearshape") }
            .labelStyle(.iconOnly)
            .tint(.primary)
            .help("Open Settings (⌘,)")
    }
}

struct OperationBanner: View {
    let store: RepoStore
    let state: String

    var body: some View {
        let conflicts = store.status?.conflicted.count ?? 0
        HStack(spacing: 10) {
            Image(systemName: conflicts > 0 ? "exclamationmark.triangle.fill" : "arrow.triangle.merge")
            Text(conflicts > 0 ? "\(state.capitalized) in progress: \(conflicts) conflicted file(s)" : "\(state.capitalized) in progress: ready to continue")
                .font(.callout.weight(.semibold))
            Spacer()
            Button("Abort \(state)") { store.abortOp() }
            Button("Continue") { store.continueOp() }
                .buttonStyle(.borderedProminent)
                .disabled(conflicts > 0)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(conflicts > 0 ? Palette.removed.opacity(0.18) : Palette.modified.opacity(0.18))
    }
}

struct SearchBanner: View {
    let count: Int
    let clear: () -> Void

    var body: some View {
        HStack {
            Image(systemName: "magnifyingglass")
            Text("\(count) matching commit\(count == 1 ? "" : "s")").font(.callout)
            Spacer()
            Button("Clear Search", action: clear)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
        .background(Color.accentColor.opacity(0.12))
    }
}

struct GraphFilterBanner: View {
    let solo: Int
    let hidden: Int
    let clear: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "line.3.horizontal.decrease.circle")
            Text(summary).font(.callout)
            Spacer()
            Button("Show All Branches", action: clear)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
        .background(Palette.renamed.opacity(0.14))
    }

    private var summary: String {
        var parts: [String] = []
        if solo > 0 { parts.append("Soloing \(solo) branch\(solo == 1 ? "" : "es")") }
        if hidden > 0 { parts.append("Hiding \(hidden) branch\(hidden == 1 ? "" : "es")") }
        return parts.joined(separator: " · ")
    }
}

struct ToastView: View {
    let store: RepoStore

    var body: some View {
        if let t = store.toast {
            HStack(spacing: 8) {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Palette.added)
                Text(t).font(.callout).lineLimit(3)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 9)
            .background(.regularMaterial, in: Capsule())
            .shadow(radius: 8, y: 2)
            .padding(.bottom, 18)
            .transition(.move(edge: .bottom).combined(with: .opacity))
            .onTapGesture { store.toast = nil }
        }
    }
}

struct CenterView: View {
    let store: RepoStore

    var body: some View {
        switch store.center {
        case .graph: GraphView(store: store)
        case .reflog: ReflogView(store: store).id(store.reflogRef)
        case .diff: DiffView(store: store)
        case .blame(let f): BlameView(store: store, file: f)
        case .history(let f): HistoryView(store: store, file: f)
        case .merge(let f): MergeEditorView(store: store, file: f)
        }
    }
}

struct PromptSheet: View {
    @State var request: PromptRequest
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(request.title).font(.title2.bold())
            if let m = request.message { Text(m).foregroundStyle(.secondary).font(.callout) }
            Form {
                ForEach($request.fields) { $f in
                    TextField(f.label, text: $f.value, prompt: Text(f.placeholder))
                }
                ForEach($request.toggles) { $t in
                    Toggle(t.label, isOn: $t.value)
                }
            }
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button(request.confirm) {
                    request.action(request.fields.map { $0.value.trimmingCharacters(in: .whitespaces) }, request.toggles.map(\.value))
                    dismiss()
                }
                .keyboardShortcut(.defaultAction)
                .disabled(request.fields.first.map { $0.value.trimmingCharacters(in: .whitespaces).isEmpty } ?? false)
            }
        }
        .padding(24)
        .frame(width: 440)
    }
}
