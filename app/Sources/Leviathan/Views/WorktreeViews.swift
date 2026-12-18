import AppKit
import SwiftUI

struct WorktreeSection: View {
    let store: RepoStore
    var filter: String = ""
    @Binding var isExpanded: Bool

    private func matches(_ w: WorktreeInfo) -> Bool {
        filter.isEmpty
            || w.name.localizedCaseInsensitiveContains(filter)
            || w.displayBranch.localizedCaseInsensitiveContains(filter)
            || w.path.localizedCaseInsensitiveContains(filter)
    }

    var body: some View {
        let items = store.worktrees.filter(matches)
        let hasPrunable = store.worktrees.contains(where: \.prunable)
        AccordionSection(
            title: "Worktrees",
            icon: "rectangle.stack",
            count: items.count,
            isExpanded: $isExpanded
        ) {
            HStack(spacing: 4) {
                if hasPrunable {
                    Button { store.pruneWorktrees() } label: { Image(systemName: "trash.slash").font(.system(size: 10)) }
                        .buttonStyle(.plain)
                        .foregroundStyle(.secondary)
                        .help("Prune stale worktrees")
                }
                Menu {
                    Button("New Worktree…") { store.openCreateWorktree() }
                    Button("Prune Stale Worktrees") { store.pruneWorktrees() }
                } label: { Image(systemName: "plus").font(.system(size: 10, weight: .semibold)) }
                    .menuStyle(.borderlessButton)
                    .menuIndicator(.hidden)
                    .fixedSize()
                    .help("Worktree actions")
            }
        } content: {
            ForEach(items) { wt in
                WorktreeRow(wt: wt, store: store)
            }
        }
    }
}

private struct WorktreeRow: View {
    let wt: WorktreeInfo
    let store: RepoStore

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: wt.isCurrent ? "checkmark.circle.fill" : (wt.isMain ? "house" : "rectangle.stack"))
                .foregroundStyle(wt.isCurrent ? Palette.added : wt.prunable ? Palette.removed : .secondary)
                .font(.system(size: 11))
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 4) {
                    Text(wt.displayBranch)
                        .fontWeight(wt.isCurrent ? .semibold : .regular)
                        .lineLimit(1)
                    if wt.isMain {
                        Text("main")
                            .font(.system(size: 9, weight: .semibold))
                            .padding(.horizontal, 4)
                            .padding(.vertical, 1)
                            .background(Capsule().fill(.quaternary))
                    }
                }
                Text(wt.path.replacingOccurrences(of: NSHomeDirectory(), with: "~"))
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.head)
            }
            Spacer(minLength: 4)
            if wt.locked {
                Image(systemName: "lock.fill")
                    .font(.system(size: 10))
                    .foregroundStyle(Palette.modified)
                    .help(wt.lockReason.map { "Locked: \($0)" } ?? "Locked")
            }
            if wt.prunable {
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 10))
                    .foregroundStyle(Palette.removed)
                    .help(wt.prunableReason.map { "Prunable: \($0)" } ?? "Worktree folder is missing (prunable)")
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 10)
        .padding(.vertical, 3)
        .background(wt.isCurrent ? Palette.added.opacity(0.18) : .clear)
        .contentShape(Rectangle())
        .rowHighlight()
        .onTapGesture(count: 2) {
            if !wt.isCurrent && !wt.prunable && !wt.bare {
                store.openWorktree(wt.path)
            }
        }
        .onTapGesture {
            if let head = wt.head { store.jumpToCommit(head) }
        }
        .help(tooltip)
        .contextMenu {
            if !wt.isCurrent && !wt.prunable && !wt.bare {
                Button("Open in New Tab") { store.openWorktree(wt.path) }
            }
            if let head = wt.head {
                Button("Show Commit in Graph") { store.jumpToCommit(head) }
            }
            if !wt.prunable {
                Button("Reveal in Finder") { NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: wt.path)]) }
            }
            Button("Copy Path") { store.copy(wt.path) }
            if !wt.isMain {
                Divider()
                if wt.locked {
                    Button("Unlock Worktree") { store.unlockWorktree(wt) }
                } else {
                    Button("Lock Worktree…") { store.lockWorktree(wt) }
                }
                if wt.prunable {
                    Button("Prune Stale Worktrees") { store.pruneWorktrees() }
                }
                Divider()
                Button("Remove Worktree…", role: .destructive) { store.removeWorktree(wt, deleteBranch: false) }
                if wt.branchShort != nil {
                    Button("Remove Worktree & Delete Branch…", role: .destructive) { store.removeWorktree(wt, deleteBranch: true) }
                }
            }
        }
    }

    private var tooltip: String {
        var lines = [wt.path]
        if wt.locked { lines.append(wt.lockReason.map { "Locked: \($0)" } ?? "Locked") }
        if wt.prunable { lines.append(wt.prunableReason.map { "Prunable: \($0)" } ?? "Prunable") }
        if !wt.isCurrent && !wt.prunable && !wt.bare { lines.append("Double-click to open in a tab.") }
        return lines.joined(separator: "\n")
    }
}

enum WorktreeCreateMode: String, CaseIterable, Identifiable {
    case newBranch = "New Branch"
    case existingBranch = "Existing Branch"
    case detached = "Detached HEAD"
    var id: String { rawValue }
}

struct CreateWorktreeSheet: View {
    let store: RepoStore
    let prefillRef: String?
    @Environment(\.dismiss) private var dismiss

    @State private var mode: WorktreeCreateMode = .newBranch
    @State private var newBranchName = ""
    @State private var baseRef = ""
    @State private var existingBranch = ""
    @State private var destination = ""
    @State private var destinationEdited = false
    @State private var openAfter = true
    @State private var noTrack = false

    private var mainRoot: String {
        store.worktrees.first(where: \.isMain)?.path ?? store.path
    }

    private var checkedOutFullNames: Set<String> {
        Set(store.worktrees.compactMap(\.branch))
    }

    private var availableLocalBranches: [BranchInfo] {
        (store.refs?.local ?? []).filter { !checkedOutFullNames.contains($0.fullName) }
    }

    private var availableRemoteBranches: [BranchInfo] {
        store.refs?.remote ?? []
    }

    private var allBaseRefs: [String] {
        let local = store.refs?.local.map(\.name) ?? []
        let remote = store.refs?.remote.map(\.name) ?? []
        let tags = store.refs?.tags.map(\.name) ?? []
        var out = local + remote + tags
        if let p = prefillRef, !p.isEmpty, !out.contains(p) { out.insert(p, at: 0) }
        return out
    }

    private var suggestedFolderSlug: String {
        let raw: String
        switch mode {
        case .newBranch:
            raw = newBranchName.trimmingCharacters(in: .whitespaces)
        case .existingBranch:
            raw = existingBranch
        case .detached:
            let b = baseRef.trimmingCharacters(in: .whitespaces)
            raw = b.isEmpty ? "detached" : String(b.prefix(10))
        }
        let cleaned = raw
            .replacingOccurrences(of: "/", with: "__")
            .replacingOccurrences(of: " ", with: "-")
            .trimmingCharacters(in: CharacterSet(charactersIn: "."))
        return cleaned.isEmpty ? "worktree" : cleaned
    }

    private var computedDestination: String {
        "\(mainRoot).worktrees/\(suggestedFolderSlug)"
    }

    private var canSubmit: Bool {
        let dest = destination.trimmingCharacters(in: .whitespaces)
        guard !dest.isEmpty else { return false }
        switch mode {
        case .newBranch:
            return !newBranchName.trimmingCharacters(in: .whitespaces).isEmpty
        case .existingBranch:
            return !existingBranch.isEmpty
        case .detached:
            return !baseRef.trimmingCharacters(in: .whitespaces).isEmpty
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Create Worktree").font(.title2.bold())
            Text("Check out another branch or commit in a separate working directory while keeping your current working tree untouched.")
                .font(.callout)
                .foregroundStyle(.secondary)

            Picker("Mode", selection: $mode) {
                ForEach(WorktreeCreateMode.allCases) { m in Text(m.rawValue).tag(m) }
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .onChange(of: mode) { _, _ in syncDestination() }

            Form {
                switch mode {
                case .newBranch:
                    TextField("New branch name", text: $newBranchName, prompt: Text("feature/my-worktree"))
                        .onChange(of: newBranchName) { _, _ in syncDestination() }
                    Picker("Starting from", selection: $baseRef) {
                        ForEach(allBaseRefs, id: \.self) { Text($0).tag($0) }
                    }
                    Toggle("Do not set upstream tracking (--no-track)", isOn: $noTrack)
                case .existingBranch:
                    if availableLocalBranches.isEmpty && availableRemoteBranches.isEmpty {
                        Text("No branches are available to check out in a new worktree (all local branches are already checked out).")
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    } else {
                        Picker("Branch", selection: $existingBranch) {
                            if !availableLocalBranches.isEmpty {
                                Section("Local (not checked out)") {
                                    ForEach(availableLocalBranches) { b in Text(b.name).tag(b.name) }
                                }
                            }
                            if !availableRemoteBranches.isEmpty {
                                Section("Remote") {
                                    ForEach(availableRemoteBranches) { b in Text(b.name).tag(b.name) }
                                }
                            }
                        }
                        .onChange(of: existingBranch) { _, _ in syncDestination() }
                    }
                case .detached:
                    TextField("Commit or ref", text: $baseRef, prompt: Text("HEAD or commit SHA"))
                        .onChange(of: baseRef) { _, _ in syncDestination() }
                }

                HStack {
                    TextField("Location", text: $destination)
                        .onChange(of: destination) { _, new in
                            if new != computedDestination { destinationEdited = true }
                        }
                    Button("Choose…") {
                        let p = NSOpenPanel()
                        p.canChooseDirectories = true
                        p.canChooseFiles = false
                        p.canCreateDirectories = true
                        if p.runModal() == .OK, let u = p.url {
                            destination = u.appendingPathComponent(suggestedFolderSlug).path
                            destinationEdited = true
                        }
                    }
                }

                Toggle("Open in new tab after creating", isOn: $openAfter)
            }

            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Create Worktree") { submit() }
                    .keyboardShortcut(.defaultAction)
                    .buttonStyle(.borderedProminent)
                    .disabled(!canSubmit)
            }
        }
        .padding(24)
        .frame(width: 540)
        .onAppear { initializeForm() }
    }

    private func initializeForm() {
        if let pre = prefillRef, !pre.isEmpty {
            if let local = availableLocalBranches.first(where: { $0.name == pre }) {
                mode = .existingBranch
                existingBranch = local.name
                baseRef = local.name
            } else if let remote = availableRemoteBranches.first(where: { $0.name == pre }) {
                mode = .existingBranch
                existingBranch = remote.name
                baseRef = remote.name
            } else {
                mode = .newBranch
                baseRef = pre
            }
        } else {
            baseRef = store.status?.branch ?? store.headID ?? allBaseRefs.first ?? "HEAD"
            existingBranch = availableLocalBranches.first?.name ?? availableRemoteBranches.first?.name ?? ""
        }
        destination = computedDestination
    }

    private func syncDestination() {
        if !destinationEdited {
            destination = computedDestination
        }
    }

    private func submit() {
        let dest = destination.trimmingCharacters(in: .whitespaces)
        switch mode {
        case .newBranch:
            store.createWorktree(
                dest: dest,
                target: baseRef.isEmpty ? nil : baseRef,
                newBranch: newBranchName.trimmingCharacters(in: .whitespaces),
                detach: false,
                noTrack: noTrack,
                openAfter: openAfter
            )
        case .existingBranch:
            store.createWorktree(
                dest: dest,
                target: existingBranch,
                newBranch: nil,
                detach: false,
                noTrack: false,
                openAfter: openAfter
            )
        case .detached:
            store.createWorktree(
                dest: dest,
                target: baseRef.trimmingCharacters(in: .whitespaces),
                newBranch: nil,
                detach: true,
                noTrack: false,
                openAfter: openAfter
            )
        }
        dismiss()
    }
}
