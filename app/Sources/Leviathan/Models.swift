import Foundation

struct RepoInfo: Decodable {
    let path: String
    let name: String
    var commonGitDir: String? = nil
    var isWorktree: Bool? = nil
}
struct OpOutput: Decodable {
    let output: String
    var backup: String? = nil
    var url: String? = nil
    var parents: [String]? = nil
    var path: String? = nil
    var stashed: Bool? = nil
    var reapplied: Bool? = nil
    var stashError: String? = nil
}

struct Edge: Decodable, Hashable {
    let from: Int
    let to: Int
    let color: Int
    var dashed: Bool? = nil
    var isDashed: Bool { dashed == true }
}

struct RefLabel: Decodable, Hashable {
    let name: String
    let kind: String
    let isCurrent: Bool
    let worktreePath: String?
}

struct GraphRow: Decodable, Identifiable, Hashable {
    let id: String
    let shortId: String
    let summary: String
    let author: String
    let email: String
    let time: Int64
    let parents: [String]
    let refs: [RefLabel]
    let column: Int
    let color: Int
    let top: [Edge]
    let bottom: [Edge]
    let width: Int
    var stashIndex: Int? = nil
    var isStash: Bool { stashIndex != nil }
}

struct GraphResult: Decodable { let rows: [GraphRow]; let maxWidth: Int; let hasMore: Bool }

struct FileEntry: Decodable, Hashable, Identifiable {
    var id: String { path }
    let path: String
    let oldPath: String?
    let status: String
}

struct StatusInfo: Decodable {
    let staged: [FileEntry]
    let unstaged: [FileEntry]
    let conflicted: [FileEntry]
    let state: String
    let branch: String?
    let headId: String?
    let upstream: String?
    let ahead: Int
    let behind: Int
    let preparedMessage: String?
    let gpgSign: Bool?

    var isDirty: Bool { !staged.isEmpty || !unstaged.isEmpty || !conflicted.isEmpty }
    var changeCount: Int { Set(staged.map(\.path) + unstaged.map(\.path) + conflicted.map(\.path)).count }
}

struct BranchInfo: Decodable, Identifiable, Hashable {
    var id: String { fullName }
    let name: String
    let fullName: String
    let target: String
    let isHead: Bool
    let upstream: String?
    let ahead: Int
    let behind: Int
    let remote: String?
    let worktreePath: String?
}

struct TagInfo: Decodable, Identifiable, Hashable { var id: String { name }; let name: String; let target: String; let oid: String }
struct StashInfo: Decodable, Identifiable, Hashable { var id: Int { index }; let index: Int; let message: String; let target: String }
struct RemoteInfo: Decodable, Identifiable, Hashable { var id: String { name }; let name: String; let url: String? }

struct RefsInfo: Decodable {
    let local: [BranchInfo]
    let remote: [BranchInfo]
    let tags: [TagInfo]
    let stashes: [StashInfo]
    let remotes: [RemoteInfo]
    let detached: Bool
}

struct FileStat: Decodable, Identifiable, Hashable {
    var id: String { path }
    let path: String
    let oldPath: String?
    let status: String
    let additions: Int
    let deletions: Int
}

struct CommitDetail: Decodable {
    let id: String
    let shortId: String
    let summary: String
    let message: String
    let author: String
    let email: String
    let time: Int64
    let committer: String
    let committerEmail: String
    let commitTime: Int64
    let parents: [String]
    let files: [FileStat]

    var body: String {
        let parts = message.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false)
        return parts.count > 1 ? parts[1].trimmingCharacters(in: .whitespacesAndNewlines) : ""
    }
}

struct DiffLine: Decodable, Hashable {
    let origin: String
    let oldNo: Int?
    let newNo: Int?
    let content: String
    let spans: [SyntaxSpan]?
}

/// A run of text with a syntax category (see highlight.rs).
struct SyntaxSpan: Decodable, Hashable {
    let cat: Int
    let text: String
    init(from decoder: Decoder) throws {
        var c = try decoder.unkeyedContainer()
        cat = try c.decode(Int.self)
        text = try c.decode(String.self)
    }
}

struct Hunk: Decodable, Hashable { let header: String; let lines: [DiffLine] }

struct FileDiff: Decodable {
    let path: String
    let oldPath: String?
    let status: String
    let binary: Bool
    let hunks: [Hunk]
    let additions: Int
    let deletions: Int
    let truncated: Bool
}

struct BlameHunk: Decodable, Hashable {
    let id: String
    let shortId: String
    let author: String
    let time: Int64
    let summary: String
    let startLine: Int
    let lineCount: Int
}

struct BlameResult: Decodable { let lines: [String]; let hunks: [BlameHunk]; let spans: [[SyntaxSpan]]? }

struct HistoryEntry: Decodable, Identifiable, Hashable {
    let id: String
    let shortId: String
    let author: String
    let email: String
    let time: Int64
    let summary: String
}

struct HistoryResult: Decodable { let entries: [HistoryEntry] }
struct SearchResult: Decodable { let ids: [String] }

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

// MARK: - Interactive rebase

struct RebaseCommit: Decodable, Identifiable, Hashable {
    let id: String
    let shortId: String
    let summary: String
    let message: String
    let author: String
    let time: Int64
}

struct RebasePlan: Decodable { let commits: [RebaseCommit] }

// MARK: - Merge conflicts

struct ConflictSegment: Decodable, Hashable {
    let kind: String
    let lines: [String]?
    let ours: [String]?
    let base: [String]?
    let theirs: [String]?
    let oursLabel: String?
    let theirsLabel: String?
}

struct ConflictFile: Decodable {
    let segments: [ConflictSegment]
    let trailingNewline: Bool
    let conflicts: Int
    let oursCommit: String?
    let oursBranch: String?
    let theirsCommit: String?
    let theirsBranch: String?
}

// MARK: - Submodules and LFS

struct Submodule: Decodable, Identifiable, Hashable {
    var id: String { path }
    let name: String
    let path: String
    let url: String?
    let branch: String?
    let headId: String?
    let workdirId: String?
    let state: String
}

struct SubmoduleList: Decodable { let submodules: [Submodule] }

struct LFSFile: Decodable, Hashable { let oid: String; let downloaded: Bool; let path: String }
struct LFSInfo: Decodable { let installed: Bool; let patterns: [String]; let files: [LFSFile] }

// MARK: - Pull requests

struct ForgeStatus: Decodable {
    let provider: String?
    let cli: String?
    let installed: Bool?
    let authenticated: Bool?
    let remoteUrl: String?

    var name: String { provider == "gitlab" ? "GitLab" : "GitHub" }
    var noun: String { provider == "gitlab" ? "Merge Request" : "Pull Request" }
}

struct PullRequest: Decodable, Identifiable, Hashable {
    var id: Int { number }
    let number: Int
    let title: String
    let author: String?
    let head: String
    let base: String
    let draft: Bool
    let url: String
    let updatedAt: String?
    let review: String?
    /// Opened from a fork; its head branch name says nothing about local branches.
    let cross: Bool?
}

struct PullRequestList: Decodable { let prs: [PullRequest] }
struct DefaultBase: Decodable { let base: String }

// MARK: - Worktrees

struct WorktreeInfo: Decodable, Identifiable, Hashable {
    var id: String { path }
    let path: String
    let name: String
    let head: String?
    let branch: String?
    let branchShort: String?
    let detached: Bool
    let bare: Bool
    let isMain: Bool
    let isCurrent: Bool
    let locked: Bool
    let lockReason: String?
    let prunable: Bool
    let prunableReason: String?
    let mainPath: String

    var displayBranch: String {
        if bare { return "(bare)" }
        if let b = branchShort, !b.isEmpty { return b }
        if let h = head { return "HEAD (\(h.prefix(7)))" }
        return "detached HEAD"
    }
}

struct WorktreeList: Decodable {
    let worktrees: [WorktreeInfo]
    let commonGitDir: String?
    let isLinked: Bool
}

// MARK: - Revision comparison

struct CompareResult: Decodable {
    let fromId: String
    let fromShortId: String
    let fromSummary: String
    let toId: String
    let toShortId: String
    let toSummary: String
    let files: [FileStat]
}
