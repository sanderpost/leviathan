//! Lane-bend geometry matching the macOS graph (`GraphView.swift`).
//! Each elbow is a small rounded corner: `r = min(elbowRadius, legIn/2, legOut/2)`.

/// Cubic handle length for a quarter-circle of radius 1.
pub const ARC_KAPPA: f32 = 0.552_284_8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElbowGeom {
    pub r: f32,
    pub corner: (f32, f32),
    pub arc_from: (f32, f32),
    pub arc_to: (f32, f32),
    pub ctrl_a: (f32, f32),
    pub ctrl_b: (f32, f32),
    pub sharp: bool,
}

pub fn elbow_radius(compact: bool) -> f32 {
    if compact { 3. } else { 4. }
}

/// Returns `None` when the lane stays vertical.
pub fn elbow_geom(ax: f32, ay: f32, bx: f32, by: f32, vertical_first: bool, elbow_radius: f32) -> Option<ElbowGeom> {
    if (ax - bx).abs() < 0.5 {
        return None;
    }
    let (cx, cy) = if vertical_first { (ax, by) } else { (bx, ay) };
    let leg_in = (cx - ax).hypot(cy - ay);
    let leg_out = (bx - cx).hypot(by - cy);
    let r = elbow_radius.min(leg_in / 2.).min(leg_out / 2.);
    if r < 1. {
        return Some(ElbowGeom {
            r, corner: (cx, cy), arc_from: (cx, cy), arc_to: (cx, cy),
            ctrl_a: (cx, cy), ctrl_b: (cx, cy), sharp: true,
        });
    }
    let k = r * ARC_KAPPA;
    if vertical_first {
        let vin = (cy - ay).signum();
        let hout = (bx - cx).signum();
        let arc_from = (ax, cy - vin * r);
        let arc_to = (cx + hout * r, cy);
        Some(ElbowGeom {
            r, corner: (cx, cy), arc_from, arc_to,
            ctrl_a: (arc_from.0, arc_from.1 + vin * k),
            ctrl_b: (arc_to.0 - hout * k, arc_to.1),
            sharp: false,
        })
    } else {
        let hin = (cx - ax).signum();
        let vout = (by - cy).signum();
        let arc_from = (cx - hin * r, ay);
        let arc_to = (cx, cy + vout * r);
        Some(ElbowGeom {
            r, corner: (cx, cy), arc_from, arc_to,
            ctrl_a: (arc_from.0 + hin * k, arc_from.1),
            ctrl_b: (arc_to.0, arc_to.1 - vout * k),
            sharp: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
        (a.0 - b.0).hypot(a.1 - b.1)
    }

    #[test]
    fn elbow_radius_matches_macos_metrics() {
        assert_eq!(elbow_radius(false), 4.);
        assert_eq!(elbow_radius(true), 3.);
    }

    #[test]
    fn straight_lane_has_no_elbow() {
        assert!(elbow_geom(10., 0., 10.2, 14., true, 4.).is_none());
    }

    #[test]
    fn regular_elbow_keeps_small_radius_and_straight_legs() {
        // Half-row 14, one lane 18: r = min(4, 14/2, 18/2) = 4.
        let g = elbow_geom(10., 0., 28., 14., true, elbow_radius(false)).unwrap();
        assert!(!g.sharp);
        assert_eq!(g.r, 4.);
        assert_eq!(g.corner, (10., 14.));
        assert_eq!(g.arc_from, (10., 10.));
        assert_eq!(g.arc_to, (14., 14.));
        assert!(dist(g.arc_from, g.corner) <= 4.01);
        assert!(dist(g.arc_to, g.corner) <= 4.01);
        assert_eq!(g.arc_from.0, 10.);
        assert_eq!(g.arc_to.1, 14.);
        assert!(g.arc_from.1 > 0.);
        assert!(g.arc_to.0 < 28.);
    }

    #[test]
    fn compact_elbow_uses_radius_three() {
        // Compact half-row 11, lane 10: r = min(3, 11/2, 10/2) = 3.
        let g = elbow_geom(8., 11., 18., 22., false, elbow_radius(true)).unwrap();
        assert!(!g.sharp);
        assert_eq!(g.r, 3.);
        assert_eq!(g.corner, (18., 11.));
        assert_eq!(g.arc_from, (15., 11.));
        assert_eq!(g.arc_to, (18., 14.));
    }

    #[test]
    fn short_legs_clamp_radius_and_sharp_corner_when_tiny() {
        let clamped = elbow_geom(0., 0., 6., 5., true, 4.).unwrap();
        assert_eq!(clamped.r, 2.5);
        let sharp = elbow_geom(0., 0., 1.5, 1.5, true, 4.).unwrap();
        assert!(sharp.sharp);
        assert!(sharp.r < 1.);
        assert_eq!(sharp.corner, (0., 1.5));
    }

    #[test]
    fn row_boundary_endpoints_are_exact() {
        let height = 28.;
        let top = elbow_geom(17., 0., 35., height / 2., true, 4.).unwrap();
        let bottom = elbow_geom(35., height / 2., 17., height, false, 4.).unwrap();
        assert_eq!(top.corner.1, height / 2.);
        assert_eq!(bottom.arc_from.1, height / 2.);
        assert_eq!(bottom.corner.1, height / 2.);
    }
}
