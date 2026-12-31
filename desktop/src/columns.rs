//! Graph column order, visibility and widths, persisted like the Mac app.
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphCol {
    Refs,
    Graph,
    Author,
    Message,
    Date,
    Sha,
}

impl GraphCol {
    pub fn id(self) -> &'static str {
        match self {
            Self::Refs => "refs",
            Self::Graph => "graph",
            Self::Author => "author",
            Self::Message => "message",
            Self::Date => "date",
            Self::Sha => "sha",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Refs => "BRANCH / TAG",
            Self::Graph => "GRAPH",
            Self::Author => "AUTHOR",
            Self::Message => "COMMIT MESSAGE",
            Self::Date => "DATE",
            Self::Sha => "SHA",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Some(match raw {
            "refs" => Self::Refs,
            "graph" => Self::Graph,
            "author" => Self::Author,
            "message" => Self::Message,
            "date" => Self::Date,
            "sha" => Self::Sha,
            _ => return None,
        })
    }

    pub const DEFAULT_ORDER: [Self; 6] = [
        Self::Refs, Self::Graph, Self::Author, Self::Message, Self::Date, Self::Sha,
    ];
}

#[derive(Clone, Debug)]
pub struct GraphLayout {
    pub order: Vec<GraphCol>,
    pub refs: f32,
    pub graph: f32,
    pub author: f32,
    pub message: f32,
    pub date: f32,
    pub sha: f32,
    pub show_refs: bool,
    pub show_graph: bool,
    pub show_author: bool,
    pub show_date: bool,
    pub show_sha: bool,
    pub compact: bool,
}

impl Default for GraphLayout {
    fn default() -> Self {
        Self {
            order: GraphCol::DEFAULT_ORDER.to_vec(),
            refs: 190., graph: 0., author: 115., message: 0., date: 88., sha: 68.,
            show_refs: true, show_graph: true, show_author: true, show_date: false, show_sha: true, compact: false,
        }
    }
}

impl GraphLayout {
    pub fn visible(&self) -> Vec<GraphCol> {
        self.order.iter().copied().filter(|c| self.is_visible(*c)).collect()
    }

    pub fn is_visible(&self, col: GraphCol) -> bool {
        match col {
            GraphCol::Refs => self.show_refs,
            GraphCol::Graph => self.show_graph,
            GraphCol::Message => true,
            GraphCol::Author => self.show_author,
            GraphCol::Date => self.show_date,
            GraphCol::Sha => self.show_sha,
        }
    }

    pub fn width(&self, col: GraphCol, auto_graph: f32) -> Option<f32> {
        Some(match col {
            GraphCol::Refs => self.refs,
            GraphCol::Graph => if self.graph > 0. { self.graph } else { auto_graph },
            GraphCol::Author => self.author,
            GraphCol::Date => self.date,
            GraphCol::Sha => self.sha,
            GraphCol::Message => if self.message > 0. { self.message } else { return None },
        })
    }

    pub fn collapse(&self, available: f32, auto_graph: f32, show_graph: bool) -> leviathan_core::graph_layout::GraphColumnCollapse {
        leviathan_core::graph_layout::collapse_graph_columns(leviathan_core::graph_layout::GraphColumnCollapseInput {
            available,
            gear: leviathan_core::graph_layout::DEFAULT_GEAR_WIDTH,
            refs: self.refs,
            graph: if self.graph > 0. { self.graph } else { auto_graph },
            author: self.author,
            message: self.message,
            date: self.date,
            sha: self.sha,
            show_refs: self.show_refs,
            show_graph,
            show_author: self.show_author,
            show_date: self.show_date,
            show_sha: self.show_sha,
        })
    }

    /// Preferred layout with collapsed display widths applied. User-resized
    /// values stay in `self`; this copy is for painting only.
    pub fn display(&self, available: f32, auto_graph: f32, show_graph: bool) -> Self {
        let collapsed = self.collapse(available, auto_graph, show_graph);
        let mut layout = self.clone();
        layout.refs = collapsed.refs;
        if layout.graph > 0. || collapsed.graph > 0. {
            layout.graph = collapsed.graph;
        }
        layout.author = collapsed.author;
        layout.date = collapsed.date;
        layout.sha = collapsed.sha;
        if available > 0. {
            layout.message = collapsed.message;
        }
        layout
    }

    pub fn set_width(&mut self, col: GraphCol, width: f32) {
        let (min, max) = match col {
            GraphCol::Refs => (80., 420.),
            GraphCol::Graph => (64., 520.),
            GraphCol::Author => (60., 260.),
            GraphCol::Date => (60., 180.),
            GraphCol::Sha => (54., 120.),
            GraphCol::Message => (80., 900.),
        };
        let w = width.clamp(min, max);
        match col {
            GraphCol::Refs => self.refs = w,
            GraphCol::Graph => self.graph = w,
            GraphCol::Author => self.author = w,
            GraphCol::Date => self.date = w,
            GraphCol::Sha => self.sha = w,
            GraphCol::Message => self.message = w,
        }
    }

    pub fn move_before(&mut self, source: GraphCol, target: GraphCol) {
        if source == target { return; }
        let Some(from) = self.order.iter().position(|c| *c == source) else { return };
        self.order.remove(from);
        let to = self.order.iter().position(|c| *c == target).unwrap_or(self.order.len());
        self.order.insert(to, source);
    }

    pub fn reset(&mut self, compact: bool) {
        *self = Self::default();
        self.compact = compact;
        if compact {
            self.refs = 150.;
            self.author = 90.;
            self.show_date = false;
        }
    }
}

fn file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Leviathan").join("desktop").join("columns"))
}

pub fn parse(text: &str) -> GraphLayout {
    let mut layout = GraphLayout::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k.trim() {
            "order" => {
                let mut order: Vec<_> = v.split(',').filter_map(GraphCol::parse).collect();
                for col in GraphCol::DEFAULT_ORDER {
                    if !order.contains(&col) { order.push(col); }
                }
                if !order.is_empty() { layout.order = order; }
            }
            "refs" => layout.refs = v.trim().parse().unwrap_or(layout.refs),
            "graph" => layout.graph = v.trim().parse().unwrap_or(layout.graph),
            "author" => layout.author = v.trim().parse().unwrap_or(layout.author),
            "message" => layout.message = v.trim().parse().unwrap_or(layout.message),
            "date" => layout.date = v.trim().parse().unwrap_or(layout.date),
            "sha" => layout.sha = v.trim().parse().unwrap_or(layout.sha),
            "show_refs" => layout.show_refs = v.trim() != "0",
            "show_graph" => layout.show_graph = v.trim() != "0",
            "compact" => layout.compact = v.trim() == "1",
            "show_author" => layout.show_author = v.trim() != "0",
            "show_date" => layout.show_date = v.trim() == "1",
            "show_sha" => layout.show_sha = v.trim() != "0",
            _ => {}
        }
    }
    layout
}

pub fn load() -> GraphLayout {
    let Some(text) = file().and_then(|p| fs::read_to_string(p).ok()) else { return GraphLayout::default() };
    parse(&text)
}

pub fn serialize(layout: &GraphLayout) -> String {
    let order = layout.order.iter().map(|c| c.id()).collect::<Vec<_>>().join(",");
    format!(
        "order={order}\nrefs={}\ngraph={}\nauthor={}\nmessage={}\ndate={}\nsha={}\nshow_refs={}\nshow_graph={}\nshow_author={}\nshow_date={}\nshow_sha={}\ncompact={}\n",
        layout.refs, layout.graph, layout.author, layout.message, layout.date, layout.sha,
        layout.show_refs as u8, layout.show_graph as u8, layout.show_author as u8, layout.show_date as u8, layout.show_sha as u8,
        layout.compact as u8,
    )
}

pub fn save(layout: &GraphLayout) {
    let Some(path) = file() else { return };
    if let Some(dir) = path.parent() { let _ = fs::create_dir_all(dir); }
    let _ = fs::write(path, serialize(layout));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorder_moves_column_before_target() {
        let mut layout = GraphLayout::default();
        layout.move_before(GraphCol::Sha, GraphCol::Author);
        assert_eq!(layout.order[2], GraphCol::Sha);
        assert_eq!(layout.order[3], GraphCol::Author);
    }

    #[test]
    fn message_column_stays_flexible_until_resized() {
        let mut layout = GraphLayout::default();
        assert!(layout.width(GraphCol::Message, 80.).is_none());
        assert_eq!(layout.width(GraphCol::Graph, 68.), Some(68.));
        layout.set_width(GraphCol::Message, 320.);
        assert_eq!(layout.width(GraphCol::Message, 80.), Some(320.));
    }

    #[test]
    fn widths_clamp_to_mac_ranges() {
        let mut layout = GraphLayout::default();
        layout.set_width(GraphCol::Sha, 10.);
        assert_eq!(layout.sha, 54.);
        layout.set_width(GraphCol::Refs, 900.);
        assert_eq!(layout.refs, 420.);
        layout.set_width(GraphCol::Graph, 10.);
        assert_eq!(layout.graph, 64.);
        layout.set_width(GraphCol::Graph, 900.);
        assert_eq!(layout.graph, 520.);
        layout.set_width(GraphCol::Message, 20.);
        assert_eq!(layout.message, 80.);
        layout.set_width(GraphCol::Author, 400.);
        assert_eq!(layout.author, 260.);
        layout.set_width(GraphCol::Date, 10.);
        assert_eq!(layout.date, 60.);
    }

    #[test]
    fn widths_round_trip_through_saved_text() {
        let mut layout = GraphLayout::default();
        layout.set_width(GraphCol::Refs, 240.);
        layout.set_width(GraphCol::Graph, 160.);
        layout.set_width(GraphCol::Author, 140.);
        layout.set_width(GraphCol::Message, 300.);
        layout.set_width(GraphCol::Date, 100.);
        layout.set_width(GraphCol::Sha, 90.);
        layout.show_date = true;
        let loaded = parse(&serialize(&layout));
        assert_eq!(loaded.refs, 240.);
        assert_eq!(loaded.graph, 160.);
        assert_eq!(loaded.author, 140.);
        assert_eq!(loaded.message, 300.);
        assert_eq!(loaded.date, 100.);
        assert_eq!(loaded.sha, 90.);
        assert!(loaded.show_date);
        assert_eq!(loaded.width(GraphCol::Message, 68.), Some(300.));
    }

    #[test]
    fn reset_restores_visibility_order_and_widths() {
        let mut layout = GraphLayout::default();
        layout.show_graph = false;
        layout.show_sha = false;
        layout.compact = true;
        layout.graph = 200.;
        layout.move_before(GraphCol::Sha, GraphCol::Refs);
        layout.reset(false);
        assert!(layout.show_graph && layout.show_refs && layout.show_sha);
        assert!(!layout.compact);
        assert_eq!(layout.graph, 0.);
        assert_eq!(layout.order, GraphCol::DEFAULT_ORDER);
    }

    #[test]
    fn selection_and_tint_start_at_the_commit_node() {
        let layout = GraphLayout::default();
        let auto = 68.;
        let start = selection_start_x(&layout, 0, false, auto, 320.);
        assert_eq!(start, layout.refs + super::lane_center(0, false));
        assert_eq!(tint_start_x(&layout, 0, false, auto), start);
        assert!(start > layout.refs);
        let lane1 = selection_start_x(&layout, 1, false, auto, 320.);
        assert_eq!(lane1, layout.refs + super::lane_center(1, false));
    }

    #[test]
    fn display_layout_uses_collapsed_widths_without_mutating_preferred() {
        let mut layout = GraphLayout::default();
        layout.show_date = true;
        layout.author = 200.;
        let preferred_author = layout.author;
        let display = layout.display(520., 68., true);
        assert_eq!(layout.author, preferred_author);
        assert_eq!(display.refs, layout.refs);
        assert_eq!(display.sha, layout.sha);
        assert!(display.author <= preferred_author);
        assert!(display.message > 0.);
        let wide = layout.display(1100., 68., true);
        assert_eq!(wide.author, 200.);
        assert_eq!(wide.date, layout.date);
    }

    #[test]
    fn hidden_graph_skips_the_branch_tag_column() {
        let mut layout = GraphLayout::default();
        layout.show_graph = false;
        assert_eq!(selection_start_x(&layout, 0, false, 68., 320.), layout.refs);
        layout.show_refs = false;
        assert_eq!(selection_start_x(&layout, 0, false, 68., 320.), 0.);
    }
}

fn lane_center(column: usize, compact: bool) -> f32 {
    let width = if compact { crate::theme::COMPACT_LANE } else { crate::theme::LANE_WIDTH };
    crate::theme::GRAPH_INSET + width * column as f32 + width / 2.
}

/// Mac `bandStartX`: tint starts at the commit-node center. A flexible column
/// before the graph makes the Mac band start at the row's left edge.
pub fn tint_start_x(layout: &GraphLayout, column: usize, compact: bool, auto_graph: f32) -> f32 {
    if !layout.show_graph { return 0.; }
    let mut x = 0.;
    for col in layout.visible() {
        if col == GraphCol::Graph {
            return x + lane_center(column, compact);
        }
        match layout.width(col, auto_graph) {
            Some(width) => x += width,
            None => return 0.,
        }
    }
    0.
}

/// Mac `selectionHighlightStartX`: skip Branch/Tag and begin at the commit-node
/// center when the graph column is visible.
pub fn selection_start_x(layout: &GraphLayout, column: usize, compact: bool, auto_graph: f32, message_width: f32) -> f32 {
    if layout.show_graph {
        let mut x = 0.;
        for col in layout.visible() {
            if col == GraphCol::Graph {
                return x + lane_center(column, compact);
            }
            x += layout.width(col, auto_graph).unwrap_or_else(|| message_width.max(80.));
        }
    }
    if layout.show_refs && layout.visible().first() == Some(&GraphCol::Refs) {
        layout.refs
    } else {
        0.
    }
}
