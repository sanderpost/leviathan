import SwiftUI

enum AppAccent: String, CaseIterable {
    case lavender, emerald, amber, blue, monochrome

    func color(for scheme: ColorScheme) -> Color {
        let pair: (light: Int, dark: Int) = switch self {
        case .lavender: (0x6d28d9, 0xc4b5fd)
        case .emerald: (0x047052, 0x34d399)
        case .amber: (0x92400e, 0xfbbf24)
        case .blue: (0x1d4ed8, 0x60a5fa)
        case .monochrome: (0x18181b, 0xf4f4f5)
        }
        return Color(rgb: scheme == .dark ? pair.dark : pair.light)
    }
}

private extension Color {
    init(rgb: Int) {
        self.init(.sRGB, red: Double(rgb >> 16) / 255, green: Double((rgb >> 8) & 255) / 255, blue: Double(rgb & 255) / 255)
    }
}

struct AppColors: EnvironmentKey {
    static let defaultValue = AppColors(dark: false, highContrast: false)
    let dark: Bool
    let highContrast: Bool

    var surface: Color {
        if highContrast { return dark ? .black : .white }
        return dark ? Color(rgb: 0x18181a) : .white
    }

    var panel: Color {
        if highContrast { return Color(rgb: dark ? 0x27272a : 0xe4e4e7) }
        return Color(rgb: dark ? 0x121212 : 0xf7f7f8)
    }

    var separator: Color { Color.primary.opacity(highContrast ? 0.42 : 0.08) }
}

extension EnvironmentValues {
    var appColors: AppColors {
        get { self[AppColors.self] }
        set { self[AppColors.self] = newValue }
    }
}

struct AppAppearance: ViewModifier {
    @AppStorage("appAccent") private var accent = AppAccent.lavender
    @AppStorage("appTheme") private var theme = AppTheme.system
    @Environment(\.colorScheme) private var scheme
    @Environment(\.colorSchemeContrast) private var contrast

    func body(content: Content) -> some View {
        let colors = AppColors(dark: scheme == .dark, highContrast: theme.isHighContrast || contrast == .increased)
        let color = accent.color(for: scheme)
        content
            .environment(\.appColors, colors)
            .accentColor(color)
            .tint(color)
            .background(colors.panel)
    }
}

enum Palette {
    static let lanes: [Color] = [
        Color(red: 0.11, green: 0.74, blue: 0.86),
        Color(red: 0.93, green: 0.33, blue: 0.62),
        Color(red: 0.98, green: 0.73, blue: 0.16),
        Color(red: 0.35, green: 0.80, blue: 0.42),
        Color(red: 0.62, green: 0.45, blue: 0.96),
        Color(red: 0.98, green: 0.52, blue: 0.24),
        Color(red: 0.30, green: 0.52, blue: 0.98),
        Color(red: 0.92, green: 0.30, blue: 0.30),
    ]
    static let highContrastLanes: [Color] = [
        Color(red: 0.00, green: 0.85, blue: 1.00),
        Color(red: 1.00, green: 0.28, blue: 0.68),
        Color(red: 1.00, green: 0.80, blue: 0.05),
        Color(red: 0.25, green: 0.90, blue: 0.38),
        Color(red: 0.72, green: 0.50, blue: 1.00),
        Color(red: 1.00, green: 0.56, blue: 0.14),
        Color(red: 0.28, green: 0.60, blue: 1.00),
        Color(red: 1.00, green: 0.30, blue: 0.30),
    ]
    static func lane(_ i: Int) -> Color {
        let palette = Prefs.theme.isHighContrast ? highContrastLanes : lanes
        return palette[((i % palette.count) + palette.count) % palette.count]
    }

    static let added = Color(red: 0.30, green: 0.75, blue: 0.40)
    static let removed = Color(red: 0.90, green: 0.33, blue: 0.33)
    static let modified = Color(red: 0.95, green: 0.65, blue: 0.20)
    static let renamed = Color(red: 0.35, green: 0.60, blue: 0.95)
    static let addedBg = Color.green.opacity(0.14)
    static let removedBg = Color.red.opacity(0.14)
    static let hunkBg = Color.accentColor.opacity(0.10)
}

struct StatusIcon: View {
    let status: String

    var body: some View {
        let (sym, color): (String, Color) = switch status {
        case "added": ("plus.square.fill", Palette.added)
        case "untracked": ("plus.square.dashed", Palette.added)
        case "deleted": ("minus.square.fill", Palette.removed)
        case "renamed", "copied": ("arrow.right.square.fill", Palette.renamed)
        case "conflicted": ("exclamationmark.triangle.fill", Palette.removed)
        case "typechange": ("t.square.fill", Palette.renamed)
        default: ("pencil.circle.fill", Palette.modified)
        }
        Image(systemName: sym).foregroundStyle(color).frame(width: 16)
    }
}

struct Avatar: View {
    let name: String
    var email: String? = nil
    var size: CGFloat = 22
    var color: Color { Palette.lane(abs(name.hashValue) % Palette.lanes.count) }

    var body: some View {
        if Prefs.avatars, let email, let img = AvatarStore.shared.image(for: email) {
            Image(nsImage: img).resizable().frame(width: size, height: size).clipShape(Circle())
        } else {
            initials
        }
    }

    private var initials: some View {
        Text(Fmt.initials(name))
            .font(.system(size: size * 0.42, weight: .bold))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(Circle().fill(color.gradient))
    }
}

struct SectionHeader<Trailing: View>: View {
    @Environment(\.appColors) private var colors
    let title: String
    let count: Int?
    @ViewBuilder var trailing: Trailing

    var body: some View {
        HStack(spacing: 6) {
            Text(title).font(.system(size: 11, weight: .semibold)).textCase(.uppercase).foregroundStyle(.secondary)
            if let count { Text("\(count)").font(.system(size: 10, weight: .bold)).padding(.horizontal, 5).padding(.vertical, 1).background(Capsule().fill(.quaternary)) }
            Spacer()
            trailing
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 7)
        .background(colors.panel)
    }
}

struct HoverHighlight: ViewModifier {
    @Environment(\.appColors) private var colors
    @State private var hovering = false
    var selected: Bool

    func body(content: Content) -> some View {
        content
            .background(selected ? Color.accentColor.opacity(0.16) : hovering ? Color.primary.opacity(colors.highContrast ? 0.12 : 0.05) : .clear)
            .overlay {
                if selected {
                    Rectangle().strokeBorder(Color.accentColor, lineWidth: colors.highContrast ? 2 : 1)
                        .allowsHitTesting(false)
                }
            }
            .onHover { hovering = $0 }
    }
}

extension View {
    func rowHighlight(selected: Bool = false) -> some View { modifier(HoverHighlight(selected: selected)) }
}
