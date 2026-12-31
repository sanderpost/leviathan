#![allow(non_snake_case)]
//! Design tokens matching the Leviathan SwiftUI macOS app (`Theme.swift`).
//! Dark values are the default; light and high-contrast palettes share the same
//! token names so the rest of the client can switch themes at runtime.

use std::sync::atomic::{AtomicU8, Ordering};

/// Window / graph surface (`AppColors.surface` dark).
pub const SURFACE_DARK: u32 = 0x18181a;
/// Sidebar, tab bar, inspector chrome (`AppColors.panel` dark).
pub const PANEL_DARK: u32 = 0x121212;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    Dark,
    DarkHighContrast,
    Light,
    LightHighContrast,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Lavender,
    Emerald,
    Amber,
    Blue,
    Monochrome,
}

impl Accent {
    pub fn parse(raw: &str) -> Self {
        match raw {
            "emerald" => Self::Emerald,
            "amber" => Self::Amber,
            "blue" => Self::Blue,
            "monochrome" => Self::Monochrome,
            _ => Self::Lavender,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Lavender => "lavender",
            Self::Emerald => "emerald",
            Self::Amber => "amber",
            Self::Blue => "blue",
            Self::Monochrome => "monochrome",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Lavender => "Lavender",
            Self::Emerald => "Emerald",
            Self::Amber => "Amber",
            Self::Blue => "Blue",
            Self::Monochrome => "Monochrome",
        }
    }

    pub const ALL: [Self; 5] = [Self::Lavender, Self::Emerald, Self::Amber, Self::Blue, Self::Monochrome];

    fn colors(self, dark: bool) -> (u32, u32) {
        let pair = match self {
            Self::Lavender => (0x6d28d9, 0xc4b5fd),
            Self::Emerald => (0x047052, 0x34d399),
            Self::Amber => (0x92400e, 0xfbbf24),
            Self::Blue => (0x1d4ed8, 0x60a5fa),
            Self::Monochrome => (0x18181b, 0xf4f4f5),
        };
        if dark { (pair.1, pair.0) } else { (pair.0, pair.1) }
    }

    /// Swatch colour matching the macOS accent picker for the current appearance.
    pub fn swatch(self, dark: bool) -> u32 {
        self.colors(dark).0
    }
}

impl ThemeKind {
    pub fn parse(raw: &str) -> Self {
        match raw {
            "dark_hc" => Self::DarkHighContrast,
            "light" => Self::Light,
            "light_hc" => Self::LightHighContrast,
            "system" => Self::System,
            _ => Self::Dark,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::DarkHighContrast => "dark_hc",
            Self::Light => "light",
            Self::LightHighContrast => "light_hc",
            Self::System => "system",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::DarkHighContrast => "Dark - High Contrast",
            Self::Light => "Light",
            Self::LightHighContrast => "Light - High Contrast",
            Self::System => "Sync with system",
        }
    }

    pub fn resolved(self) -> Self {
        if self != Self::System { return self; }
        if system_prefers_dark() { Self::Dark } else { Self::Light }
    }

    pub fn is_dark(self) -> bool {
        matches!(self.resolved(), Self::Dark | Self::DarkHighContrast)
    }

    pub fn is_high_contrast(self) -> bool {
        matches!(self, Self::DarkHighContrast | Self::LightHighContrast)
    }

    pub const ALL: [Self; 5] = [Self::Dark, Self::DarkHighContrast, Self::Light, Self::LightHighContrast, Self::System];
}

fn system_prefers_dark() -> bool {
    if let Ok(value) = std::env::var("LEVIATHAN_SYSTEM_THEME") {
        return !value.eq_ignore_ascii_case("light");
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("reg").args([
            "query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme",
        ]).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            if text.contains("0x0") { return true; }
            if text.contains("0x1") { return false; }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(output) = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            if text.contains("prefer-light") { return false; }
            if text.contains("prefer-dark") { return true; }
        }
    }
    true
}

#[derive(Clone, Copy)]
struct Tokens {
    surface: u32,
    panel: u32,
    line: u32,
    hover: u32,
    active: u32,
    text: u32,
    dim: u32,
    muted: u32,
    disabled: u32,
    accent: u32,
    accent_dim: u32,
    added: u32,
    removed: u32,
    modified: u32,
    renamed: u32,
    added_bg: u32,
    removed_bg: u32,
    hunk_bg: u32,
    node_ink: u32,
    /// `NSColor.selectedTextBackgroundColor` for this appearance.
    text_selection: u32,
    lanes: [u32; 8],
}

const DARK: Tokens = Tokens {
    surface: 0x18181a, panel: 0x121212, line: 0x2a2a2c, hover: 0x242426, active: 0x2a2438,
    text: 0xf4f4f5, dim: 0xa1a1aa, muted: 0x71717a, disabled: 0x909098, accent: 0xc4b5fd, accent_dim: 0x6d28d9,
    added: 0x4dbf66, removed: 0xe65454, modified: 0xf2a633, renamed: 0x5999f2,
    added_bg: 0x1a2e22, removed_bg: 0x2e1a1a, hunk_bg: 0x221e2e, node_ink: 0x18181a,
    text_selection: 0x3f638b,
    lanes: [0x1cbcdb, 0xed549e, 0xfaba29, 0x59cc6b, 0x9e73f5, 0xfa853d, 0x4d85fa, 0xeb4d4d],
};

const DARK_HC: Tokens = Tokens {
    surface: 0x000000, panel: 0x27272a, line: 0x6b6b70, hover: 0x3f3f46, active: 0x3b3358,
    text: 0xffffff, dim: 0xe4e4e7, muted: 0xd4d4d8, disabled: 0xa8a8b0, accent: 0xd8ccff, accent_dim: 0x7c3aed,
    added: 0x3ee06a, removed: 0xff5a5a, modified: 0xffc14d, renamed: 0x6eb0ff,
    added_bg: 0x0d3b1c, removed_bg: 0x3b0d0d, hunk_bg: 0x2a2440, node_ink: 0x000000,
    text_selection: 0x3f638b,
    lanes: [0x00d9ff, 0xff47ad, 0xffcc0d, 0x40e661, 0xb880ff, 0xff8f24, 0x4799ff, 0xff4d4d],
};

const LIGHT: Tokens = Tokens {
    surface: 0xffffff, panel: 0xf7f7f8, line: 0xe4e4e7, hover: 0xeeeef0, active: 0xefeafc,
    text: 0x18181b, dim: 0x52525b, muted: 0x71717a, disabled: 0x6a6a72, accent: 0x6d28d9, accent_dim: 0x5b21b6,
    added: 0x15803d, removed: 0xdc2626, modified: 0xd97706, renamed: 0x2563eb,
    added_bg: 0xe8f6ec, removed_bg: 0xfdecec, hunk_bg: 0xf3eefe, node_ink: 0xffffff,
    text_selection: 0xb3d7ff,
    lanes: [0x1cbcdb, 0xed549e, 0xfaba29, 0x59cc6b, 0x9e73f5, 0xfa853d, 0x4d85fa, 0xeb4d4d],
};

const LIGHT_HC: Tokens = Tokens {
    surface: 0xffffff, panel: 0xe4e4e7, line: 0x3f3f46, hover: 0xd4d4d8, active: 0xddd6fe,
    text: 0x09090b, dim: 0x27272a, muted: 0x3f3f46, disabled: 0x4a4a52, accent: 0x5b21b6, accent_dim: 0x4c1d95,
    added: 0x166534, removed: 0xb91c1c, modified: 0xb45309, renamed: 0x1d4ed8,
    added_bg: 0xdcfce7, removed_bg: 0xfee2e2, hunk_bg: 0xede9fe, node_ink: 0xffffff,
    text_selection: 0xb3d7ff,
    lanes: [0x00d9ff, 0xff47ad, 0xffcc0d, 0x40e661, 0xb880ff, 0xff8f24, 0x4799ff, 0xff4d4d],
};

static KIND: AtomicU8 = AtomicU8::new(0);
static ACCENT_KIND: AtomicU8 = AtomicU8::new(0);

fn tokens() -> Tokens {
    let mut tokens = match KIND.load(Ordering::Relaxed) {
        1 => DARK_HC,
        2 => LIGHT,
        3 => LIGHT_HC,
        _ => DARK,
    };
    let accent = match ACCENT_KIND.load(Ordering::Relaxed) {
        1 => Accent::Emerald,
        2 => Accent::Amber,
        3 => Accent::Blue,
        4 => Accent::Monochrome,
        _ => Accent::Lavender,
    };
    let (main, dim) = accent.colors(tokens.surface < 0x808080);
    tokens.accent = main;
    tokens.accent_dim = dim;
    tokens
}

pub fn set_theme(kind: ThemeKind) {
    KIND.store(match kind.resolved() {
        ThemeKind::Dark => 0,
        ThemeKind::DarkHighContrast => 1,
        ThemeKind::Light => 2,
        ThemeKind::LightHighContrast => 3,
        ThemeKind::System => 0,
    }, Ordering::Relaxed);
}

pub fn set_accent(accent: Accent) {
    ACCENT_KIND.store(match accent {
        Accent::Lavender => 0,
        Accent::Emerald => 1,
        Accent::Amber => 2,
        Accent::Blue => 3,
        Accent::Monochrome => 4,
    }, Ordering::Relaxed);
}

pub fn theme_kind() -> ThemeKind {
    match KIND.load(Ordering::Relaxed) {
        1 => ThemeKind::DarkHighContrast,
        2 => ThemeKind::Light,
        3 => ThemeKind::LightHighContrast,
        _ => ThemeKind::Dark,
    }
}

pub fn SURFACE() -> u32 { tokens().surface }
pub fn PANEL() -> u32 { tokens().panel }
pub fn LINE() -> u32 { tokens().line }
pub fn HOVER() -> u32 { tokens().hover }
pub fn ACTIVE() -> u32 { tokens().active }
pub fn TEXT() -> u32 { tokens().text }
pub fn DIM() -> u32 { tokens().dim }
pub fn MUTED() -> u32 { tokens().muted }
/// Disabled control text and icons. Readable against chrome, distinct from enabled TEXT/DIM.
pub fn DISABLED() -> u32 { tokens().disabled }
pub fn ACCENT() -> u32 { tokens().accent }
pub fn ACCENT_DIM() -> u32 { tokens().accent_dim }
pub fn ADDED() -> u32 { tokens().added }
pub fn REMOVED() -> u32 { tokens().removed }
pub fn MODIFIED() -> u32 { tokens().modified }
pub fn RENAMED() -> u32 { tokens().renamed }
pub fn ADDED_BG() -> u32 { tokens().added_bg }
pub fn REMOVED_BG() -> u32 { tokens().removed_bg }
pub fn HUNK_BG() -> u32 { tokens().hunk_bg }
pub fn NODE_INK() -> u32 { tokens().node_ink }
/// Diff/code text selection fill matching macOS `NSColor.selectedTextBackgroundColor`.
pub fn TEXT_SELECTION() -> u32 { tokens().text_selection }
pub const WHITE: u32 = 0xffffff;

pub const MERGE_A: u32 = 0x15a0bf;
pub const MERGE_B: u32 = 0xf2ca33;
pub const MERGE_UNRESOLVED: u32 = 0xa8389f;

pub const ROW_HEIGHT: f32 = 28.;
pub const COMPACT_ROW: f32 = 22.;
pub const LANE_WIDTH: f32 = 18.;
pub const COMPACT_LANE: f32 = 10.;
pub const GRAPH_INSET: f32 = 8.;
pub const NODE_RADIUS: f32 = 9.;
pub const COMPACT_NODE: f32 = 3.5;
pub const SIDEBAR_WIDTH: f32 = 250.;
pub const INSPECTOR_WIDTH: f32 = 340.;
pub const TAB_HEIGHT: f32 = 30.;
pub const MENU_HEIGHT: f32 = 28.;
pub const TOOLBAR_HEIGHT: f32 = 40.;
pub const HEADER_HEIGHT: f32 = 24.;
pub const PILL_HEIGHT: f32 = 20.;
pub const DIFF_ROW: f32 = 18.;

pub fn lane(color: usize) -> u32 {
    let lanes = tokens().lanes;
    lanes[color % lanes.len()]
}

pub fn lane_rgb(color: usize) -> (u8, u8, u8) {
    let c = lane(color);
    (((c >> 16) & 0xff) as u8, ((c >> 8) & 0xff) as u8, (c & 0xff) as u8)
}

/// Fill used behind a selected graph row. Painted before the row content.
pub fn selection_fill() -> u32 {
    mix(SURFACE(), ACCENT(), 0.22)
}

/// Fill used behind the selected WIP row.
pub fn wip_selection_fill() -> u32 {
    mix(SURFACE(), ACCENT(), 0.16)
}

fn channel_lum(c: u32) -> f32 {
    let c = c as f32 / 255.;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// WCAG contrast ratio between two `0xRRGGBB` colours.
pub fn contrast_ratio(a: u32, b: u32) -> f32 {
    let lum = |rgb: u32| {
        0.2126 * channel_lum((rgb >> 16) & 0xff)
            + 0.7152 * channel_lum((rgb >> 8) & 0xff)
            + 0.0722 * channel_lum(rgb & 0xff)
    };
    let (l1, l2) = (lum(a), lum(b));
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Mix `fg` over `bg` at `alpha` (0–1). Used for lane bands and selection fills.
pub fn mix(bg: u32, fg: u32, alpha: f32) -> u32 {
    let ch = |shift: u32| {
        let b = ((bg >> shift) & 0xff) as f32;
        let f = ((fg >> shift) & 0xff) as f32;
        (b + (f - b) * alpha).round().clamp(0., 255.) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

pub fn initials(name: &str) -> String {
    let mut chars = name.split_whitespace().filter_map(|p| p.chars().next());
    let a = chars.next();
    let b = chars.next();
    match (a, b) {
        (Some(a), Some(b)) => format!("{}{}", a.to_uppercase(), b.to_uppercase()),
        (Some(a), None) => a.to_uppercase().to_string(),
        _ => "?".into(),
    }
}

pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

pub fn directory(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(i) => &path[..=i],
        None => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_match_macos_dark_theme() {
        set_theme(ThemeKind::Dark);
        assert_eq!(SURFACE(), 0x18181a);
        assert_eq!(PANEL(), 0x121212);
        assert_eq!(ACCENT(), 0xc4b5fd);
        assert_eq!(TEXT_SELECTION(), 0x3f638b);
        assert_eq!(lane(0), 0x1cbcdb);
        assert_eq!(lane(2), 0xfaba29);
    }

    #[test]
    fn light_and_high_contrast_tokens_differ() {
        set_theme(ThemeKind::Light);
        assert_eq!(SURFACE(), 0xffffff);
        assert_eq!(TEXT(), 0x18181b);
        assert_eq!(TEXT_SELECTION(), 0xb3d7ff);
        set_theme(ThemeKind::DarkHighContrast);
        assert_eq!(SURFACE(), 0x000000);
        assert_eq!(lane(0), 0x00d9ff);
        set_theme(ThemeKind::Dark);
    }

    #[test]
    fn mix_blends_toward_foreground() {
        assert_eq!(mix(0x000000, 0xffffff, 0.0), 0x000000);
        assert_eq!(mix(0x000000, 0xffffff, 1.0), 0xffffff);
        assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
    }

    #[test]
    fn selected_row_text_contrasts_in_every_theme() {
        for kind in ThemeKind::ALL {
            set_theme(kind);
            let fill = selection_fill();
            let wip = wip_selection_fill();
            assert!(contrast_ratio(TEXT(), fill) >= 4.5, "{kind:?} message on selection");
            assert!(contrast_ratio(TEXT(), wip) >= 4.5, "{kind:?} WIP label on selection");
            assert!(contrast_ratio(TEXT(), HOVER()) >= 4.5, "{kind:?} text on hover");
            assert!(contrast_ratio(DIM(), HOVER()) >= 3.0, "{kind:?} secondary text on hover");
            assert!(contrast_ratio(DISABLED(), SURFACE()) >= 3.0, "{kind:?} disabled text on surface");
            assert!(contrast_ratio(DISABLED(), PANEL()) >= 3.0, "{kind:?} disabled text on panel");
            assert!(contrast_ratio(DISABLED(), HOVER()) >= 3.0, "{kind:?} disabled text on hover");
            assert_ne!(DISABLED(), TEXT(), "{kind:?} disabled matches enabled text");
            assert_ne!(DISABLED(), DIM(), "{kind:?} disabled matches secondary text");
            assert!(contrast_ratio(TEXT(), TEXT_SELECTION()) >= 4.5, "{kind:?} code text on diff selection");
        }
        set_theme(ThemeKind::Dark);
    }

    #[test]
    fn text_selection_matches_macos_selected_text_background() {
        set_theme(ThemeKind::Dark);
        assert_eq!(TEXT_SELECTION(), 0x3f638b);
        set_theme(ThemeKind::DarkHighContrast);
        assert_eq!(TEXT_SELECTION(), 0x3f638b);
        set_theme(ThemeKind::Light);
        assert_eq!(TEXT_SELECTION(), 0xb3d7ff);
        set_theme(ThemeKind::LightHighContrast);
        assert_eq!(TEXT_SELECTION(), 0xb3d7ff);
        set_theme(ThemeKind::Dark);
    }

    #[test]
    fn initials_take_first_two_words() {
        assert_eq!(initials("Sander"), "S");
        assert_eq!(initials("semantic-release-bot"), "S");
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials(""), "?");
    }
}
