//! GeppUI Board: the pure Rust layout calculation of a board of widgets in CSS pixels.
//!
//! An area holds placed widget frames and has an [`Arrangement`]: free placement on both
//! axes, a vertical stack or a horizontal stack. The board computes clearance, validity,
//! candidate rectangles, bounded reflow and alignment guides for one area at a time. It
//! knows nothing about the host's areas, persistence or presentation: the host maps its own
//! areas onto arrangements and marks which placements and constraints belong to the area
//! being solved.
//!
//! The calculation is a port of the TypeScript reference layout engine
//! (`src/geppio-runtime/src/layout/`). Every operation repeats the reference's f64
//! arithmetic in the same order, so outputs are identical.
//!
//! - [`types`]: sizes, rectangles, axes, gestures, placements, surfaces and constraints.
//! - [`geometry`]: clearance, validity, candidate rectangles and settlement.
//! - [`reflow`](mod@reflow): the bounded continuous reflow.
//! - [`alignment`]: edge, center and spacing alignment with hysteresis.
//! - [`policy`]: shared limits.
//! - [`js`] and [`number`]: the ECMAScript numeric and string semantics the port relies on.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod alignment;
pub mod geometry;
pub mod js;
pub mod number;
pub mod policy;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn constraint(min: Size, max: Size) -> Constraint {
        Constraint {
            min,
            max,
            resize_x: true,
            resize_y: true,
            allowed: true,
        }
    }

    fn constraints(ids: &[&str], c: &Constraint) -> Constraints {
        ids.iter().map(|id| ((*id).to_owned(), c.clone())).collect()
    }

    #[test]
    fn surface_limit_follows_the_arrangement() {
        let limit = |arrangement, expanded| {
            policy::surface_limit(&Surface::new(arrangement, 300.0, 200.0, expanded))
        };
        let unbounded = policy::MAX_COORDINATE;
        assert_eq!(limit(Arrangement::Free, false), Size::new(300.0, 200.0));
        assert_eq!(limit(Arrangement::Free, true), Size::new(unbounded, 200.0));
        assert_eq!(
            limit(Arrangement::VerticalStack, false),
            Size::new(300.0, unbounded)
        );
        assert_eq!(
            limit(Arrangement::VerticalStack, true),
            Size::new(300.0, unbounded)
        );
        // A horizontal stack stays bounded even when expanded.
        assert_eq!(
            limit(Arrangement::HorizontalStack, true),
            Size::new(300.0, 200.0)
        );
    }

    #[test]
    fn stacks_pin_their_cross_coordinate() {
        let c = constraint(Size::new(20.0, 20.0), Size::new(400.0, 400.0));
        let p = Placement::new("a", Bounds::new(40.0, 30.0, 50.0, 50.0));
        let moved = |arrangement| {
            let s = Surface::new(arrangement, 300.0, 200.0, false);
            candidate(&p, 15.0, 25.0, Gesture::Move, &s, &c).expect("finite delta")
        };
        assert_eq!(
            moved(Arrangement::Free),
            Bounds::new(55.0, 55.0, 50.0, 50.0)
        );
        assert_eq!(
            moved(Arrangement::VerticalStack),
            Bounds::new(0.0, 55.0, 50.0, 50.0)
        );
        assert_eq!(
            moved(Arrangement::HorizontalStack),
            Bounds::new(55.0, 0.0, 50.0, 50.0)
        );
    }

    #[test]
    fn membership_and_eligibility_gate_validity() {
        let c = constraint(Size::new(20.0, 20.0), Size::new(400.0, 400.0));
        let s = Surface::new(Arrangement::Free, 300.0, 200.0, false);
        let a = Placement::new("a", Bounds::new(0.0, 0.0, 50.0, 50.0));
        let b = Placement::new("b", Bounds::new(60.0, 0.0, 50.0, 50.0));
        let cs = constraints(&["a", "b"], &c);
        assert!(valid_layout(&[a.clone(), b.clone()], &s, &cs));
        // Closer than the gap.
        let near = Placement::new("b", Bounds::new(55.0, 0.0, 50.0, 50.0));
        assert!(!valid_layout(&[a.clone(), near], &s, &cs));
        // A placement outside the area being solved.
        let outside = Placement {
            in_area: false,
            ..b.clone()
        };
        assert!(!valid_layout(&[a.clone(), outside], &s, &cs));
        // A widget that may not live in the area.
        let denied = cs.map(|c| Constraint {
            allowed: false,
            ..c.clone()
        });
        assert!(!valid_layout(&[a, b], &s, &denied));
    }

    #[test]
    fn stacks_push_along_their_own_axis() {
        let c = constraint(Size::new(20.0, 20.0), Size::new(400.0, 400.0));
        let cs = constraints(&["a", "b"], &c);
        // Vertical stack: growing `a` downwards pushes `b` down; x stays 0.
        let vertical = Surface::new(Arrangement::VerticalStack, 100.0, 200.0, false);
        let source = [
            Placement::new("a", Bounds::new(0.0, 0.0, 100.0, 50.0)),
            Placement::new("b", Bounds::new(0.0, 60.0, 100.0, 50.0)),
        ];
        let rect = Bounds::new(0.0, 0.0, 100.0, 80.0);
        let result = reflow(
            &source,
            "a",
            rect,
            &vertical,
            &cs,
            Gesture::Resize(Direction::S),
            Budget::default(),
        );
        assert_eq!(result.status, Status::Valid);
        assert_eq!(result.placements[0].bounds(), rect);
        assert_eq!(
            result.placements[1].bounds(),
            Bounds::new(0.0, 90.0, 100.0, 50.0)
        );
        // Horizontal stack: growing `a` rightwards pushes `b` right; y stays 0.
        let horizontal = Surface::new(Arrangement::HorizontalStack, 300.0, 50.0, false);
        let source = [
            Placement::new("a", Bounds::new(0.0, 0.0, 50.0, 50.0)),
            Placement::new("b", Bounds::new(60.0, 0.0, 50.0, 50.0)),
        ];
        let rect = Bounds::new(0.0, 0.0, 80.0, 50.0);
        let result = reflow(
            &source,
            "a",
            rect,
            &horizontal,
            &cs,
            Gesture::Resize(Direction::E),
            Budget::default(),
        );
        assert_eq!(result.status, Status::Valid);
        assert_eq!(result.placements[0].bounds(), rect);
        assert_eq!(
            result.placements[1].bounds(),
            Bounds::new(90.0, 0.0, 50.0, 50.0)
        );
    }

    #[test]
    fn stacks_never_align_across_their_axis() {
        let c = constraint(Size::new(20.0, 20.0), Size::new(400.0, 400.0));
        let cs = constraints(&["a", "b"], &c);
        // `a` moves to 3px from a left-edge alignment with `b` and 3px from gap spacing
        // below it.
        let source = [
            Placement::new("a", Bounds::new(0.0, 100.0, 50.0, 50.0)),
            Placement::new("b", Bounds::new(100.0, 0.0, 50.0, 50.0)),
        ];
        let requested = Bounds::new(97.0, 63.0, 50.0, 50.0);
        let guides = |arrangement| {
            let s = Surface::new(arrangement, 400.0, 400.0, false);
            let aligned = aligned_move(
                &source,
                "a",
                requested,
                &s,
                &cs,
                &AlignmentLocks::default(),
                Budget::default(),
            );
            aligned.guides.iter().map(|g| g.axis).collect::<Vec<Axis>>()
        };
        assert_eq!(guides(Arrangement::Free), [Axis::X, Axis::Y]);
        assert_eq!(guides(Arrangement::VerticalStack), [Axis::Y]);
        assert_eq!(guides(Arrangement::HorizontalStack), [Axis::X]);
    }
}
