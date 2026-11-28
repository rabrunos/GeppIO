//! Shared layout limits (`policy.ts`).
use crate::types::{Arrangement, Size, Surface};

/// Clearance between widgets on a separating axis.
pub const GAP: f64 = 10.0;
/// Maximum local travel of a displaced widget during broad search.
pub const MAX_LOCAL_TRAVEL: f64 = 1024.0;
/// Coordinate and world cap.
pub const MAX_COORDINATE: f64 = 100_000.0;
/// Engine widget cap per document and area.
pub const MAX_WIDGETS: usize = 16;

/// The usable limit of a surface: an expanded free area is horizontally unbounded and a
/// vertical stack is vertically unbounded (`surfaceLimit`).
pub fn surface_limit(s: &Surface) -> Size {
    Size {
        width: if s.expanded && s.arrangement == Arrangement::Free {
            MAX_COORDINATE
        } else {
            s.width
        },
        height: if s.arrangement == Arrangement::VerticalStack {
            MAX_COORDINATE
        } else {
            s.height
        },
    }
}
