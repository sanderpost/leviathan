import AppKit
import CryptoKit
import Observation
import SwiftUI

enum AppTheme: String, CaseIterable, Identifiable {
    case dark = "dark"
    case darkHighContrast = "dark_hc"
    case light = "light"
    case lightHighContrast = "light_hc"
    case system = "system"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .dark: "Dark"
        case .darkHighContrast: "Dark - High Contrast"
        case .light: "Light"
        case .lightHighContrast: "Light - High Contrast"
        case .system: "Sync with system"
        }
    }

    var nsAppearance: NSAppearance? {
        switch self {
        case .dark: NSAppearance(named: .darkAqua)
        case .darkHighContrast: NSAppearance(named: .accessibilityHighContrastDarkAqua)
        case .light: NSAppearance(named: .aqua)
        case .lightHighContrast: NSAppearance(named: .accessibilityHighContrastAqua)
        case .system: nil
        }
    }

    var isHighContrast: Bool {
        self == .darkHighContrast || self == .lightHighContrast
    }

    @MainActor
    func apply() {
        NSApp.appearance = nsAppearance
    }
}

enum Prefs {
    static let settingsChangedNotification = Notification.Name("LeviathanSettingsChanged")

    static var theme: AppTheme {
        AppTheme(rawValue: UserDefaults.standard.string(forKey: "appTheme") ?? "") ?? .system
    }
    static var avatars: Bool { UserDefaults.standard.object(forKey: "avatarsEnabled") as? Bool ?? true }
    static var highlight: Bool { UserDefaults.standard.object(forKey: "syntaxHighlighting") as? Bool ?? true }

    /// Auto-fetch interval in minutes (0 = disabled, max 60).
    static var autoFetchInterval: Int {
        let raw = UserDefaults.standard.object(forKey: "autoFetchInterval") as? Int ?? 1
        return min(max(raw, 0), 60)
    }
    static var autoPrune: Bool { UserDefaults.standard.object(forKey: "autoPrune") as? Bool ?? true }
    static var autoUpdateSubmodules: Bool { UserDefaults.standard.object(forKey: "autoUpdateSubmodules") as? Bool ?? true }
    static var defaultBranchName: String { UserDefaults.standard.string(forKey: "defaultBranchName") ?? "" }
    static var deleteOrigAfterMerge: Bool { UserDefaults.standard.object(forKey: "deleteOrigAfterMerge") as? Bool ?? false }
    static var showAllCommitsInGraph: Bool { UserDefaults.standard.object(forKey: "showAllCommitsInGraph") as? Bool ?? false }
    static var initialCommitsInGraph: Int {
        let raw = UserDefaults.standard.object(forKey: "initialCommitsInGraph") as? Int ?? 2000
        return max(raw, 500)
    }
    static var lazyLoadCommitsInGraph: Bool { UserDefaults.standard.object(forKey: "lazyLoadCommitsInGraph") as? Bool ?? true }
    static var rememberTabs: Bool { UserDefaults.standard.object(forKey: "rememberTabs") as? Bool ?? true }
}

/// Author avatars from GitHub (for noreply addresses) or Gravatar, cached on disk.
@MainActor @Observable
final class AvatarStore {
    static let shared = AvatarStore()

    private(set) var images: [String: NSImage] = [:]
    @ObservationIgnored private var requested: Set<String> = []
    @ObservationIgnored private let session: URLSession = {
        let cfg = URLSessionConfiguration.default
        let dir = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?.appendingPathComponent("Leviathan/avatars")
        cfg.urlCache = URLCache(memoryCapacity: 8 << 20, diskCapacity: 64 << 20, directory: dir)
        cfg.requestCachePolicy = .returnCacheDataElseLoad
        cfg.httpMaximumConnectionsPerHost = 4
        cfg.timeoutIntervalForRequest = 10
        return URLSession(configuration: cfg)
    }()

    func image(for email: String) -> NSImage? {
        let key = email.lowercased().trimmingCharacters(in: .whitespaces)
        if let img = images[key] { return img }
        guard Prefs.avatars, !key.isEmpty, !requested.contains(key), let url = Self.url(for: key) else { return nil }
        requested.insert(key)
        Task {
            guard let (data, resp) = try? await session.data(from: url),
                  (resp as? HTTPURLResponse)?.statusCode == 200,
                  let img = NSImage(data: data) else { return }
            images[key] = img
        }
        return nil
    }

    func reset() {
        images.removeAll()
        requested.removeAll()
    }

    static func url(for email: String) -> URL? {
        if email.hasSuffix("@users.noreply.github.com") {
            let local = email.split(separator: "@").first.map(String.init) ?? ""
            let parts = local.split(separator: "+")
            if parts.count == 2, Int(parts[0]) != nil {
                return URL(string: "https://avatars.githubusercontent.com/u/\(parts[0])?s=64")
            }
            return URL(string: "https://github.com/\(local).png?size=64")
        }
        let hash = Insecure.MD5.hash(data: Data(email.utf8)).map { String(format: "%02x", $0) }.joined()
        return URL(string: "https://www.gravatar.com/avatar/\(hash)?s=64&d=404")
    }
}

// MARK: - Syntax colors

enum Syntax {
    private static func dynamic(_ light: NSColor, _ dark: NSColor) -> Color {
        Color(nsColor: NSColor(name: nil) { $0.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light })
    }
    private static func rgb(_ r: Int, _ g: Int, _ b: Int) -> NSColor {
        NSColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: 1)
    }

    private static func ns(_ light: NSColor, _ dark: NSColor) -> NSColor {
        NSColor(name: nil) { $0.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light }
    }

    static let nsColors: [Int: NSColor] = [
        1: ns(rgb(93, 108, 121), rgb(127, 140, 152)),   // comment
        2: ns(rgb(196, 26, 22), rgb(252, 106, 93)),     // string
        3: ns(rgb(28, 0, 207), rgb(208, 191, 105)),     // number
        4: ns(rgb(155, 35, 147), rgb(208, 168, 255)),   // constant
        5: ns(rgb(155, 35, 147), rgb(252, 95, 163)),    // keyword
        6: ns(rgb(50, 109, 116), rgb(103, 183, 164)),   // function
        7: ns(rgb(11, 79, 121), rgb(93, 216, 255)),     // type
        8: ns(rgb(170, 13, 145), rgb(252, 95, 163)),    // tag
        9: ns(rgb(100, 56, 32), rgb(253, 143, 63)),     // attribute
    ]
    static let colors: [Int: Color] = nsColors.mapValues { Color(nsColor: $0) }

    static func text(_ spans: [SyntaxSpan]?, plain: String) -> Text {
        guard let spans, Prefs.highlight else { return Text(plain) }
        var out = AttributedString()
        for s in spans {
            var a = AttributedString(s.text.replacingOccurrences(of: "\t", with: "    "))
            if let c = colors[s.cat] { a.foregroundColor = c }
            if s.category == 5 { a.font = .system(size: 12, weight: .semibold, design: .monospaced) }
            out += a
        }
        return Text(out)
    }
}
