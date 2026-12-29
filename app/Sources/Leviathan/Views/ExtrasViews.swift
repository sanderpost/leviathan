import SwiftUI

// MARK: - Pull requests

struct PullRequestSection: View {
    let store: RepoStore
    let forge: ForgeStatus
    @AppStorage("sidebarExpanded.pullRequests") private var expanded = false

    var body: some View {
        AccordionSection(
            title: forge.noun + "s",
            icon: "arrow.triangle.pull",
            count: store.prs.count,
            isExpanded: $expanded
        ) {
            HStack(spacing: 4) {
                if store.prLoading { ProgressView().controlSize(.mini) }
                Button { Task { await store.loadPRs() } } label: { Image(systemName: "arrow.clockwise").font(.system(size: 10)) }
                    .buttonStyle(.plain)
                    .foregroundStyle(.secondary)
                    .help("Refresh")
                Button { store.showCreatePR = true } label: { Image(systemName: "plus").font(.system(size: 10, weight: .semibold)) }
                    .buttonStyle(.plain)
                    .foregroundStyle(.secondary)
                    .help("Create \(forge.noun)")
                    .disabled(forge.authenticated != true)
            }
        } content: {
            if forge.installed != true {
                Hint(text: "Install the \(forge.name) CLI to see \(forge.noun.lowercased())s:", code: "brew install \(forge.cli ?? "gh")")
                    .padding(.horizontal, 14)
                    .padding(.vertical, 4)
            } else if forge.authenticated != true {
                VStack(alignment: .leading, spacing: 6) {
                    Hint(text: "Sign in to \(forge.name) from Terminal:", code: "\(forge.cli ?? "gh") auth login")
                    Button("Check Again") { Task { await store.loadForge() } }.controlSize(.small)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 4)
            } else if let err = store.prError {
                Text(err).font(.caption).foregroundStyle(Palette.removed).lineLimit(4)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 4)
            } else if store.prs.isEmpty {
                Text(store.prLoading ? "Loading…" : "No open \(forge.noun.lowercased())s")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 4)
            } else {
                ForEach(store.prs) { pr in
                    PullRequestRow(store: store, pr: pr)
                        .padding(.leading, 14)
                        .padding(.trailing, 10)
                        .padding(.vertical, 3)
                        .rowHighlight()
                }
            }
        }
    }
}

private struct Hint: View {
    let text: String
    let code: String

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(text).font(.caption).foregroundStyle(.secondary)
            Text(code).font(.system(.caption, design: .monospaced)).textSelection(.enabled)
                .padding(4).background(RoundedRectangle(cornerRadius: 4).fill(.quaternary))
        }
    }
}

struct PullRequestRow: View {
    let store: RepoStore
    let pr: PullRequest

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 4) {
                Text(verbatim: "#\(pr.number)").font(.system(.caption, design: .monospaced)).foregroundStyle(.secondary)
                if pr.draft { Text("DRAFT").font(.system(size: 8, weight: .bold)).padding(.horizontal, 3).background(Capsule().fill(.quaternary)) }
                reviewIcon
                Text(pr.title).lineLimit(1)
            }
            Text(verbatim: "\(pr.cross == true ? "\(pr.author ?? "fork"):" : "")\(pr.head) → \(pr.base)\(pr.author.map { " · \($0)" } ?? "")").font(.caption2).foregroundStyle(.secondary).lineLimit(1)
        }
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { store.checkoutPR(pr) }
        .onTapGesture {
            if let b = store.refs?.local.first(where: { $0.name == pr.head }) ?? store.refs?.remote.first(where: { $0.name.hasSuffix("/" + pr.head) }) {
                store.jumpToCommit(b.target)
            }
        }
        .help("\(pr.title)\nDouble-click to check out")
        .contextMenu {
            Button("Check Out") { store.checkoutPR(pr) }
            Button("Open in Browser") { store.openURL(pr.url) }
            Button("Copy URL") { store.copy(pr.url) }
        }
    }

    @ViewBuilder private var reviewIcon: some View {
        switch pr.review {
        case "APPROVED": Image(systemName: "checkmark.seal.fill").foregroundStyle(Palette.added).help("Approved")
        case "CHANGES_REQUESTED": Image(systemName: "exclamationmark.bubble.fill").foregroundStyle(Palette.removed).help("Changes requested")
        case "REVIEW_REQUIRED": Image(systemName: "eye").foregroundStyle(.secondary).help("Review required")
        default: EmptyView()
        }
    }
}

struct CreatePRSheet: View {
    let store: RepoStore
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var bodyText = ""
    @State private var base = ""
    @State private var draft = false
    @State private var working = false

    private var noun: String { store.forge?.noun ?? "Pull Request" }
    private var branch: String { store.status?.branch ?? "" }
    private var bases: [String] {
        let local = store.refs?.local.map(\.name) ?? []
        let remote = store.refs?.remote.compactMap { b in b.remote.map { String(b.name.dropFirst($0.count + 1)) } } ?? []
        return Array(Set(local + remote)).filter { $0 != branch }.sorted()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Create \(noun)").font(.title2.bold())
            if branch.isEmpty {
                Text("Check out a branch first.").foregroundStyle(Palette.removed)
            } else {
                Text("From **\(branch)**\(store.status?.upstream == nil ? " (will be pushed first)" : (store.status?.ahead ?? 0) > 0 ? " (\(store.status?.ahead ?? 0) unpushed commits will be pushed)" : "")")
                    .font(.callout).foregroundStyle(.secondary)
            }
            Form {
                Picker("Into", selection: $base) {
                    ForEach(bases.contains(base) || base.isEmpty ? bases : [base] + bases, id: \.self) { Text($0).tag($0) }
                }
                TextField("Title", text: $title)
                Toggle("Create as draft", isOn: $draft)
            }
            Text("Description").font(.callout.weight(.medium))
            TextEditor(text: $bodyText)
                .font(.system(size: 12))
                .frame(height: 140)
                .scrollContentBackground(.hidden)
                .padding(4)
                .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: .textBackgroundColor)))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(.quaternary))
            HStack {
                if working { ProgressView().controlSize(.small); Text(store.busyLabel + "…").foregroundStyle(.secondary).font(.callout) }
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Create \(noun)") {
                    working = true
                    Task {
                        let ok = await store.createPR(title: title, body: bodyText, base: base, draft: draft)
                        working = false
                        if ok { dismiss() }
                    }
                }
                .keyboardShortcut(.defaultAction)
                .buttonStyle(.borderedProminent)
                .disabled(working || branch.isEmpty || title.trimmingCharacters(in: .whitespaces).isEmpty || base.isEmpty)
            }
        }
        .padding(24)
        .frame(width: 560)
        .task {
            base = await store.defaultBase()
            if title.isEmpty {
                title = store.headRow?.summary ?? branch
                if let id = store.headID, let d = try? await Core.call({ [path = store.path] in try readCommitDetail(path: path, id: id) }) { bodyText = d.body }
            }
        }
    }
}

// MARK: - Submodules

struct SubmoduleSection: View {
    let store: RepoStore
    @AppStorage("sidebarExpanded.submodules") private var expanded = false

    var body: some View {
        AccordionSection(
            title: "Submodules",
            icon: "shippingbox",
            count: store.submodules.count,
            isExpanded: $expanded
        ) {
            Menu {
                Button("Update All (init + recursive)") { store.updateSubmodule(nil) }
                Button("Sync URLs") { store.syncSubmodules() }
                Divider()
                Button("Add Submodule…") { store.addSubmodule() }
            } label: { Image(systemName: "ellipsis.circle").font(.system(size: 10)) }
                .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
        } content: {
            ForEach(store.submodules) { s in
                HStack(spacing: 6) {
                    Image(systemName: icon(s.state)).foregroundStyle(color(s.state)).font(.system(size: 11)).frame(width: 14)
                    Text(s.path).font(.system(size: 12)).lineLimit(1)
                    Spacer()
                    if let h = s.workdirId ?? s.headId { Text(String(h.prefix(7))).font(.system(size: 10, design: .monospaced)).foregroundStyle(.secondary) }
                }
                .padding(.leading, 14)
                .padding(.trailing, 10)
                .frame(height: 22)
                .contentShape(Rectangle())
                .rowHighlight()
                .onTapGesture(count: 2) { store.openSubmodule(s) }
                .help(help(s))
                .contextMenu {
                    Button("Open in New Tab") { store.openSubmodule(s) }.disabled(s.state == "uninitialized")
                    Button(s.state == "uninitialized" ? "Initialize & Update" : "Update") { store.updateSubmodule(s) }
                    if let u = s.url { Button("Copy URL") { store.copy(u) } }
                    Button("Reveal in Finder") { store.reveal(s.path) }
                }
            }
        }
    }

    private func icon(_ s: String) -> String {
        switch s {
        case "uninitialized": "circle.dashed"
        case "moved": "arrow.triangle.2.circlepath"
        case "dirty": "pencil.circle.fill"
        default: "checkmark.circle.fill"
        }
    }

    private func color(_ s: String) -> Color {
        switch s {
        case "uninitialized": .secondary
        case "moved": Palette.renamed
        case "dirty": Palette.modified
        default: Palette.added
        }
    }

    private func help(_ s: Submodule) -> String {
        let state = switch s.state {
        case "uninitialized": "Not initialized. Use Update."
        case "moved": "Checked-out commit differs from the one recorded in this repo."
        case "dirty": "Has uncommitted changes."
        default: "Up to date."
        }
        return "\(s.url ?? "")\n\(state)\nDouble-click to open."
    }
}

// MARK: - Git LFS

struct LFSSection: View {
    let store: RepoStore
    let info: LfsInfo
    @AppStorage("sidebarExpanded.lfs") private var expanded = false

    var body: some View {
        AccordionSection(
            title: "Git LFS",
            icon: "externaldrive.badge.icloud",
            count: info.files.count,
            isExpanded: $expanded
        ) {
            if info.installed {
                Menu {
                    Button("Track Pattern…") { store.lfsTrack() }
                    Divider()
                    Button("Pull LFS Objects") { store.act(.lfsPull, label: "LFS pull") }
                    Button("Fetch LFS Objects") { store.act(.lfsFetch, label: "LFS fetch") }
                    Button("Prune Old Objects") { store.act(.lfsPrune, label: "LFS prune") }
                    Divider()
                    Button("Install LFS Hooks in This Repo") { store.act(.lfsInstall, label: "Install LFS hooks") }
                } label: { Image(systemName: "ellipsis.circle").font(.system(size: 10)) }
                    .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
            }
        } content: {
            if !info.installed {
                Hint(text: "This repo uses Git LFS but it isn't installed:", code: "brew install git-lfs")
                    .padding(.horizontal, 14)
                    .padding(.vertical, 4)
            }
            ForEach(info.patterns, id: \.self) { p in
                HStack(spacing: 6) {
                    Image(systemName: "doc.badge.arrow.up").font(.system(size: 10.5)).foregroundStyle(.secondary).frame(width: 14)
                    Text(p).font(.system(size: 12)).lineLimit(1)
                    Spacer()
                }
                .padding(.leading, 14)
                .padding(.trailing, 10)
                .frame(height: 22)
                .rowHighlight()
                .contextMenu { Button("Stop Tracking") { store.lfsUntrack(p) }.disabled(!info.installed) }
            }
            if info.installed {
                let missing = info.files.filter { !$0.downloaded }.count
                HStack {
                    Text("\(info.files.count) LFS file\(info.files.count == 1 ? "" : "s")" + (missing > 0 ? " · \(missing) not downloaded" : ""))
                        .font(.caption).foregroundStyle(missing > 0 ? Palette.modified : .secondary)
                    Spacer()
                    if missing > 0 { Button("Pull") { store.act(.lfsPull, label: "LFS pull") }.controlSize(.mini) }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 4)
            }
        }
    }
}

// MARK: - Settings

struct SettingsView: View {
    @AppStorage("autoFetchInterval") private var autoFetchInterval = 1
    @AppStorage("autoPrune") private var autoPrune = true
    @AppStorage("autoUpdateSubmodules") private var autoUpdateSubmodules = true
    @AppStorage("defaultBranchName") private var defaultBranchName = ""
    @AppStorage("deleteOrigAfterMerge") private var deleteOrigAfterMerge = false
    @AppStorage("showAllCommitsInGraph") private var showAllCommitsInGraph = false
    @AppStorage("initialCommitsInGraph") private var initialCommitsInGraph = 2000
    @AppStorage("lazyLoadCommitsInGraph") private var lazyLoadCommitsInGraph = true
    @AppStorage("rememberTabs") private var rememberTabs = true

    @AppStorage("appTheme") private var themeRaw = AppTheme.system.rawValue
    @AppStorage("appAccent") private var accent = AppAccent.lavender
    @Environment(\.colorScheme) private var scheme
    @AppStorage("avatarsEnabled") private var avatars = true
    @AppStorage("syntaxHighlighting") private var highlighting = true

    private func notifyChanged() {
        NotificationCenter.default.post(name: Prefs.settingsChangedNotification, object: nil)
    }

    var body: some View {
        Form {
            Section("General") {
                VStack(alignment: .leading, spacing: 4) {
                    HStack {
                        Text("Auto-Fetch Interval")
                        Spacer()
                        TextField("", value: $autoFetchInterval, format: .number)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: 72)
                            .multilineTextAlignment(.trailing)
                            .onChange(of: autoFetchInterval) { _, val in
                                let clamped = min(max(val, 0), 60)
                                if clamped != val { autoFetchInterval = clamped }
                                notifyChanged()
                            }
                        Text("min").foregroundStyle(.secondary)
                    }
                    Text("In minutes, between 0 and 60 (0 disables auto-fetch). Fetches all remotes; LFS objects are not automatically fetched.")
                        .font(.caption).foregroundStyle(.secondary)
                }

                Toggle("Auto-Prune", isOn: $autoPrune)
                    .help("Pass --prune when fetching to remove deleted remote-tracking branches")

                Toggle("Keep submodules up to date", isOn: $autoUpdateSubmodules)
                Text("Automatically update all submodules after performing a Git action.")
                    .font(.caption).foregroundStyle(.secondary)

                VStack(alignment: .leading, spacing: 4) {
                    TextField("Default Branch Name", text: $defaultBranchName, prompt: Text("main"))
                    Text("Sets the default branch name when initializing new repositories.")
                        .font(.caption).foregroundStyle(.secondary)
                }

                Toggle("Delete \".orig\" files after merging", isOn: $deleteOrigAfterMerge)

                VStack(alignment: .leading, spacing: 4) {
                    Toggle("Show All Commits in Graph", isOn: $showAllCommitsInGraph)
                        .onChange(of: showAllCommitsInGraph) { _, _ in notifyChanged() }
                    Text("Enabling this option may adversely affect performance on large repositories.")
                        .font(.caption).foregroundStyle(.secondary)
                }

                VStack(alignment: .leading, spacing: 4) {
                    HStack {
                        Text("Initial Commits in Graph")
                        Spacer()
                        TextField("", value: $initialCommitsInGraph, format: .number)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: 88)
                            .multilineTextAlignment(.trailing)
                            .onSubmit {
                                if initialCommitsInGraph < 500 { initialCommitsInGraph = 500 }
                                notifyChanged()
                            }
                            .onChange(of: initialCommitsInGraph) { _, val in
                                if val >= 500 { notifyChanged() }
                            }
                    }
                    Text("Minimum 500. If commit lazy loading is enabled, additional commits are loaded when you reach the earliest commit in the Graph.")
                        .font(.caption).foregroundStyle(.secondary)
                }
                .disabled(showAllCommitsInGraph)

                Toggle("Lazy Load Commits in Graph", isOn: $lazyLoadCommitsInGraph)
                    .disabled(showAllCommitsInGraph)

                Toggle("Remember tabs", isOn: $rememberTabs)
                    .onChange(of: rememberTabs) { _, enabled in
                        if !enabled {
                            UserDefaults.standard.removeObject(forKey: "openRepoTabs")
                            UserDefaults.standard.removeObject(forKey: "activeRepoTabIndex")
                        }
                    }
            }

            Section("Appearance") {
                Picker("Theme", selection: $themeRaw) {
                    ForEach(AppTheme.allCases) { theme in
                        Text(theme.title).tag(theme.rawValue)
                    }
                }
                .onChange(of: themeRaw) { _, raw in
                    (AppTheme(rawValue: raw) ?? .system).apply()
                    notifyChanged()
                }
                LabeledContent("Accent color") {
                    Text(accent.rawValue.capitalized).foregroundStyle(.secondary)
                    HStack(spacing: 8) {
                        ForEach(AppAccent.allCases, id: \.self) { option in
                            Button { accent = option } label: {
                                Circle().fill(option.color(for: scheme))
                                    .frame(width: 20, height: 20)
                                    .overlay {
                                        if accent == option {
                                            Image(systemName: "checkmark").font(.caption.bold())
                                                .foregroundStyle(scheme == .dark ? Color.black : Color.white)
                                        }
                                    }
                            }
                            .buttonStyle(.plain)
                            .help(option.rawValue.capitalized)
                            .accessibilityLabel(option.rawValue.capitalized)
                            .accessibilityAddTraits(accent == option ? .isSelected : [])
                        }
                    }
                }
                Toggle("Show author avatars", isOn: $avatars)
                    .onChange(of: avatars) { _, _ in AvatarStore.shared.reset() }
                Text("Avatars come from GitHub (for GitHub no-reply emails) or Gravatar, which receives an MD5 hash of each author's email. Images are cached on this Mac.")
                    .font(.caption).foregroundStyle(.secondary)
                Toggle("Syntax highlighting in diffs and blame", isOn: $highlighting)
            }

            Section("Integrations") {
                Text("Pull requests use the GitHub CLI (gh) or GitLab CLI (glab) and their existing login. Leviathan never stores tokens.")
                    .font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .frame(width: 520, height: 600)
    }
}
