//! Responsive commit-list column collapse.
//!
//! Branch/Tag, Graph, SHA and the settings gear keep their preferred widths.
//! Extra loss is taken in order: commit message shrinks, then Date compresses
//! to a short column with an icon header, then Author and Message switch to
//! icon headers and compact widths. Preferred (including user-resized) widths
//! are restored as soon as the table is wide enough again.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderMode {
    Label,
    Icon,
}

#[derive(Clone, Copy, Debug)]
pub struct GraphColumnCollapseInput {
    /// Graph table width, including the trailing column-settings control.
    pub available: f32,
    pub gear: f32,
    pub refs: f32,
    pub graph: f32,
    pub author: f32,
    /// `<= 0` means the message column is flexible.
    pub message: f32,
    pub date: f32,
    pub sha: f32,
    pub show_refs: bool,
    pub show_graph: bool,
    pub show_author: bool,
    pub show_date: bool,
    pub show_sha: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphColumnCollapse {
    pub refs: f32,
    pub graph: f32,
    pub author: f32,
    pub message: f32,
    pub date: f32,
    pub sha: f32,
    pub date_compact: bool,
    pub author_header: HeaderMode,
    pub message_header: HeaderMode,
    pub date_header: HeaderMode,
}

/// Message keeps absorbing until this remaining width, then Date compresses.
pub const MESSAGE_BEFORE_DATE: f32 = 160.0;
/// After Date is compact, Author and Message switch to icons below this width.
pub const MESSAGE_BEFORE_ICONS: f32 = 88.0;
pub const DATE_COMPACT_WIDTH: f32 = 52.0;
pub const AUTHOR_COMPACT_WIDTH: f32 = 56.0;
pub const MESSAGE_COMPACT_WIDTH: f32 = 48.0;
pub const MESSAGE_FLOOR_WIDTH: f32 = 32.0;
pub const DEFAULT_GEAR_WIDTH: f32 = 24.0;

fn shown(show: bool, width: f32) -> f32 {
    if show { width.max(0.0) } else { 0.0 }
}

fn message_width(leftover: f32, message_pref: f32, flexible: bool) -> f32 {
    if flexible || leftover < message_pref {
        leftover.max(0.0)
    } else {
        message_pref
    }
}

/// Collapse graph columns for the current table width.
///
/// `available <= 0` is treated as unmeasured and returns the preferred layout.
pub fn collapse_graph_columns(input: GraphColumnCollapseInput) -> GraphColumnCollapse {
    let refs = shown(input.show_refs, input.refs);
    let graph = shown(input.show_graph, input.graph);
    let sha = shown(input.show_sha, input.sha);
    let gear = input.gear.max(0.0);
    let author_pref = shown(input.show_author, input.author);
    let date_pref = shown(input.show_date, input.date);
    let flexible = input.message <= 0.0;
    let message_pref = if flexible { 0.0 } else { input.message.max(0.0) };

    let wide = GraphColumnCollapse {
        refs,
        graph,
        author: author_pref,
        message: if flexible { 0.0 } else { message_pref },
        date: date_pref,
        sha,
        date_compact: false,
        author_header: HeaderMode::Label,
        message_header: HeaderMode::Label,
        date_header: HeaderMode::Label,
    };

    if input.available <= 0.0 {
        return wide;
    }

    let keep = refs + graph + sha + gear;
    let budget = (input.available - keep).max(0.0);
    let date_compact_w = if input.show_date {
        date_pref.min(DATE_COMPACT_WIDTH)
    } else {
        0.0
    };
    let author_compact_w = if input.show_author {
        author_pref.min(AUTHOR_COMPACT_WIDTH)
    } else {
        0.0
    };

    let leftover_full = budget - author_pref - date_pref;
    let preferred_message_fits = flexible || leftover_full + f32::EPSILON >= message_pref;
    if leftover_full >= MESSAGE_BEFORE_DATE && preferred_message_fits {
        return GraphColumnCollapse {
            message: message_width(leftover_full, message_pref, flexible),
            ..wide
        };
    }

    // Message absorbs overflow while Author and Date stay at preferred widths.
    if leftover_full >= MESSAGE_BEFORE_DATE {
        return GraphColumnCollapse {
            message: leftover_full.max(0.0),
            ..wide
        };
    }

    // Date compresses next. If the date column is hidden, skip straight to the
    // icon stage once the message can no longer stay above MESSAGE_BEFORE_DATE.
    if input.show_date {
        let leftover_date = budget - author_pref - date_compact_w;
        if leftover_date >= MESSAGE_BEFORE_ICONS {
            return GraphColumnCollapse {
                message: message_width(leftover_date, message_pref, flexible),
                date: date_compact_w,
                date_compact: true,
                date_header: HeaderMode::Icon,
                ..wide
            };
        }
    } else if leftover_full >= MESSAGE_BEFORE_ICONS {
        return GraphColumnCollapse {
            message: message_width(leftover_full, message_pref, flexible),
            ..wide
        };
    }

    let leftover_icons = budget - author_compact_w - date_compact_w;
    GraphColumnCollapse {
        author: author_compact_w,
        message: leftover_icons.max(MESSAGE_FLOOR_WIDTH),
        date: date_compact_w,
        date_compact: input.show_date,
        author_header: if input.show_author { HeaderMode::Icon } else { HeaderMode::Label },
        message_header: HeaderMode::Icon,
        date_header: if input.show_date { HeaderMode::Icon } else { HeaderMode::Label },
        ..wide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults(available: f32) -> GraphColumnCollapseInput {
        GraphColumnCollapseInput {
            available,
            gear: DEFAULT_GEAR_WIDTH,
            refs: 190.0,
            graph: 68.0,
            author: 115.0,
            message: 0.0,
            date: 88.0,
            sha: 68.0,
            show_refs: true,
            show_graph: true,
            show_author: true,
            show_date: true,
            show_sha: true,
        }
    }

    fn keep() -> f32 {
        190.0 + 68.0 + 68.0 + DEFAULT_GEAR_WIDTH
    }

    #[test]
    fn unmeasured_width_keeps_preferred_layout() {
        let out = collapse_graph_columns(defaults(0.0));
        assert_eq!(out.author, 115.0);
        assert_eq!(out.date, 88.0);
        assert_eq!(out.refs, 190.0);
        assert_eq!(out.graph, 68.0);
        assert_eq!(out.sha, 68.0);
        assert!(!out.date_compact);
        assert_eq!(out.author_header, HeaderMode::Label);
        assert_eq!(out.message_header, HeaderMode::Label);
        assert_eq!(out.date_header, HeaderMode::Label);
    }

    #[test]
    fn wide_table_keeps_labels_and_lets_message_fill() {
        let available = 920.0;
        let out = collapse_graph_columns(defaults(available));
        assert_eq!(out.refs, 190.0);
        assert_eq!(out.graph, 68.0);
        assert_eq!(out.sha, 68.0);
        assert_eq!(out.author, 115.0);
        assert_eq!(out.date, 88.0);
        assert_eq!(out.message, available - keep() - 115.0 - 88.0);
        assert!(out.message > MESSAGE_BEFORE_DATE);
        assert!(!out.date_compact);
        assert_eq!(out.date_header, HeaderMode::Label);
        assert_eq!(out.author_header, HeaderMode::Label);
        assert_eq!(out.message_header, HeaderMode::Label);
    }

    #[test]
    fn message_absorbs_loss_before_date_compresses() {
        // leftover message is 180: still above the date breakpoint.
        let available = keep() + 115.0 + 88.0 + 180.0;
        let out = collapse_graph_columns(defaults(available));
        assert_eq!(out.message, 180.0);
        assert_eq!(out.date, 88.0);
        assert_eq!(out.author, 115.0);
        assert!(!out.date_compact);
        assert_eq!(out.date_header, HeaderMode::Label);
    }

    #[test]
    fn date_compresses_after_message_hits_breakpoint() {
        let available = keep() + 115.0 + 88.0 + 159.0;
        let out = collapse_graph_columns(defaults(available));
        assert!(out.date_compact);
        assert_eq!(out.date, DATE_COMPACT_WIDTH);
        assert_eq!(out.date_header, HeaderMode::Icon);
        assert_eq!(out.author, 115.0);
        assert_eq!(out.author_header, HeaderMode::Label);
        assert_eq!(out.message_header, HeaderMode::Label);
        assert_eq!(out.refs, 190.0);
        assert_eq!(out.graph, 68.0);
        assert_eq!(out.sha, 68.0);
        assert_eq!(out.message, available - keep() - 115.0 - DATE_COMPACT_WIDTH);
        assert!(out.message >= MESSAGE_BEFORE_ICONS);
    }

    #[test]
    fn narrowest_stage_uses_icon_headers_and_compact_author_message() {
        let available = keep() + 115.0 + DATE_COMPACT_WIDTH + 80.0;
        let out = collapse_graph_columns(defaults(available));
        assert_eq!(out.author, AUTHOR_COMPACT_WIDTH);
        assert_eq!(out.date, DATE_COMPACT_WIDTH);
        assert_eq!(out.author_header, HeaderMode::Icon);
        assert_eq!(out.message_header, HeaderMode::Icon);
        assert_eq!(out.date_header, HeaderMode::Icon);
        assert_eq!(out.refs, 190.0);
        assert_eq!(out.graph, 68.0);
        assert_eq!(out.sha, 68.0);
        assert_eq!(out.message, available - keep() - AUTHOR_COMPACT_WIDTH - DATE_COMPACT_WIDTH);
        assert!(out.message >= MESSAGE_FLOOR_WIDTH);
    }

    #[test]
    fn widening_restores_labels_and_preferred_widths() {
        let narrow = collapse_graph_columns(defaults(keep() + 115.0 + DATE_COMPACT_WIDTH + 80.0));
        assert_eq!(narrow.author_header, HeaderMode::Icon);
        let mid = collapse_graph_columns(defaults(keep() + 115.0 + 88.0 + 159.0));
        assert_eq!(mid.date_header, HeaderMode::Icon);
        assert_eq!(mid.author_header, HeaderMode::Label);
        assert_eq!(mid.author, 115.0);
        let wide = collapse_graph_columns(defaults(920.0));
        assert_eq!(wide.date, 88.0);
        assert_eq!(wide.author, 115.0);
        assert_eq!(wide.date_header, HeaderMode::Label);
        assert_eq!(wide.author_header, HeaderMode::Label);
        assert_eq!(wide.message_header, HeaderMode::Label);
        assert!(!wide.date_compact);
    }

    #[test]
    fn user_resized_widths_are_preferred_until_collapse() {
        let mut input = defaults(1100.0);
        input.author = 200.0;
        input.date = 140.0;
        input.refs = 240.0;
        input.sha = 90.0;
        let wide = collapse_graph_columns(input);
        assert_eq!(wide.author, 200.0);
        assert_eq!(wide.date, 140.0);
        assert_eq!(wide.refs, 240.0);
        assert_eq!(wide.sha, 90.0);
        assert!(!wide.date_compact);

        input.available = 240.0 + 68.0 + 90.0 + DEFAULT_GEAR_WIDTH + 200.0 + 140.0 + 150.0;
        let tight = collapse_graph_columns(input);
        assert!(tight.date_compact);
        assert_eq!(tight.date, DATE_COMPACT_WIDTH);
        assert_eq!(tight.author, 200.0);
        assert_eq!(tight.refs, 240.0);
        assert_eq!(tight.sha, 90.0);
    }

    #[test]
    fn hidden_date_skips_date_compression_and_goes_to_icons() {
        let mut input = defaults(keep() + 115.0 + 100.0);
        input.show_date = false;
        let out = collapse_graph_columns(input);
        assert_eq!(out.date, 0.0);
        assert!(!out.date_compact);
        assert_eq!(out.date_header, HeaderMode::Label);
        // leftover message with preferred author is 100: below the date
        // breakpoint, still above the icon breakpoint, and there is no date
        // column to compress.
        assert_eq!(out.message, 100.0);
        assert_eq!(out.author, 115.0);
        assert_eq!(out.author_header, HeaderMode::Label);
        assert_eq!(out.message_header, HeaderMode::Label);

        input.available = keep() + 115.0 + 80.0;
        let icons = collapse_graph_columns(input);
        assert_eq!(icons.author_header, HeaderMode::Icon);
        assert_eq!(icons.message_header, HeaderMode::Icon);
        assert_eq!(icons.author, AUTHOR_COMPACT_WIDTH);
    }

    #[test]
    fn resized_message_width_is_kept_when_it_fits() {
        let mut input = defaults(920.0);
        input.message = 280.0;
        let out = collapse_graph_columns(input);
        assert_eq!(out.message, 280.0);
        assert_eq!(out.author, 115.0);
        assert_eq!(out.date, 88.0);
        assert!(!out.date_compact);
    }

    #[test]
    fn resized_message_shrinks_before_date_compresses() {
        let mut input = defaults(keep() + 115.0 + 88.0 + 200.0);
        input.message = 360.0;
        let out = collapse_graph_columns(input);
        assert_eq!(out.message, 200.0);
        assert_eq!(out.date, 88.0);
        assert!(!out.date_compact);
    }

    #[test]
    fn refs_graph_and_sha_never_shrink() {
        let out = collapse_graph_columns(defaults(420.0));
        assert_eq!(out.refs, 190.0);
        assert_eq!(out.graph, 68.0);
        assert_eq!(out.sha, 68.0);
        assert_eq!(out.author_header, HeaderMode::Icon);
    }
}
