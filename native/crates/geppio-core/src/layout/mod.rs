//! GeppIO's continuous CSS-pixel widget layout, ported from `src/geppio-runtime/src/layout/`:
//! constraints, clearance, candidate rectangles, bounded reflow and alignment. The
//! calculation itself is the region-free GeppUI Board ([`geppui_board`]); this module adds
//! the three regions and solves each one as a board area (Main free, Sidebar a vertical
//! stack, Bottom a horizontal stack). Every operation repeats the reference's f64
//! arithmetic in the same order.
#![warn(missing_docs)]
pub mod alignment;
mod area;
pub mod geometry;
pub mod reflow;
pub mod types;

pub use alignment::{
    ALIGNMENT_ENTER, ALIGNMENT_EXIT, AlignedGesture, AlignmentCandidate, AlignmentGuide,
    AlignmentLocks, GuideKind, aligned_gesture, aligned_move, alignment_candidates,
    resolve_alignment,
};
pub use geometry::{
    EPSILON, allows_resize, candidate, clamp, collides, distance, same, settle_placements,
    too_close, valid_layout, valid_rect,
};
pub use reflow::{BlockReason, Budget, ReflowResult, Status, reflow};
pub use types::*;

/// Shared policy constants (`policy.ts`): the board's limits plus GeppIO's own.
pub mod policy {
    use super::area;
    use super::types::{Size, Surface};

    pub use geppui_board::policy::{GAP, MAX_COORDINATE, MAX_LOCAL_TRAVEL, MAX_WIDGETS};

    /// Sidebar inner inset.
    pub const INSET: f64 = 15.0;
    /// Individual dimension cap.
    pub const MAX_SIZE: f64 = 4096.0;
    /// Input byte cap (64 KiB).
    pub const MAX_BYTES: usize = 64 * 1024;

    /// The usable limit of a surface: expanded Main is horizontally unbounded and the
    /// Sidebar is vertically unbounded (`surfaceLimit`).
    pub fn surface_limit(s: &Surface) -> Size {
        geppui_board::policy::surface_limit(&area::surface(s))
    }
}
