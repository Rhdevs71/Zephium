//! When a pointer is at, or plainly heading for, the window edge where a
//! hidden sidebar waits: left, right, or the top tab strip. Each platform
//! reads the pointer its own way and asks the same question of it.

/// Within this of the window edge the pointer is at it: the gutter
/// before the page and a hair of the page's own edge.
const REACH: f64 = 10.0;
/// Further in, a pointer moving fast enough to cross the edge within the
/// next couple of moves is taken as already there, so the column is on its
/// way before the pointer lands.
const APPROACH: f64 = 56.0;
const LEAD: f64 = 2.0;
/// How far past the reach the pointer is still at the edge once there.
const LEAVE: f64 = 8.0;

/// Whether a pointer `distance` from its nearest window edge, whose
/// distance last changed by `step`, is at that edge. Once
/// there, it stays until it is a little way into the page, so a pointer
/// resting on the boundary does not flicker the column; any further and a
/// return to the edge would not be seen as one.
/// Which edge the hidden chrome waits at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeSide {
    #[default]
    Left,
    Right,
    Top,
}

impl EdgeSide {
    pub fn from_layout(sidebar_right: bool, top_tabs: bool) -> Self {
        if top_tabs {
            Self::Top
        } else if sidebar_right {
            Self::Right
        } else {
            Self::Left
        }
    }
}

/// The pointer's distance from the edge the chrome waits at, in top-left
/// window coordinates, less the floating-window margin: the card stands
/// that far in, so its edge is where the pointer is asked for.
pub fn edge_distance(side: EdgeSide, x: f64, y: f64, width: f64, height: f64, inset: f64) -> f64 {
    let raw = match side {
        EdgeSide::Left => x,
        EdgeSide::Right => width - x,
        EdgeSide::Top => y,
    };
    let _ = height;
    (raw - inset).max(0.0)
}

/// How far in from that edge the card the chrome comes out as reaches.
pub fn card_reach(side: EdgeSide, column_width: f64) -> f64 {
    use basunanda_core::layout::{HIDDEN_CARD_INSET, TOP_STRIP_HEIGHT};
    match side {
        EdgeSide::Top => TOP_STRIP_HEIGHT + HIDDEN_CARD_INSET,
        _ => column_width + 3.0 * HIDDEN_CARD_INSET,
    }
}

pub fn at_edge(distance: f64, step: f64, near: bool) -> bool {
    if near && distance <= REACH + LEAVE {
        return true;
    }
    distance <= REACH || (distance < APPROACH && step < 0.0 && distance + step * LEAD <= 0.0)
}

#[cfg(test)]
mod tests {
    use super::{at_edge, card_reach, edge_distance, EdgeSide};

    #[test]
    fn the_edge_is_reached_or_about_to_be() {
        assert!(at_edge(0.0, 0.0, false));
        assert!(at_edge(10.0, 3.0, false));
        assert!(!at_edge(30.0, 0.0, false));
        // Fast toward the edge: there within two moves.
        assert!(at_edge(40.0, -24.0, false));
        // Slowly toward it, or away from it, is not yet.
        assert!(!at_edge(40.0, -6.0, false));
        assert!(!at_edge(40.0, 24.0, false));
        // Once there, resting just inside keeps it; further in lets it go,
        // so coming back to the edge is seen again.
        assert!(at_edge(16.0, 0.0, true));
        assert!(!at_edge(30.0, 0.0, true));
        assert!(at_edge(4.0, 0.0, false));
    }

    #[test]
    fn distance_is_measured_from_the_side_the_chrome_waits_at() {
        assert_eq!(
            edge_distance(EdgeSide::Left, 5.0, 400.0, 1200.0, 800.0, 0.0),
            5.0
        );
        assert_eq!(
            edge_distance(EdgeSide::Right, 1195.0, 400.0, 1200.0, 800.0, 0.0),
            5.0
        );
        assert_eq!(
            edge_distance(EdgeSide::Right, 5.0, 400.0, 1200.0, 800.0, 0.0),
            1195.0
        );
        assert_eq!(
            edge_distance(EdgeSide::Top, 600.0, 5.0, 1200.0, 800.0, 0.0),
            5.0
        );
        // A floating margin moves the asked-for edge in with the card.
        assert_eq!(
            edge_distance(EdgeSide::Left, 39.0, 0.0, 1200.0, 800.0, 34.0),
            5.0
        );
        assert_eq!(
            edge_distance(EdgeSide::Top, 0.0, 20.0, 1200.0, 800.0, 34.0),
            0.0
        );
        assert_eq!(EdgeSide::from_layout(true, false), EdgeSide::Right);
        assert_eq!(EdgeSide::from_layout(true, true), EdgeSide::Top);
        assert!(card_reach(EdgeSide::Top, 240.0) < card_reach(EdgeSide::Left, 240.0));
    }
}
