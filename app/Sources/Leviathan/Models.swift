import Foundation

extension GraphRow: Identifiable {}
extension FileEntry: Identifiable { public var id: String { path } }
extension BranchInfo: Identifiable { public var id: String { fullName } }
extension TagInfo: Identifiable { public var id: String { name } }
extension StashInfo: Identifiable { public var id: Int { Int(index) } }
extension RemoteInfo: Identifiable { public var id: String { name } }
extension FileStat: Identifiable { public var id: String { path } }
extension HistoryEntry: Identifiable {}
extension RebaseCommit: Identifiable {}
extension Submodule: Identifiable { public var id: String { path } }
extension PullRequest: Identifiable { public var id: Int { Int(number) } }
extension WorktreeInfo: Identifiable { public var id: String { path } }

extension Edge {
    var isDashed: Bool { dashed }
}

extension GraphRow {
    var isStash: Bool { stashIndex != nil }
}

extension StatusInfo {
    var isDirty: Bool { !staged.isEmpty || !unstaged.isEmpty || !conflicted.isEmpty }
    var changeCount: Int { Set(staged.map(\.path) + unstaged.map(\.path) + conflicted.map(\.path)).count }
}

extension CommitDetail {
    var body: String {
        let parts = message.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false)
        return parts.count > 1 ? parts[1].trimmingCharacters(in: .whitespacesAndNewlines) : ""
    }
}

extension SyntaxSpan {
    var cat: Int { Int(category) }
}

extension ForgeStatus {
    var name: String { provider == "gitlab" ? "GitLab" : "GitHub" }
    var noun: String { provider == "gitlab" ? "Merge Request" : "Pull Request" }
}

extension WorktreeInfo {
    var displayBranch: String {
        if bare { return "(bare)" }
        if let b = branchShort, !b.isEmpty { return b }
        if let h = head { return "HEAD (\(h.prefix(7)))" }
        return "detached HEAD"
    }
}

// MARK: - Formatting helpers

enum Fmt {
    static let relative: RelativeDateTimeFormatter = {
        let f = RelativeDateTimeFormatter()
        f.unitsStyle = .abbreviated
        return f
    }()
    static let absolute: DateFormatter = {
        let f = DateFormatter()
        f.dateStyle = .medium
        f.timeStyle = .short
        return f
    }()
    static func ago(_ t: Int64) -> String {
        let d = Date(timeIntervalSince1970: TimeInterval(t))
        if abs(d.timeIntervalSinceNow) < 45 { return "just now" }
        return relative.localizedString(for: min(d, Date()), relativeTo: Date())
    }
    static func date(_ t: Int64) -> String { absolute.string(from: Date(timeIntervalSince1970: TimeInterval(t))) }
    static let monthDay: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "M/d"
        return f
    }()
    static func shortDay(_ t: Int64) -> String {
        monthDay.string(from: Date(timeIntervalSince1970: TimeInterval(t)))
    }
    static func initials(_ name: String) -> String {
        let parts = name.split(separator: " ").prefix(2)
        let s = parts.compactMap { $0.first.map(String.init) }.joined()
        return s.isEmpty ? "?" : s.uppercased()
    }
}

extension String {
    var fileName: String { (self as NSString).lastPathComponent }
    var directory: String {
        let d = (self as NSString).deletingLastPathComponent
        return d.isEmpty ? "" : d + "/"
    }
}
