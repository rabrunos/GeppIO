//! Conversions between the region model and the region-free GeppUI Board. Every layout
//! operation solves one region as one board area: placements of that region belong to the
//! area, widgets eligible for that region are allowed in it, and [`arrangement`] alone
//! decides how the region arranges its widgets.
use geppui_board as board;

use super::reflow::ReflowResult;
use super::types::{Constraint, Constraints, Placement, Region, Surface};

/// How each region arranges its widgets: Main places them freely, the docked Sidebar stacks
/// them vertically and the Bottom tray stacks them horizontally.
fn arrangement(region: Region) -> board::Arrangement {
    match region {
        Region::Main => board::Arrangement::Free,
        Region::Sidebar => board::Arrangement::VerticalStack,
        Region::Bottom => board::Arrangement::HorizontalStack,
    }
}

/// The board surface of a region surface.
pub(super) fn surface(s: &Surface) -> board::Surface {
    board::Surface::new(arrangement(s.region), s.width, s.height, s.expanded)
}

/// A board placement; `in_area` says whether it belongs to the region being solved.
pub(super) fn placement(p: &Placement, in_area: bool) -> board::Placement {
    board::Placement {
        id: p.id.clone(),
        x: p.x,
        y: p.y,
        width: p.width,
        height: p.height,
        preferred: p.preferred,
        in_area,
    }
}

/// The board placements of a solve of `region`: only its own placements belong to the area.
pub(super) fn placements(ps: &[Placement], region: Region) -> Vec<board::Placement> {
    ps.iter()
        .map(|p| placement(p, p.region == region))
        .collect()
}

/// Board placements for calculations that never read area membership (alignment
/// candidates and settlement).
pub(super) fn detached(ps: &[Placement]) -> Vec<board::Placement> {
    ps.iter().map(|p| placement(p, true)).collect()
}

/// A board constraint; `allowed` says whether the widget may live in the region being
/// solved.
pub(super) fn constraint(c: &Constraint, allowed: bool) -> board::Constraint {
    board::Constraint {
        min: c.min,
        max: c.max,
        resize_x: c.resize_x,
        resize_y: c.resize_y,
        allowed,
    }
}

/// The board constraints of a solve of `region`: a widget is allowed when it is eligible
/// for the region.
pub(super) fn constraints(cs: &Constraints, region: Region) -> board::Constraints {
    cs.iter()
        .map(|(id, c)| (id.to_owned(), constraint(c, c.allows(region))))
        .collect()
}

/// Reattaches regions to solved placements. The board returns every placement in snapshot
/// order and never changes membership, so each solved placement takes the region of the
/// snapshot placement at the same index, or of the same identity if the order ever differs.
fn regional(
    source: &[Placement],
    solved: Vec<board::Placement>,
    fallback: Region,
) -> Vec<Placement> {
    solved
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let region = source
                .get(i)
                .filter(|q| q.id == p.id)
                .or_else(|| source.iter().find(|q| q.id == p.id))
                .map_or(fallback, |q| q.region);
            Placement {
                id: p.id,
                region,
                x: p.x,
                y: p.y,
                width: p.width,
                height: p.height,
                preferred: p.preferred,
            }
        })
        .collect()
}

/// The region result of a board solve of `source`.
pub(super) fn result(
    source: &[Placement],
    solved: board::ReflowResult,
    fallback: Region,
) -> ReflowResult {
    ReflowResult {
        status: solved.status,
        placements: regional(source, solved.placements, fallback),
        reason: solved.reason,
        states: solved.states,
        probes: solved.probes,
        candidates: solved.candidates,
    }
}
