//! Design tokens matching the Leviathan SwiftUI macOS app (`Theme.swift`).
//! Dark values are the default; the Mac app's dark surface/panel/accent are the
//! primary visual target for the GPUI client.

/// Window / graph surface (`AppColors.surface` dark).
pub const SURFACE: u32 = 0x18181a;
/// Sidebar, tab bar, inspector chrome (`AppColors.panel` dark).
pub const PANEL: u32 = 0x121212;
/// Hairline separators (~8% white on dark).
pub const LINE: u32 = 0x2a2a2c;
/// Hover wash.
pub const HOVER: u32 = 0x242426;
/// Selected row / control fill (accent at ~16% over surface).
pub const ACTIVE: u32 = 0x2a2438;
/// Primary text.
pub const TEXT: u32 = 0xf4f4f5;
/// Secondary text.
pub const DIM: u32 = 0xa1a1aa;
/// Tertiary / muted.
pub const MUTED: u32 = 0x71717a;
/// Lavender accent (`AppAccent.lavender` dark).
pub const ACCENT: u32 = 0xc4b5fd;
/// Accent used as a solid button fill.
pub const ACCENT_DIM: u32 = 0x6d28d9;
pub const ADDED: u32 = 0x4dbf66;
pub const REMOVED: u32 = 0xe65454;
pub const MODIFIED: u32 = 0xf2a633;
pub const RENAMED: u32 = 0x5999f2;
pub const ADDED_BG: u32 = 0x1a2e22;
pub const REMOVED_BG: u32 = 0x2e1a1a;
pub const HUNK_BG: u32 = 0x221e2e;
pub const WHITE: u32 = 0xffffff;
pub const NODE_INK: u32 = 0x18181a;

/// Graph lane colours (`Palette.lanes`).
pub const LANES: [u32; 8] = [
    0x1cbcdb, 0xed549e, 0xfaba29, 0x59cc6b, 0x9e73f5, 0xfa853d, 0x4d85fa, 0xeb4d4d,
];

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
pub const TOOLBAR_HEIGHT: f32 = 36.;
pub const HEADER_HEIGHT: f32 = 24.;
pub const PILL_HEIGHT: f32 = 20.;
pub const DIFF_ROW: f32 = 18.;

pub fn lane(color: usize) -> u32 {
    LANES[color % LANES.len()]
}

pub fn lane_rgb(color: usize) -> (u8, u8, u8) {
    let c = lane(color);
    (((c >> 16) & 0xff) as u8, ((c >> 8) & 0xff) as u8, (c & 0xff) as u8)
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
        assert_eq!(SURFACE, 0x18181a);
        assert_eq!(PANEL, 0x121212);
        assert_eq!(ACCENT, 0xc4b5fd);
        assert_eq!(LANES[0], 0x1cbcdb);
        assert_eq!(LANES[2], 0xfaba29);
    }

    #[test]
    fn mix_blends_toward_foreground() {
        assert_eq!(mix(0x000000, 0xffffff, 0.0), 0x000000);
        assert_eq!(mix(0x000000, 0xffffff, 1.0), 0xffffff);
        assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
    }

    #[test]
    fn initials_take_first_two_words() {
        assert_eq!(initials("Sander"), "S");
        assert_eq!(initials("semantic-release-bot"), "S");
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials(""), "?");
    }
}
