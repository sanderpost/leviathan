import SwiftUI

private struct ReflogResult: Decodable {
    let entries: [ReflogEntry]
    let total: Int
}

private struct ReflogEntry: Decodable, Identifiable {
    let index: Int
    let target: String
    let previous: String?
    let message: String
    let actor: String
    let timestamp: TimeInterval
    let available: Bool
    let unreachable: Bool
    var id: Int { index }
    var date: Date { Date(timeIntervalSince1970: timestamp) }

    // Only the start of a HEAD rebase reliably points back to the original tip.
    var recovery: String? {
        if message.hasPrefix("reset:") { return "Recover Pre-Reset State…" }
        if message.hasPrefix("commit (amend):") { return "Recover Original Commit…" }
        if message.hasPrefix("rebase (start):") || message.hasPrefix("rebase (finish): refs/heads/") {
            return "Recover Pre-Rebase Tip…"
        }
        return nil
    }
}

struct ReflogView: View {
    let store: RepoStore
    @State private var result: ReflogResult?
    @State private var rewritten = Set<String>()
    @State private var failure: String?
    @State private var selection: Int?
    @State private var restore: ReflogEntry?

    private var ref: String { store.reflogRef ?? "HEAD" }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Button { store.center = .graph } label: { Label("Graph", systemImage: "chevron.left") }
                    .keyboardShortcut(.escape, modifiers: [])
                Text("Reflog").font(.headline)
                Picker("Reference", selection: Binding(get: { ref }, set: { store.openReflog($0) })) {
                    Text("HEAD").tag("HEAD")
                    ForEach(store.refs?.local ?? []) { branch in
                        Text(branch.name).tag(branch.fullName)
                    }
                }
                .labelsHidden()
                .frame(maxWidth: 220)
                Spacer()
                if let result { Text("\(result.total) entries").foregroundStyle(.secondary) }
            }
            .controlSize(.small)
            .padding(.horizontal, 12)
            .frame(height: 38)
            .background(.bar)
            Divider()
            if let failure {
                ContentUnavailableView("Couldn’t load reflog", systemImage: "exclamationmark.triangle", description: Text(failure))
            } else if let result {
                if result.entries.isEmpty {
                    ContentUnavailableView("No reflog entries", systemImage: "clock.arrow.circlepath",
                                           description: Text("No local updates recorded for \(ref)."))
                } else {
                    List(selection: $selection) {
                        ForEach(result.entries) { entry in
                            row(entry)
                                .tag(entry.index)
                                .contextMenu { actions(entry) }
                        }
                        if result.total > result.entries.count {
                            Button("Load More") {
                                store.reflogLimit += 500
                                store.reflogRevision += 1
                            }
                        }
                    }
                    .listStyle(.plain)
                    .onChange(of: selection) { _, index in
                        guard let index, result.entries.indices.contains(index) else { return }
                        let entry = result.entries[index]
                        if entry.available { store.selectCommit(entry.target) }
                        else { store.selection = nil }
                    }
                }
            } else {
                ProgressView("Loading reflog…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task(id: store.reflogRevision) {
            failure = nil
            do {
                let log: ReflogResult = try await Core.call("reflog", [
                    "path": store.path, "ref": ref, "limit": store.reflogLimit
                ])
                guard !Task.isCancelled else { return }
                if let selection, let old = result?.entries.first(where: { $0.index == selection }),
                   log.entries.first(where: { $0.index == selection })?.target != old.target {
                    self.selection = nil
                }
                rewritten = Set(log.entries.compactMap { entry in
                    guard let old = entry.previous else { return nil }
                    if entry.message.hasPrefix("commit (amend):") || entry.message.hasPrefix("rebase (finish): refs/heads/") {
                        return old
                    }
                    return nil
                })
                result = log
            } catch {
                if !Task.isCancelled { failure = error.localizedDescription }
            }
        }
        .sheet(item: $restore) { RestoreFilesView(store: store, entry: $0) }
    }

    private func row(_ entry: ReflogEntry) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(entry.message.isEmpty ? "Reference updated" : entry.message)
                    .lineLimit(1).truncationMode(.middle)
                Spacer()
                if entry.target == store.headID { Text("HEAD").font(.caption.bold()) }
                if rewritten.contains(entry.target) { Text("Rewritten").font(.caption) }
                if !entry.available {
                    Text("Unavailable").foregroundStyle(.secondary)
                } else if entry.unreachable {
                    Text("Unreachable").foregroundStyle(Palette.modified)
                        .help("No current ref reaches this commit. Create a branch to keep it.")
                }
                if entry.previous != nil, entry.recovery != nil {
                    Image(systemName: "arrow.uturn.backward.circle").help(entry.recovery ?? "")
                }
                Menu { actions(entry) } label: { Image(systemName: "ellipsis.circle") }
                    .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
            }
            HStack {
                Text("@{\(entry.index)}  \(entry.target.prefix(8))").monospaced()
                Text(entry.actor).lineLimit(1)
                Spacer()
                Text(entry.date.formatted(date: .abbreviated, time: .standard))
            }
            .font(.caption).foregroundStyle(.secondary)
        }
        .padding(.vertical, 4)
        .contentShape(Rectangle())
        .help(entry.message)
    }

    @ViewBuilder private func actions(_ entry: ReflogEntry) -> some View {
        let id = entry.target
        if entry.available {
            Button("Create Branch Here…") { store.newBranch(from: id, checkout: false) }
        }
        if let previous = entry.previous, let title = entry.recovery {
            Button(title) { store.newBranch(from: previous, checkout: false) }
        }
        if entry.message.hasPrefix("checkout: moving from "),
           let branch = store.refs?.local.first(where: {
               !$0.isHead && entry.message.hasPrefix("checkout: moving from \($0.name) to ")
           }) {
            Button("Switch Back to \(branch.name)") { store.checkout(branch) }
        }
        if entry.available {
            Divider()
            Button("Show in Graph") { store.jumpToCommit(id) }
                .disabled(!store.visibleRows.contains { $0.id == id })
            if let head = store.headID, head != id {
                Button("Compare with HEAD") { store.compare(from: id, to: head) }
            }
            if let previous = entry.previous {
                Button("Show Changes from Previous Entry") { store.compare(from: previous, to: id) }
            }
        }
        Button("Copy Commit SHA") { store.copy(id) }
        Button("Copy Reflog Reference") { store.copy("\(ref)@{\(entry.index)}") }
        if entry.available {
            Divider()
            Button("Create Tag Here…") { store.newTag(at: id) }
            Button("Check Out Commit (Detached HEAD)…") { store.checkoutCommit(id) }
            Button("Cherry-pick Commit") { store.cherryPick(id) }
            Button("Restore Files from Here…") { restore = entry }
            Divider()
            Menu("Reset Current Branch to Here") {
                Button("Soft — Keep Changes Staged") { store.reset(id, mode: "soft") }
                Button("Mixed — Unstage Changes") { store.reset(id, mode: "mixed") }
                Button("Hard — Discard Changes…", role: .destructive) { store.reset(id, mode: "hard") }
            }
        }
    }
}

private struct RestoreFilesView: View {
    let store: RepoStore
    let entry: ReflogEntry
    @Environment(\.dismiss) private var dismiss
    @State private var files: [String]?
    @State private var selected = Set<String>()
    @State private var failure: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Restore files from \(entry.target.prefix(8))").font(.headline)
            Text("Choose files that differ from HEAD. Only the working tree changes. Files with local changes cannot be restored.")
                .foregroundStyle(.secondary)
            if let failure {
                Text(failure)
            } else if let files {
                if files.isEmpty { Text("No files to restore.") }
                List(files, id: \.self) { path in
                    Toggle(path, isOn: Binding(get: { selected.contains(path) }, set: { on in
                        if on { selected.insert(path) } else { selected.remove(path) }
                    }))
                }
            } else { ProgressView() }
            Spacer()
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Restore Selected") {
                    store.act("reflog.restore", ["id": entry.target, "files": Array(selected)],
                              label: "Restore files", success: "Restored \(selected.count) files")
                    dismiss()
                }
                .disabled(selected.isEmpty || store.busy)
            }
        }
        .padding(20)
        .frame(width: 480, height: 380)
        .task {
            do { files = try await Core.call("reflog.files", ["path": store.path, "id": entry.target]) }
            catch { failure = error.localizedDescription }
        }
    }
}
