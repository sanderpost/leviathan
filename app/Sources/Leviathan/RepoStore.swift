import AppKit
import Foundation
import Observation
import SwiftUI

enum Selection: Hashable { case wip, commit(String), compare(from: String, to: String) }

enum DiffLayout: String {
    case hunk, inline, split

    static var preferred: Self {
        if let raw = UserDefaults.standard.string(forKey: "diffLayout"), let layout = Self(rawValue: raw) {
            return layout
        }
        return UserDefaults.standard.object(forKey: "diffSplit") as? Bool == false ? .hunk : .split
    }
}

enum DiffSource: Hashable {
    case commit(id: String, file: String)
    case compare(from: String, to: String, file: String)
    case unstaged(String)
    case staged(String)

    var file: String {
        switch self {
        case .commit(_, let f), .compare(_, _, let f), .unstaged(let f), .staged(let f): return f
        }
    }
}

struct DropBranchRequest: Identifiable {
    let id = UUID()
    let source: String
    let target: String
}

enum CenterMode: Hashable { case graph, reflog, diff, blame(String), history(String), merge(String) }

struct PromptField: Identifiable {
    let id = UUID()
    let label: String
    var value: String = ""
    var placeholder: String = ""
}

struct PromptToggle: Identifiable {
    let id = UUID()
    let label: String
    var value: Bool
}

struct PromptRequest: Identifiable {
    let id = UUID()
    let title: String
    var message: String? = nil
    var fields: [PromptField] = []
    var toggles: [PromptToggle] = []
    let confirm: String
    let action: (_ fields: [String], _ toggles: [Bool]) -> Void
}

struct ConfirmRequest: Identifiable {
    let id = UUID()
    let title: String
    let message: String
    let confirm: String
    let action: () -> Void
}

struct RebaseRequest: Identifiable {
    let id = UUID()
    /// nil = rebase from the root commit.
    let base: String?
    let label: String
}

/// One core call, used for undo/redo steps.
struct Step {
    let method: String
    let params: [String: Any]
    init(_ method: String, _ params: [String: Any] = [:]) {
        self.method = method
        self.params = params
    }
}

struct UndoEntry {
    let label: String
    let undo: [Step]
    let redo: Step
    let rebuild: (OpOutput) -> [Step]?
}

@MainActor @Observable
final class RepoStore {
    let path: String
    let name: String

    var rows: [GraphRow] = []
    var maxWidth = 1
    var hasMore = false
    var limit = Prefs.initialCommitsInGraph
    var status: StatusInfo?
    var refs: RefsInfo?
    var worktrees: [WorktreeInfo] = []
    var isLinkedWorktree = false
    var commonGitDir: String?
    var submodules: [Submodule] = []
    var lfs: LFSInfo?
    var forge: ForgeStatus?
    var prs: [PullRequest] = []
    var prError: String?
    var prLoading = false

    var selection: Selection?
    var detail: CommitDetail?
    var compareResult: CompareResult?
    var center: CenterMode = .graph {
        didSet { if center == .graph { reflogRef = nil } }
    }
    var reflogRef: String?
    var reflogRevision = 0
    var reflogLimit = 500
    var diff: FileDiff?
    private(set) var diffLayout = DiffLayout.preferred
    private var diffRequest = 0
    var diffSource: DiffSource?
    /// Diff to return to from Blame or History. History previews replace `diffSource`.
    var viewerDiff: DiffSource?
    var blame: BlameResult?
    var history: [HistoryEntry] = []
    var historySelection: String?
    var scrollTarget: String?
    var ignoreWhitespace = false

    var search = ""
    var searchIDs: Set<String>?
    var soloRefs: Set<String> = []
    var hiddenRefs: Set<String> = []
    var pinnedRef: String? = nil
    var hasGraphFilter: Bool { !soloRefs.isEmpty || !hiddenRefs.isEmpty }

    var commitSummary = ""
    var commitBody = ""
    var amend = false
    var commitNoVerify = false
    /// nil = use git config `commit.gpgSign`; true = force `-S`; false = `--no-gpg-sign`.
    var commitSign: Bool? = nil

    var busy = false
    var busyLabel = ""
    var toast: String?
    var errorMessage: String?
    var prompt: PromptRequest?
    var confirm: ConfirmRequest?
    var pushRejectedBranch: String?
    var pushRejectedReason: String?
    var pushRejectedStaleLease = false
    var showForcePushOverride: Bool { pushRejectedBranch != nil && pushRejectedBranch == status?.branch }
    var rebaseRequest: RebaseRequest?
    var dropBranch: DropBranchRequest?
    var showCreatePR = false
    var showCreateWorktree = false
    var createWorktreePrefillRef: String?
    var focusCommitTrigger = 0
    var focusSidebarFilterTrigger = 0

    var undoStack: [UndoEntry] = []
    var redoStack: [UndoEntry] = []

    /// Set by the window so the store can open other repositories (submodules/worktrees) in a tab.
    @ObservationIgnored var openInNewTab: ((String) -> Void)?
    @ObservationIgnored private var watcher: FSWatcher?
    @ObservationIgnored private var refreshTask: Task<Void, Never>?
    @ObservationIgnored private var toastTask: Task<Void, Never>?
    @ObservationIgnored private var amendTask: Task<Void, Never>?
    @ObservationIgnored private var autoFetchTask: Task<Void, Never>?
    @ObservationIgnored private var settingsObserver: NSObjectProtocol?
    @ObservationIgnored private var preAmendSummary: String?
    @ObservationIgnored private var preAmendBody: String?
    @ObservationIgnored private var refreshing = false
    @ObservationIgnored private var loadingMore = false

    private static let submoduleTriggerMethods: Set<String> = [
        "checkout", "pull", "merge", "rebase", "rebase.interactive",
        "reset", "op.continue", "op.abort", "cherry_pick", "revert",
        "stash.pop", "stash.apply",
    ]

    init(path: String, name: String) {
        self.path = path
        self.name = name
    }

    func start(info: RepoInfo) {
        isLinkedWorktree = info.isWorktree ?? false
        commonGitDir = info.commonGitDir
        var watchPaths = [info.path]
        if isLinkedWorktree, let common = info.commonGitDir, !watchPaths.contains(common) {
            watchPaths.append(common)
        }
        watcher = FSWatcher(paths: watchPaths) { [weak self] in self?.scheduleRefresh() }
        settingsObserver = NotificationCenter.default.addObserver(
            forName: Prefs.settingsChangedNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.applySettingsChange() }
        }
        restartAutoFetchTimer()
        Task { await loadForge() }
    }

    deinit {
        autoFetchTask?.cancel()
        if let settingsObserver { NotificationCenter.default.removeObserver(settingsObserver) }
    }

    private func applySettingsChange() {
        restartAutoFetchTimer()
        let desired = Prefs.initialCommitsInGraph
        if limit < desired { limit = desired }
        Task { await refresh() }
    }

    private func restartAutoFetchTimer() {
        autoFetchTask?.cancel()
        let minutes = Prefs.autoFetchInterval
        guard minutes > 0 else { return }
        autoFetchTask = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(minutes * 60))
                guard let self, !Task.isCancelled else { return }
                guard !self.busy, !(self.refs?.remotes.isEmpty ?? true) else { continue }
                let _: OpOutput? = try? await Core.call("fetch", self.p(["prune": Prefs.autoPrune]))
                guard !Task.isCancelled else { return }
                await self.refresh()
            }
        }
    }

    private func p(_ extra: [String: Any] = [:]) -> [String: Any] {
        var d = extra
        d["path"] = path
        return d
    }

    var headRow: GraphRow? { rows.first { $0.id == status?.headId } }
    var headID: String? { status?.headId }
    /// Where HEAD points: the branch name, or the commit when detached.
    var headRef: String? { status?.branch ?? status?.headId }

    // MARK: Loading

    func refresh() async {
        if refreshing { return }
        refreshing = true
        defer { refreshing = false }
        do {
            let effectiveLimit = Prefs.showAllCommitsInGraph ? 0 : limit
            var graphParams: [String: Any] = ["limit": effectiveLimit]
            if !soloRefs.isEmpty { graphParams["include_refs"] = Array(soloRefs) }
            if !hiddenRefs.isEmpty { graphParams["exclude_refs"] = Array(hiddenRefs) }
            if let pinned = pinnedRef { graphParams["pin_ref"] = pinned }
            let gParams = p(graphParams)
            async let g = Core.call("graph", gParams, as: GraphResult.self)
            async let s = Core.call("status", p(), as: StatusInfo.self)
            async let r = Core.call("refs", p(), as: RefsInfo.self)
            async let w = Core.call("worktree.list", p(), as: WorktreeList.self)
            let (graph, st, rf) = try await (g, s, r)
            if let wl = try? await w {
                worktrees = wl.worktrees
                isLinkedWorktree = wl.isLinked
                commonGitDir = wl.commonGitDir
            }
            rows = graph.rows
            maxWidth = graph.maxWidth
            hasMore = graph.hasMore
            status = st
            refs = rf
            if reflogRef != nil { reflogRevision += 1 }
            if let rejected = pushRejectedBranch, st.branch != rejected {
                clearPushRejected()
            }
            if st.state != "clean", commitSummary.isEmpty, let msg = st.preparedMessage {
                let lines = msg.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false)
                commitSummary = String(lines.first ?? "")
                commitBody = lines.count > 1 ? lines[1].split(separator: "\n").filter { !$0.hasPrefix("#") }.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines) : ""
            }
            if selection == nil { selection = st.isDirty ? .wip : rows.first.map { .commit($0.id) } }
            // A selected commit that left history (undo, rebase, reset) falls back to HEAD.
            if reflogRef == nil, case .commit(let id) = selection, !rows.contains(where: { $0.id == id }), refs?.stashes.contains(where: { $0.target == id }) != true {
                selection = (st.headId ?? rows.first?.id).map { .commit($0) }
            }
            if case .commit(let id) = selection, detail?.id != id { await loadDetail(id) }
            if center == .diff, let src = diffSource {
                switch src {
                case .staged, .unstaged:
                    let file = src.file
                    let staged = st.staged.contains { $0.path == file }
                    let unstaged = st.unstaged.contains { $0.path == file }
                    // Follow a file that moved sides, but keep the chosen side for partial staging.
                    let next = staged == unstaged ? src : (staged ? .staged(file) : .unstaged(file))
                    if next != src {
                        diff = nil
                        diffSource = next
                        viewerDiff = next
                    }
                    await loadDiff(next)
                case .commit, .compare: break
                }
            }
            if case .merge(let f) = center, !st.conflicted.contains(where: { $0.path == f }) { center = .graph }
        } catch {
            errorMessage = error.localizedDescription
        }
        if let s: SubmoduleList = try? await Core.call("submodules", p()) { submodules = s.submodules }
        if let l: LFSInfo = try? await Core.call("lfs.info", p()) { lfs = l }
    }

    func scheduleRefresh() {
        refreshTask?.cancel()
        refreshTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(600))
            guard let self, !Task.isCancelled, !self.busy else { return }
            await self.refresh()
        }
    }

    func loadMore() {
        guard !loadingMore, hasMore, !Prefs.showAllCommitsInGraph else { return }
        loadingMore = true
        limit += Prefs.initialCommitsInGraph
        Task {
            defer { loadingMore = false }
            await refresh()
        }
    }

    func loadDetail(_ id: String) async {
        do {
            let result: CommitDetail = try await Core.call("commit.detail", p(["id": id]))
            if selection == .commit(id) { detail = result }
        } catch { errorMessage = error.localizedDescription }
    }

    func setDiffLayout(_ layout: DiffLayout) {
        let previous = diffLayout
        diffLayout = layout
        guard (previous == .hunk) != (layout == .hunk) else { return }
        reloadDiff()
    }

    private func reloadDiff() {
        diffRequest += 1
        diff = nil
        if let src = diffSource { Task { await loadDiff(src) } }
    }

    func loadDiff(_ src: DiffSource) async {
        guard src == diffSource else { return }
        diffRequest += 1
        let request = diffRequest
        var args = p(["file": src.file, "highlight": Prefs.highlight, "ignore_whitespace": ignoreWhitespace, "full_file": diffLayout != .hunk])
        let method: String
        switch src {
        case .commit(let id, _):
            method = "diff.commit"
            args["id"] = id
        case .compare(let from, let to, _):
            method = "diff.compare"
            args["from"] = from
            args["to"] = to
        case .unstaged, .staged:
            method = "diff.workdir"
            args["staged"] = src == .staged(src.file)
        }
        do {
            let result: FileDiff = try await Core.call(method, args)
            guard request == diffRequest, src == diffSource else { return }
            diff = result
        } catch {
            if request == diffRequest, src == diffSource { errorMessage = error.localizedDescription }
        }
    }

    func setIgnoreWhitespace(_ value: Bool) {
        guard ignoreWhitespace != value else { return }
        ignoreWhitespace = value
        reloadDiff()
        if case .compare(let from, let to) = selection { Task { await loadCompare(from: from, to: to) } }
    }

    func compare(from: String, to: String) {
        selection = .compare(from: from, to: to)
        compareResult = nil
        Task { await loadCompare(from: from, to: to) }
    }

    func swapCompare() {
        if case .compare(let from, let to) = selection {
            compare(from: to, to: from)
        }
    }

    func loadCompare(from: String, to: String) async {
        do {
            compareResult = try await Core.call("compare", p(["from": from, "to": to, "ignore_whitespace": ignoreWhitespace]))
        } catch { errorMessage = error.localizedDescription }
    }

    func toggleSolo(_ fullName: String) {
        if soloRefs.contains(fullName) {
            soloRefs.remove(fullName)
        } else {
            hiddenRefs.remove(fullName)
            soloRefs.insert(fullName)
        }
        Task { await refresh() }
    }

    func toggleHide(_ fullName: String) {
        if hiddenRefs.contains(fullName) {
            hiddenRefs.remove(fullName)
        } else {
            soloRefs.remove(fullName)
            hiddenRefs.insert(fullName)
        }
        Task { await refresh() }
    }

    func clearGraphFilters() {
        soloRefs.removeAll()
        hiddenRefs.removeAll()
        Task { await refresh() }
    }

    func togglePinRef(_ fullName: String) {
        pinnedRef = pinnedRef == fullName ? nil : fullName
        Task { await refresh() }
    }

    // MARK: Navigation

    func openReflog(_ ref: String = "HEAD") {
        reflogRef = ref
        reflogLimit = 500
        reflogRevision += 1
        center = .reflog
    }

    func selectWIP() {
        selection = .wip
        if center != .graph, diffSource.map({ if case .commit = $0 { return true } else { return false } }) ?? false { center = .graph }
    }

    func selectCommit(_ id: String) {
        selection = .commit(id)
        Task { await loadDetail(id) }
    }

    func jumpToCommit(_ id: String) {
        center = .graph
        selectCommit(id)
        scrollTarget = id
    }

    func moveSelection(_ delta: Int) {
        let visible = visibleRows
        let idx: Int
        switch selection {
        case .commit(let id): idx = visible.firstIndex { $0.id == id } ?? -1
        default: idx = -1
        }
        let next = idx + delta
        if next < 0 {
            if status?.isDirty == true, searchIDs == nil { selectWIP() }
            return
        }
        guard next < visible.count else { return }
        selectCommit(visible[next].id)
        scrollTarget = visible[next].id
    }

    var visibleRows: [GraphRow] {
        guard let ids = searchIDs else { return rows }
        return rows.filter { ids.contains($0.id) }
    }

    func openDiff(_ src: DiffSource) {
        if case .unstaged(let f) = src, status?.conflicted.contains(where: { $0.path == f }) == true {
            openMerge(f)
            return
        }
        let reuse = diffSource == src && diff != nil
        viewerDiff = src
        diffSource = src
        center = .diff
        if !reuse {
            diff = nil
            Task { await loadDiff(src) }
        }
    }

    /// Diff for a file already open in blame or history. Restores the diff that was opened for it.
    func showDiff(for file: String) {
        if let src = viewerDiff, src.file == file {
            openDiff(src)
            return
        }
        if let src = diffSource, src.file == file {
            openDiff(src)
            return
        }
        if status?.conflicted.contains(where: { $0.path == file }) == true {
            openMerge(file)
        } else if status?.unstaged.contains(where: { $0.path == file }) == true {
            openDiff(.unstaged(file))
        } else if status?.staged.contains(where: { $0.path == file }) == true {
            openDiff(.staged(file))
        } else if case .commit(let id) = selection {
            openDiff(.commit(id: id, file: file))
        } else if let id = status?.headId {
            openDiff(.commit(id: id, file: file))
        }
    }

    func openMerge(_ file: String) {
        diffSource = .unstaged(file)
        center = .merge(file)
    }

    func openBlame(_ file: String) {
        center = .blame(file)
        blame = nil
        Task {
            do { blame = try await Core.call("blame", p(["file": file, "highlight": Prefs.highlight])) } catch {
                errorMessage = error.localizedDescription
                center = .graph
            }
        }
    }

    func openHistory(_ file: String) {
        center = .history(file)
        history = []
        historySelection = nil
        Task {
            do {
                let r: HistoryResult = try await Core.call("file.history", p(["file": file]))
                history = r.entries
                if let first = r.entries.first { selectHistory(first.id, file: file) }
            } catch { errorMessage = error.localizedDescription }
        }
    }

    func selectHistory(_ id: String, file: String) {
        historySelection = id
        diff = nil
        diffSource = .commit(id: id, file: file)
        Task { await loadDiff(.commit(id: id, file: file)) }
    }

    func runSearch() {
        let q = search.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { searchIDs = nil; return }
        center = .graph
        Task {
            do {
                let r: SearchResult = try await Core.call("search", p(["query": q]))
                searchIDs = Set(r.ids)
                if let first = visibleRows.first { selectCommit(first.id); scrollTarget = first.id }
            } catch { errorMessage = error.localizedDescription }
        }
    }

    // MARK: Running operations

    func showToast(_ text: String) {
        toast = text
        toastTask?.cancel()
        toastTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(4))
            guard !Task.isCancelled else { return }
            self?.toast = nil
        }
    }

    /// Runs a core call, shows its result, refreshes. Returns nil on failure.
    @discardableResult
    func run(_ method: String, _ params: [String: Any] = [:], label: String, success: String? = nil) async -> OpOutput? {
        busy = true
        busyLabel = label
        defer { busy = false }
        do {
            let out: OpOutput = try await Core.call(method, p(params))
            if Prefs.autoUpdateSubmodules, !submodules.isEmpty, Self.submoduleTriggerMethods.contains(method) {
                let _: OpOutput? = try? await Core.call("submodule.update", p())
            }
            let text = out.output.trimmingCharacters(in: .whitespacesAndNewlines)
            let tail = text.split(separator: "\n").suffix(2).joined(separator: "\n")
            showToast(success ?? (tail.isEmpty ? "\(label) complete" : tail))
            await refresh()
            return out
        } catch {
            errorMessage = error.localizedDescription
            await refresh()
            return nil
        }
    }

    /// Runs an operation and, if `undo` produces steps, records it in the undo journal.
    func act(_ method: String, _ params: [String: Any] = [:], label: String, success: String? = nil,
             undo: ((OpOutput) -> [Step]?)? = nil, then: (@MainActor () -> Void)? = nil) {
        Task {
            guard let out = await run(method, params, label: label, success: success) else { return }
            if let undo, let steps = undo(out), !steps.isEmpty {
                undoStack.append(UndoEntry(label: label, undo: steps, redo: Step(method, params), rebuild: undo))
                if undoStack.count > 50 { undoStack.removeFirst() }
                redoStack.removeAll()
            }
            then?()
        }
    }

    // MARK: Undo / redo

    var canUndo: Bool { !undoStack.isEmpty && !busy }
    var canRedo: Bool { !redoStack.isEmpty && !busy }

    func undo() {
        guard let e = undoStack.popLast() else { return }
        Task {
            for step in e.undo {
                guard await run(step.method, step.params, label: "Undo \(e.label)", success: "Undid \(e.label.lowercased())") != nil else { return }
            }
            redoStack.append(e)
        }
    }

    func redo() {
        guard let e = redoStack.popLast() else { return }
        Task {
            guard let out = await run(e.redo.method, e.redo.params, label: e.label, success: "Redid \(e.label.lowercased())") else { return }
            if let steps = e.rebuild(out), !steps.isEmpty {
                undoStack.append(UndoEntry(label: e.label, undo: steps, redo: e.redo, rebuild: e.rebuild))
            }
        }
    }

    /// Undo for operations that move the current branch: return it to `prev`, keeping local changes.
    private func restoreHead(_ prev: String?, mode: String = "keep") -> (OpOutput) -> [Step]? {
        { _ in prev.map { [Step("reset", ["target": $0, "mode": mode])] } }
    }

    private func restoreCheckout(_ prev: String?) -> (OpOutput) -> [Step]? {
        { _ in prev.map { [Step("checkout", ["target": $0])] } }
    }

    private let restoreBackup: (OpOutput) -> [Step]? = { out in out.backup.map { [Step("backup.restore", ["backup": $0])] } }

    func ask(_ title: String, _ message: String, confirm: String, action: @escaping () -> Void) {
        self.confirm = ConfirmRequest(title: title, message: message, confirm: confirm, action: action)
    }

    // MARK: Working tree

    func stage(_ f: FileEntry) { act("stage", ["files": [f.path] + (f.oldPath.map { [$0] } ?? [])], label: "Stage", success: "Staged \(f.path.fileName)") }
    func unstage(_ f: FileEntry) { act("unstage", ["files": [f.path] + (f.oldPath.map { [$0] } ?? [])], label: "Unstage", success: "Unstaged \(f.path.fileName)") }
    func stageFiles(_ files: [FileEntry], folderName: String) {
        let paths = files.flatMap { [$0.path] + ($0.oldPath.map { [$0] } ?? []) }
        guard !paths.isEmpty else { return }
        act("stage", ["files": paths], label: "Stage \(folderName)", success: "Staged \(files.count) file\(files.count == 1 ? "" : "s") in \(folderName)")
    }
    func unstageFiles(_ files: [FileEntry], folderName: String) {
        let paths = files.flatMap { [$0.path] + ($0.oldPath.map { [$0] } ?? []) }
        guard !paths.isEmpty else { return }
        act("unstage", ["files": paths], label: "Unstage \(folderName)", success: "Unstaged \(files.count) file\(files.count == 1 ? "" : "s") in \(folderName)")
    }
    func discardFiles(_ files: [FileEntry], folderName: String) {
        let paths = files.map(\.path)
        guard !paths.isEmpty else { return }
        ask("Discard changes in \(folderName)?", "\(paths.count) file(s) will be reset and untracked files deleted. You can undo this.", confirm: "Discard") {
            self.act("discard", ["files": paths], label: "Discard \(folderName)", success: "Discarded changes in \(folderName)", undo: self.restoreBackup)
        }
    }
    func stageAll() { act("stage.all", label: "Stage all", success: "Staged all changes") }
    func unstageAll() { act("unstage.all", label: "Unstage all", success: "Unstaged all changes") }
    func discard(_ f: FileEntry) {
        ask("Discard changes to \(f.path.fileName)?", f.status == "untracked" ? "This untracked file will be deleted. You can undo this." : "Unstaged changes in this file will be thrown away. You can undo this.", confirm: "Discard") {
            self.act("discard", ["files": [f.path]], label: "Discard", success: "Discarded \(f.path.fileName)", undo: self.restoreBackup)
        }
    }
    func discardAll() {
        guard let st = status, st.isDirty else { return }
        let count = st.changeCount
        ask("Discard all changes?", "\(count) changed file\(count == 1 ? "" : "s") (staged, unstaged, and untracked) will be reset to HEAD. You can undo this.", confirm: "Discard All") {
            self.act("discard.all", label: "Discard all", success: "Discarded all changes", undo: self.restoreBackup)
        }
    }
    func hunk(_ action: String, file: String, index: Int) {
        if action == "discard" {
            act("hunk.discard", ["file": file, "hunk": index], label: "Discard hunk", success: "Discarded hunk", undo: restoreBackup)
        } else {
            act("hunk.\(action)", ["file": file, "hunk": index], label: "Hunk \(action)")
        }
    }

    func applyLines(_ action: String, file: String, hunk: Int, lines: [Int]) {
        guard !lines.isEmpty else { return }
        let sorted = Array(Set(lines)).sorted()
        let count = sorted.count
        let noun = count == 1 ? "line" : "\(count) lines"
        if action == "discard" {
            act("lines.discard", ["file": file, "hunk": hunk, "lines": sorted], label: "Discard \(noun)", success: "Discarded \(noun)", undo: restoreBackup)
        } else {
            act("lines.\(action)", ["file": file, "hunk": hunk, "lines": sorted], label: "\(action.capitalized) \(noun)", success: "\(action == "stage" ? "Staged" : "Unstaged") \(noun)")
        }
    }

    func commit(andPush: Bool = false) {
        let msg = [commitSummary, commitBody].filter { !$0.isEmpty }.joined(separator: "\n\n")
        let wasAmend = amend
        let prev = headID
        var params: [String: Any] = ["message": msg, "amend": amend, "no_verify": commitNoVerify]
        if let sign = commitSign { params["sign"] = sign }
        act("commit", params, label: wasAmend ? "Amend" : "Commit", success: wasAmend ? "Amended commit" : "Committed",
            undo: { out in
                guard let prev else { return nil }
                var steps = [Step("reset", ["target": prev, "mode": "soft"])]
                // Undoing a merge commit returns to the in-progress merge.
                if !wasAmend, let parents = out.parents, parents.count > 1 {
                    steps.append(Step("merge.resume", ["target": parents[1], "message": msg]))
                }
                return steps
            }) {
            self.preAmendSummary = nil
            self.preAmendBody = nil
            self.commitSummary = ""
            self.commitBody = ""
            self.amend = false
            if self.status?.isDirty == false, let first = self.rows.first { self.selectCommit(first.id) }
            if andPush { self.push() }
        }
    }

    func prefillAmend() {
        amendTask?.cancel()
        if amend {
            preAmendSummary = commitSummary
            preAmendBody = commitBody
            guard let head = status?.headId else { return }
            amendTask = Task {
                if let d: CommitDetail = try? await Core.call("commit.detail", p(["id": head])),
                   !Task.isCancelled, self.amend {
                    commitSummary = d.summary
                    commitBody = d.body
                }
            }
        } else if let savedSummary = preAmendSummary {
            commitSummary = savedSummary
            commitBody = preAmendBody ?? ""
            preAmendSummary = nil
            preAmendBody = nil
        }
    }

    // MARK: Branches

    func checkout(_ b: BranchInfo) {
        if let wt = b.worktreePath {
            openWorktree(wt)
            return
        }
        let prev = headRef
        let target = b.name
        let isRemote = b.remote != nil
        Task {
            guard let out = await run("checkout", ["target": target, "remote": isRemote, "auto_stash": true], label: "Checkout", success: "Checked out \(target)") else { return }
            if out.stashed == true {
                if out.reapplied == true {
                    showToast("Checked out \(target) (stashed & reapplied local changes)")
                } else {
                    showToast("Checked out \(target) — local changes conflicted on reapply and were kept in Stashes")
                }
            }
            if let prev {
                let restore = restoreCheckout(prev)
                if let steps = restore(out), !steps.isEmpty {
                    undoStack.append(UndoEntry(label: "Checkout", undo: steps, redo: Step("checkout", ["target": target, "remote": isRemote, "auto_stash": true]), rebuild: restore))
                    if undoStack.count > 50 { undoStack.removeFirst() }
                    redoStack.removeAll()
                }
            }
        }
    }
    func checkoutCommit(_ id: String) {
        ask("Check out this commit?", "You will be in 'detached HEAD' state. Create a branch to keep any commits you make.", confirm: "Checkout") {
            self.act("checkout", ["target": id], label: "Checkout", success: "HEAD detached at \(id.prefix(7))", undo: self.restoreCheckout(self.headRef))
        }
    }
    func newBranch(from start: String? = nil, checkout: Bool = true) {
        prompt = PromptRequest(
            title: "Create Branch",
            message: start.map { "Starting at \($0.prefix(10))" },
            fields: [PromptField(label: "Name", placeholder: "feature/my-change")],
            toggles: [PromptToggle(label: "Check out after creating", value: checkout)],
            confirm: "Create"
        ) { f, t in
            let name = f[0].trimmingCharacters(in: .whitespaces)
            guard !name.isEmpty else { return }
            var params: [String: Any] = ["name": name, "checkout": t[0]]
            if let start { params["start"] = start }
            let prev = self.headRef
            self.act("branch.create", params, label: "Create branch", success: "Created \(name)") { _ in
                var steps: [Step] = []
                if t[0], let prev { steps.append(Step("checkout", ["target": prev])) }
                steps.append(Step("branch.delete", ["name": name, "force": true]))
                return steps
            }
        }
    }
    func renameBranch(_ b: BranchInfo) {
        prompt = PromptRequest(title: "Rename \(b.name)", fields: [PromptField(label: "New name", value: b.name)], confirm: "Rename") { f, _ in
            self.act("branch.rename", ["old": b.name, "new": f[0]], label: "Rename branch", success: "Renamed to \(f[0])") { _ in
                [Step("branch.rename", ["old": f[0], "new": b.name])]
            }
        }
    }
    func deleteBranch(_ b: BranchInfo) {
        if let remote = b.remote {
            ask("Delete \(b.name) on \(remote)?", "This deletes the branch on the remote server for everyone.", confirm: "Delete Remote Branch") {
                self.act("branch.delete", ["name": b.name, "remote": remote], label: "Delete branch", success: "Deleted \(b.name)")
            }
            return
        }
        let restore: (OpOutput) -> [Step]? = { _ in [Step("ref.set", ["name": "refs/heads/\(b.name)", "target": b.target])] }
        ask("Delete branch \(b.name)?", "You can undo this.", confirm: "Delete") {
            Task {
                if await self.run("branch.delete", ["name": b.name], label: "Delete branch", success: "Deleted \(b.name)") != nil {
                    self.undoStack.append(UndoEntry(label: "Delete branch", undo: restore(OpOutput(output: "")) ?? [], redo: Step("branch.delete", ["name": b.name, "force": true]), rebuild: restore))
                    self.redoStack.removeAll()
                } else {
                    self.errorMessage = nil
                    self.ask("Force delete \(b.name)?", "The branch is not fully merged. You can still undo this.", confirm: "Force Delete") {
                        self.act("branch.delete", ["name": b.name, "force": true], label: "Delete branch", success: "Deleted \(b.name)", undo: restore)
                    }
                }
            }
        }
    }
    func deleteBranchBoth(local: BranchInfo, remote: BranchInfo) {
        guard let remoteName = remote.remote else { return }
        ask(
            "Delete \(local.name) and \(remote.name)?",
            "Deletes the local branch '\(local.name)' and deletes '\(remote.name)' on \(remoteName) for everyone.",
            confirm: "Delete Both"
        ) {
            Task {
                if await self.run("branch.delete_both", ["local": local.name, "remote": remoteName, "remote_branch": remote.name, "force": false], label: "Delete local & remote branch", success: "Deleted \(local.name) and \(remote.name)") == nil {
                    self.errorMessage = nil
                    self.ask("Force delete \(local.name) and \(remote.name)?", "The local branch is not fully merged. Force delete locally and delete on \(remoteName)?", confirm: "Force Delete Both") {
                        self.act("branch.delete_both", ["local": local.name, "remote": remoteName, "remote_branch": remote.name, "force": true], label: "Delete local & remote branch", success: "Deleted \(local.name) and \(remote.name)")
                    }
                }
            }
        }
    }
    func editCommitMessage(_ row: GraphRow) {
        if row.id == headID {
            Task {
                let d: CommitDetail? = try? await Core.call("commit.detail", p(["id": row.id]))
                let summary = d?.summary ?? row.summary
                let body = d?.body ?? ""
                prompt = PromptRequest(
                    title: "Edit Commit Message",
                    message: "Amends HEAD (\(row.shortId)) with the updated message.",
                    fields: [
                        PromptField(label: "Summary", value: summary),
                        PromptField(label: "Description", value: body, placeholder: "Optional body"),
                    ],
                    confirm: "Save Message"
                ) { f, _ in
                    let msg = [f[0], f[1]].filter { !$0.isEmpty }.joined(separator: "\n\n")
                    guard !msg.isEmpty else { return }
                    let prev = self.headID
                    self.act("commit", ["message": msg, "amend": true], label: "Edit commit message", success: "Updated commit message", undo: self.restoreHead(prev, mode: "soft"))
                }
            }
        } else {
            interactiveRebase(from: row)
        }
    }
    func dropCommit(_ row: GraphRow) {
        ask("Drop commit \(row.shortId)?", "\"\(row.summary)\"\n\nRewrites branch history to remove this commit. You can undo this.", confirm: "Drop Commit") {
            self.act("commit.drop", ["id": row.id], label: "Drop commit", success: "Dropped \(row.shortId)", undo: self.restoreHead(self.headID))
        }
    }
    func createPatchFromCommit(_ row: GraphRow) {
        let panel = NSSavePanel()
        panel.title = "Create Patch from Commit"
        panel.nameFieldStringValue = "\(row.shortId).patch"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        act("patch.create", ["id": row.id, "dest": url.path], label: "Create patch", success: "Saved patch to \(url.lastPathComponent)")
    }
    func applyPatch() {
        let panel = NSOpenPanel()
        panel.title = "Apply Patch"
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url else { return }
        act("patch.apply", ["file": url.path], label: "Apply patch", success: "Applied patch \(url.lastPathComponent)")
    }
    func merge(_ target: String, mode: String = "default") {
        let cur = status?.branch ?? "HEAD"
        let success: String = switch mode {
        case "ff-only": "Fast-forwarded \(cur) to \(target)"
        case "squash": "Squashed \(target) into staging (ready to commit)"
        case "no-ff": "Merged \(target) into \(cur) (merge commit)"
        default: "Merged \(target) into \(cur)"
        }
        act("merge", ["target": target, "mode": mode, "delete_orig": Prefs.deleteOrigAfterMerge], label: "Merge", success: success, undo: mode == "squash" ? nil : restoreHead(headID))
    }
    func rebase(onto: String) {
        let cur = status?.branch ?? "HEAD"
        ask("Rebase \(cur) onto \(onto)?", "Commits on \(cur) will be rewritten on top of \(onto). You can undo this.", confirm: "Rebase") {
            self.act("rebase", ["onto": onto], label: "Rebase", success: "Rebased \(cur) onto \(onto)", undo: self.restoreHead(self.headID))
        }
    }
    func setUpstream(_ b: BranchInfo, _ upstream: String) {
        act("branch.upstream", ["name": b.name, "upstream": upstream], label: "Set upstream", success: "\(b.name) now tracks \(upstream)")
    }

    // MARK: Interactive rebase

    func interactiveRebase(from row: GraphRow) {
        rebaseRequest = RebaseRequest(base: row.parents.first, label: row.parents.isEmpty ? "from the root commit" : "onto \(row.parents[0].prefix(7))")
    }

    func rebasePlan(base: String?) async throws -> [RebaseCommit] {
        var params: [String: Any] = [:]
        if let base { params["base"] = base }
        let plan: RebasePlan = try await Core.call("rebase.plan", p(params))
        return plan.commits
    }

    /// `steps` are oldest first, as git expects.
    func runInteractiveRebase(base: String?, steps: [[String: Any]]) {
        var params: [String: Any] = ["steps": steps]
        if let base { params["base"] = base }
        act("rebase.interactive", params, label: "Interactive rebase", success: "Rebase complete", undo: restoreHead(headID))
    }

    // MARK: Commits

    func cherryPick(_ id: String, noCommit: Bool = false) {
        act("cherry_pick", ["id": id, "no_commit": noCommit], label: "Cherry-pick", success: noCommit ? "Cherry-picked \(id.prefix(7)) into working tree" : "Cherry-picked \(id.prefix(7))", undo: noCommit ? nil : restoreHead(headID))
    }
    func revert(_ id: String, noCommit: Bool = false) {
        act("revert", ["id": id, "no_commit": noCommit], label: "Revert", success: noCommit ? "Reverted \(id.prefix(7)) into working tree" : "Reverted \(id.prefix(7))", undo: noCommit ? nil : restoreHead(headID))
    }
    func reset(_ id: String, mode: String) {
        let cur = status?.branch ?? "HEAD"
        let run = { self.act("reset", ["target": id, "mode": mode], label: "Reset", success: "Reset \(cur) to \(id.prefix(7)) (\(mode))", undo: self.restoreHead(self.headID, mode: "soft")) }
        if mode == "hard" {
            ask("Hard reset \(cur) to \(id.prefix(7))?", "All uncommitted changes will be lost. Undo restores the branch position, not uncommitted work.", confirm: "Reset Hard", action: run)
        } else { run() }
    }
    func newTag(at id: String, annotated: Bool = false) {
        prompt = PromptRequest(
            title: annotated ? "Create Annotated Tag" : "Create Tag",
            message: "At \(id.prefix(10))",
            fields: annotated
                ? [PromptField(label: "Name", placeholder: "v1.0.0"), PromptField(label: "Message", placeholder: "Release notes")]
                : [PromptField(label: "Name", placeholder: "v1.0.0"), PromptField(label: "Message (optional, makes it annotated)")],
            confirm: "Create Tag"
        ) { f, _ in
            let msg = annotated && f[1].isEmpty ? f[0] : f[1]
            self.act("tag.create", ["name": f[0], "target": id, "message": msg], label: "Create tag", success: "Created tag \(f[0])") { _ in
                [Step("tag.delete", ["name": f[0]])]
            }
        }
    }
    private struct TagRemotesResult: Decodable { let remotes: [String] }

    func deleteTag(_ t: TagInfo) {
        ask("Delete tag \(t.name) locally?", "Deletes the local tag. You can undo this.", confirm: "Delete") {
            let hasRemotes = !(self.refs?.remotes.isEmpty ?? true)
            self.act("tag.delete", ["name": t.name], label: "Delete tag", success: "Deleted tag \(t.name)", undo: { _ in
                [Step("ref.set", ["name": "refs/tags/\(t.name)", "target": t.oid])]
            }) {
                guard hasRemotes else { return }
                Task {
                    guard let res: TagRemotesResult = try? await Core.call("tag.remotes", self.p(["name": t.name])),
                          !res.remotes.isEmpty else { return }
                    let list = res.remotes.joined(separator: ", ")
                    let confirmLabel = res.remotes.count == 1 ? "Delete from \(res.remotes[0])" : "Delete from All Remotes"
                    self.ask(
                        "Also delete '\(t.name)' from \(res.remotes.count == 1 ? res.remotes[0] : "remotes")?",
                        "The tag '\(t.name)' was deleted locally and also exists on \(list). Would you like to delete it from the remote as well?",
                        confirm: confirmLabel
                    ) {
                        self.deleteRemoteTag(t, remotes: res.remotes, confirm: false)
                    }
                }
            }
        }
    }

    func deleteRemoteTag(_ t: TagInfo, remotes: [String], confirm: Bool = true) {
        guard !remotes.isEmpty else { return }
        let runDelete: () -> Void = {
            Task {
                for r in remotes {
                    await self.run("tag.delete_remote", ["name": t.name, "remote": r], label: "Delete remote tag", success: "Deleted tag \(t.name) from \(r)")
                }
            }
        }
        if confirm {
            let label = remotes.count == 1 ? remotes[0] : "all remotes (\(remotes.joined(separator: ", ")))"
            ask("Delete tag \(t.name) from \(label)?", "This deletes the tag on \(label) for everyone. Your local tag will not be removed.", confirm: "Delete from Remote", action: runDelete)
        } else {
            runDelete()
        }
    }

    func pushTag(_ t: TagInfo, remote: String? = nil) {
        var params: [String: Any] = ["name": t.name]
        if let remote { params["remote"] = remote }
        act("tag.push", params, label: "Push tag", success: "Pushed tag \(t.name)")
    }

    // MARK: Stash

    func stash() {
        prompt = PromptRequest(
            title: "Stash Changes",
            fields: [PromptField(label: "Message", placeholder: "WIP on \(status?.branch ?? "HEAD")")],
            toggles: [PromptToggle(label: "Include untracked files", value: true)],
            confirm: "Stash"
        ) { f, t in
            self.act("stash.save", ["message": f[0], "untracked": t[0]], label: "Stash", success: "Stashed changes") { _ in [Step("stash.pop", ["index": 0])] }
        }
    }
    func quickStash() { act("stash.save", ["message": "", "untracked": true], label: "Stash", success: "Stashed changes") { _ in [Step("stash.pop", ["index": 0])] } }
    func stashOp(_ op: String, _ s: StashInfo) {
        switch op {
        case "drop":
            ask("Drop stash?", "\(s.message)\n\nYou can undo this.", confirm: "Drop") {
                self.act("stash.drop", ["index": s.index], label: "Drop stash", success: "Dropped stash") { _ in
                    [Step("stash.store", ["target": s.target, "message": s.message])]
                }
            }
        default:
            act("stash.\(op)", ["index": s.index], label: "Stash \(op)", success: "Stash \(op) complete")
        }
    }
    func popLatest() {
        guard let s = refs?.stashes.first else { showToast("No stashes"); return }
        stashOp("pop", s)
    }
    func branchFromStash(_ s: StashInfo) {
        prompt = PromptRequest(
            title: "Create Branch from Stash",
            message: "Creates a new branch from stash@{\(s.index)} and drops the stash if it applies cleanly.",
            fields: [PromptField(label: "Branch name", placeholder: "feature/from-stash")],
            confirm: "Create Branch"
        ) { f, _ in
            guard !f[0].isEmpty else { return }
            self.act("stash.branch", ["name": f[0], "index": s.index], label: "Branch from stash", success: "Created branch \(f[0]) from stash@{\(s.index)}")
        }
    }

    // MARK: Remote

    func fetch(remote: String? = nil) {
        var params: [String: Any] = ["prune": Prefs.autoPrune]
        if let remote { params["remote"] = remote }
        act("fetch", params, label: "Fetch", success: remote.map { "Fetched \($0)" } ?? "Fetched all remotes", then: { Task { await self.loadPRs() } })
    }
    func clearPushRejected() {
        withAnimation(.snappy(duration: 0.22)) {
            pushRejectedBranch = nil
            pushRejectedReason = nil
            pushRejectedStaleLease = false
        }
    }

    private static func isPushRejected(_ message: String) -> Bool {
        let m = message.lowercased()
        if m.contains("protected branch")
            || m.contains("permission denied")
            || m.contains("authentication failed")
            || m.contains("could not read from remote") {
            return false
        }
        return m.contains("non-fast-forward")
            || m.contains("fetch first")
            || m.contains("stale info")
            || m.contains("updates were rejected")
            || m.contains("tip of your current branch is behind")
            || m.contains("remote contains work")
            || m.contains("[rejected]")
    }

    func pull(_ mode: String = "merge") {
        act("pull", ["mode": mode], label: "Pull", undo: restoreHead(headID)) {
            self.clearPushRejected()
        }
    }

    func push(force: Bool = false, skipLease: Bool = false, skipConfirm: Bool = false) {
        if force && !skipConfirm {
            let flag = skipLease ? "--force" : "--force-with-lease"
            ask(
                "Force push \(status?.branch ?? "")?",
                "Uses \(flag). Remote commits not in your branch will be overwritten. This can't be undone from here.",
                confirm: "Force Push"
            ) {
                self.executePush(force: true, skipLease: skipLease)
            }
        } else {
            executePush(force: force, skipLease: skipLease)
        }
    }

    private func executePush(force: Bool, skipLease: Bool) {
        let branch = status?.branch ?? ""
        Task {
            busy = true
            busyLabel = force ? "Force Push" : "Push"
            defer { busy = false }
            do {
                let _: OpOutput = try await Core.call("push", p(["force": force, "skip_lease": skipLease]))
                clearPushRejected()
                showToast(force ? "Force pushed \(branch)" : (branch.isEmpty ? "Pushed" : "Pushed \(branch)"))
                await refresh()
            } catch {
                let msg = error.localizedDescription
                if Self.isPushRejected(msg) {
                    let staleLease = force && !skipLease && msg.lowercased().contains("stale info")
                    let rejectedBranch = branch.isEmpty ? (status?.branch ?? "") : branch
                    withAnimation(.snappy(duration: 0.22)) {
                        pushRejectedBranch = rejectedBranch.isEmpty ? nil : rejectedBranch
                        pushRejectedReason = msg
                        pushRejectedStaleLease = staleLease
                    }
                    showToast(staleLease
                        ? "Force push lease stale — fetch or click Force Push (--force)"
                        : "Push rejected — click Force Push in the toolbar to override")
                } else {
                    errorMessage = msg
                }
                await refresh()
            }
        }
    }
    func addRemote() {
        prompt = PromptRequest(title: "Add Remote", fields: [PromptField(label: "Name", value: refs?.remotes.isEmpty == false ? "" : "origin"), PromptField(label: "URL", placeholder: "git@github.com:owner/repo.git")], confirm: "Add") { f, _ in
            self.act("remote.add", ["name": f[0], "url": f[1]], label: "Add remote", success: "Added remote \(f[0])") { _ in [Step("remote.remove", ["name": f[0]])] }
            Task { await self.loadForge() }
        }
    }
    func editRemoteURL(_ r: RemoteInfo) {
        let oldURL = r.url ?? ""
        prompt = PromptRequest(title: "Edit URL for \(r.name)", fields: [PromptField(label: "URL", value: oldURL, placeholder: "git@github.com:owner/repo.git")], confirm: "Save") { f, _ in
            guard !f[0].isEmpty else { return }
            self.act("remote.set_url", ["name": r.name, "url": f[0]], label: "Update remote URL", success: "Updated URL for \(r.name)") { _ in
                oldURL.isEmpty ? nil : [Step("remote.set_url", ["name": r.name, "url": oldURL])]
            }
        }
    }
    func removeRemote(_ r: RemoteInfo) {
        ask("Remove remote \(r.name)?", "Its remote-tracking branches will be removed locally.", confirm: "Remove") {
            self.act("remote.remove", ["name": r.name], label: "Remove remote", success: "Removed \(r.name)") { _ in
                r.url.map { [Step("remote.add", ["name": r.name, "url": $0])] }
            }
        }
    }

    // MARK: Worktrees

    func worktree(forBranch fullName: String) -> WorktreeInfo? {
        worktrees.first { !$0.isMain && $0.branch == fullName }
    }

    func openCreateWorktree(prefill ref: String? = nil) {
        createWorktreePrefillRef = ref
        showCreateWorktree = true
    }

    func openWorktree(_ wtPath: String) {
        openInNewTab?(wtPath)
    }

    func createWorktree(dest: String, target: String?, newBranch: String?, detach: Bool, noTrack: Bool, openAfter: Bool) {
        var params: [String: Any] = ["dest": dest, "detach": detach, "no_track": noTrack]
        if let target, !target.isEmpty { params["target"] = target }
        if let newBranch, !newBranch.isEmpty { params["new_branch"] = newBranch }
        Task {
            guard let out = await run("worktree.add", params, label: "Create worktree", success: "Created worktree \(dest.fileName)") else { return }
            if openAfter {
                openWorktree(out.path ?? dest)
            }
        }
    }

    func lockWorktree(_ wt: WorktreeInfo) {
        prompt = PromptRequest(
            title: "Lock Worktree",
            message: "Prevents \(wt.name) from being pruned or removed without force.",
            fields: [PromptField(label: "Reason (optional)", placeholder: "e.g. Mounted on external drive")],
            confirm: "Lock"
        ) { f, _ in
            var params: [String: Any] = ["target": wt.path]
            if !f[0].isEmpty { params["reason"] = f[0] }
            self.act("worktree.lock", params, label: "Lock worktree", success: "Locked \(wt.name)")
        }
    }

    func unlockWorktree(_ wt: WorktreeInfo) {
        act("worktree.unlock", ["target": wt.path], label: "Unlock worktree", success: "Unlocked \(wt.name)")
    }

    func pruneWorktrees() {
        act("worktree.prune", label: "Prune worktrees", success: "Pruned stale worktrees")
    }

    func removeWorktree(_ wt: WorktreeInfo, deleteBranch: Bool = false) {
        let title = deleteBranch && wt.branchShort != nil
            ? "Remove worktree \(wt.name) and delete branch \(wt.branchShort!)?"
            : "Remove worktree \(wt.name)?"
        let msg = deleteBranch && wt.branchShort != nil
            ? "Deletes the working directory at \(wt.path) and permanently deletes local branch '\(wt.branchShort!)'."
            : "Deletes the working directory at \(wt.path). Its branch will remain intact."
        ask(title, msg, confirm: deleteBranch ? "Remove & Delete Branch" : "Remove Worktree") {
            Task {
                self.busy = true
                self.busyLabel = "Remove worktree"
                do {
                    _ = try await Core.call("worktree.remove", self.p(["target": wt.path, "force": false, "delete_branch": deleteBranch]), as: OpOutput.self)
                    self.busy = false
                    self.showToast(deleteBranch ? "Removed worktree & deleted branch" : "Removed worktree \(wt.name)")
                    await self.refresh()
                } catch {
                    self.busy = false
                    let m = error.localizedDescription
                    let lower = m.lowercased()
                    if lower.contains("locked") || lower.contains("modified or untracked") || lower.contains("submodules") {
                        self.ask("Force remove worktree \(wt.name)?", "\(m)\n\nForce removing will override locks and discard uncommitted changes in that worktree.", confirm: "Force Remove") {
                            self.act("worktree.remove", ["target": wt.path, "force": true, "delete_branch": deleteBranch], label: "Force remove worktree", success: "Removed worktree \(wt.name)")
                        }
                    } else {
                        self.errorMessage = m
                        await self.refresh()
                    }
                }
            }
        }
    }

    // MARK: Drag and drop

    func handleBranchDrop(source: String, target: String) {
        guard source != target else { return }
        dropBranch = DropBranchRequest(source: source, target: target)
    }

    func handleBranchDropOnRemote(branch: String, remote: String) {
        if branch == status?.branch {
            push()
        } else {
            act("checkout", ["target": branch, "remote": false], label: "Checkout & Push", success: "Checked out \(branch)", then: {
                self.push()
            })
        }
    }

    // MARK: Pull requests

    func loadForge() async {
        forge = try? await Core.call("forge.status", p())
        await loadPRs()
    }

    func loadPRs() async {
        guard let f = forge, f.provider != nil, f.installed == true, f.authenticated == true else { prs = []; return }
        prLoading = true
        defer { prLoading = false }
        do {
            let list: PullRequestList = try await Core.call("pr.list", p())
            prs = list.prs
            prError = nil
        } catch {
            prError = error.localizedDescription
        }
    }

    func pr(for branch: String) -> PullRequest? { prs.first { $0.head == branch && $0.cross != true } }

    func defaultBase() async -> String {
        (try? await Core.call("pr.default_base", p(), as: DefaultBase.self))?.base ?? "main"
    }

    func createPR(title: String, body: String, base: String, draft: Bool) async -> Bool {
        if let st = status, st.upstream == nil || st.ahead > 0 {
            guard await run("push", label: "Push", success: "Pushed \(st.branch ?? "")") != nil else { return false }
        }
        guard let out = await run("pr.create", ["title": title, "body": body, "base": base, "draft": draft], label: "Create \(forge?.noun ?? "Pull Request")") else { return false }
        showToast("Created \(forge?.noun.lowercased() ?? "pull request")\(out.url.map { ": \($0)" } ?? "")")
        await loadPRs()
        return true
    }

    func checkoutPR(_ pr: PullRequest) {
        act("pr.checkout", ["number": pr.number], label: "Checkout #\(pr.number)", success: "Checked out #\(pr.number) (\(pr.head))", undo: restoreCheckout(headRef))
    }

    func openURL(_ s: String) { if let u = URL(string: s) { NSWorkspace.shared.open(u) } }

    // MARK: Submodules & LFS

    func updateSubmodule(_ s: Submodule?) {
        var params: [String: Any] = [:]
        if let s { params["sub"] = s.path }
        act("submodule.update", params, label: "Update submodules", success: "Submodules updated")
    }
    func syncSubmodules() { act("submodule.sync", label: "Sync submodules", success: "Submodule URLs synced") }
    func addSubmodule() {
        prompt = PromptRequest(title: "Add Submodule", fields: [PromptField(label: "URL", placeholder: "https://github.com/owner/lib.git"), PromptField(label: "Path", placeholder: "vendor/lib")], confirm: "Add") { f, _ in
            self.act("submodule.add", ["url": f[0], "sub": f[1]], label: "Add submodule", success: "Added submodule \(f[1])")
        }
    }
    func openSubmodule(_ s: Submodule) {
        openInNewTab?(URL(fileURLWithPath: path).appendingPathComponent(s.path).path)
    }

    func lfsOp(_ op: String) {
        let labels = ["pull": "LFS pull", "fetch": "LFS fetch", "prune": "LFS prune", "install": "Install LFS hooks"]
        act("lfs.\(op)", label: labels[op] ?? "LFS")
    }
    func lfsTrack() {
        prompt = PromptRequest(title: "Track with Git LFS", message: "Adds a pattern to .gitattributes.", fields: [PromptField(label: "Pattern", placeholder: "*.psd")], confirm: "Track") { f, _ in
            self.act("lfs.track", ["pattern": f[0]], label: "LFS track", success: "Tracking \(f[0]) with LFS") { _ in [Step("lfs.untrack", ["pattern": f[0]])] }
        }
    }
    func lfsUntrack(_ pattern: String) {
        act("lfs.untrack", ["pattern": pattern], label: "LFS untrack", success: "Stopped tracking \(pattern)") { _ in [Step("lfs.track", ["pattern": pattern])] }
    }

    // MARK: In-progress operations & conflicts

    func continueOp() { act("op.continue", ["delete_orig": Prefs.deleteOrigAfterMerge], label: "Continue", success: "Continued \(status?.state ?? "")") }
    func abortOp() {
        ask("Abort \(status?.state ?? "operation")?", "Your branch returns to its state before the operation.", confirm: "Abort") {
            self.act("op.abort", label: "Abort", success: "Aborted")
        }
    }
    func take(_ side: String, _ f: FileEntry) { act("conflict.take", ["file": f.path, "side": side, "delete_orig": Prefs.deleteOrigAfterMerge], label: "Resolve", success: "Resolved \(f.path.fileName) using \(side)") }
    func markResolved(_ f: FileEntry) { act("stage", ["files": [f.path]], label: "Resolve", success: "Marked \(f.path.fileName) resolved") }

    func loadConflict(_ file: String) async throws -> ConflictFile {
        try await Core.call("conflict.get", p(["file": file]))
    }

    func saveMerge(_ file: String, content: String, resolve: Bool) async -> Bool {
        let ok = await run("conflict.save", ["file": file, "content": content, "stage": resolve, "delete_orig": Prefs.deleteOrigAfterMerge], label: "Save", success: resolve ? "Resolved \(file.fileName)" : "Saved \(file.fileName)") != nil
        if ok, resolve { center = .graph; selection = .wip }
        return ok
    }

    // MARK: Finder helpers

    func reveal(_ file: String) { NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path).appendingPathComponent(file)]) }
    func openFile(_ file: String) { NSWorkspace.shared.open(URL(fileURLWithPath: path).appendingPathComponent(file)) }
    func copy(_ s: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(s, forType: .string)
        showToast("Copied \(s.count > 12 ? String(s.prefix(10)) : s)")
    }
}

/// Recursive file-system watcher so the UI follows changes made in editors or the terminal.
final class FSWatcher {
    private var stream: FSEventStreamRef?
    private let onChange: @MainActor () -> Void

    init(paths: [String], onChange: @escaping @MainActor () -> Void) {
        self.onChange = onChange
        var ctx = FSEventStreamContext(version: 0, info: Unmanaged.passUnretained(self).toOpaque(), retain: nil, release: nil, copyDescription: nil)
        let callback: FSEventStreamCallback = { _, info, count, paths, _, _ in
            guard let info else { return }
            let me = Unmanaged<FSWatcher>.fromOpaque(info).takeUnretainedValue()
            let list = unsafeBitCast(paths, to: NSArray.self) as? [String] ?? []
            let relevant = list.prefix(count).contains { p in
                !(p.hasSuffix(".lock") || p.contains("/.git/objects/") || p.contains("/.git/logs/"))
            }
            if relevant { MainActor.assumeIsolated { me.onChange() } }
        }
        let flags = UInt32(kFSEventStreamCreateFlagFileEvents | kFSEventStreamCreateFlagUseCFTypes | kFSEventStreamCreateFlagNoDefer)
        stream = FSEventStreamCreate(nil, callback, &ctx, paths as CFArray, FSEventStreamEventId(kFSEventStreamEventIdSinceNow), 0.4, flags)
        if let stream {
            FSEventStreamSetDispatchQueue(stream, DispatchQueue.main)
            FSEventStreamStart(stream)
        }
    }

    deinit {
        if let stream {
            FSEventStreamStop(stream)
            FSEventStreamInvalidate(stream)
            FSEventStreamRelease(stream)
        }
    }
}
