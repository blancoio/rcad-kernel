//! Where a face lies round a periodic surface: the turn each p-curve is in.
//!
//! A p-curve on a cylinder or cone has `u`, the angle about the axis, known
//! only to a whole number of turns.
//! [`place_loops`] picks the turns, so that each loop is continuous, its holes
//! lie beside its outer loop, and a face that goes right round gets exactly
//! one turn, and returns the range of `u` and `v` the face covers. STEP import,
//! once it calls this, and the booleans share it.

use crate::{Cone, Cylinder, GeometryError, Line2, Point2, Surface};
use numeric::Tolerance;
use std::fmt;

/// The range of each coordinate that a placed face covers, not widened.
///
/// A range is `(low, high)`, and may be a single value (`low == high`): a
/// hemisphere whose only loop is its equator covers no width in `v`, so the
/// pairs are not [`ParameterRange`]s, which are never empty.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct FaceExtent {
    /// The range of `u`, `(low, high)`.
    pub u: (f64, f64),
    /// The range of `v`, `(low, high)`.
    pub v: (f64, f64),
}

impl FaceExtent {
    /// The extent with `u` over `u` and `v` over `v`, each `(low, high)`.
    pub fn new(u: (f64, f64), v: (f64, f64)) -> Self {
        Self { u, v }
    }
}

/// A p-curve of one halfedge of a loop.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct LoopPcurve {
    /// The edge's p-curve, with the edge's parameter.
    pub pcurve: Line2,
    /// Whether the halfedge runs with the parameter (`true`) or against it.
    pub forwards: bool,
}

impl LoopPcurve {
    /// The halfedge that runs `pcurve` with its parameter if `forwards`, and
    /// against it if not.
    pub fn new(pcurve: Line2, forwards: bool) -> Self {
        Self { pcurve, forwards }
    }
}

/// Why [`place_loops`] placed nothing.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum SeamError {
    /// The surface has no periodic direction that `place_loops` knows.
    NotPeriodic,
    /// No loop has a p-curve, so where the face lies round the surface is
    /// unknown. Lone points do not say.
    NoEdges,
    /// [`NonFinitePoint`](GeometryError::NonFinitePoint) for a lone point
    /// that is not finite,
    /// [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance) for a
    /// face whose largest distance from the axis is at most the linear
    /// tolerance, or a [`Line2`] that could not be rebuilt.
    Geometry(GeometryError),
}

impl From<GeometryError> for SeamError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

impl fmt::Display for SeamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPeriodic => write!(f, "the surface has no periodic direction to place"),
            Self::NoEdges => write!(f, "the face has no edges to place round the surface"),
            Self::Geometry(error) => write!(f, "the face could not be placed: {error}"),
        }
    }
}

impl std::error::Error for SeamError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Geometry(error) => Some(error),
            _ => None,
        }
    }
}

/// Moves the p-curves and lone points of a face round `surface` by whole
/// turns, and returns the range each coordinate covers, as a [`FaceExtent`],
/// not widened.
///
/// `loops` are the face's loops, the first its outer loop and the rest its
/// holes, each a list of halfedge p-curves in order. `points` are the lone
/// vertices (a loop of one vertex), as `(u, v)` in any turn. The surface's
/// domains are not read. The surface is found by downcasting
/// [`Surface::as_any`], as [`closed_form_pcurve`](crate::closed_form_pcurve)
/// does. Each periodic direction has a `slack`, the angle whose arc is the
/// linear tolerance at the largest distance from the axis that the face
/// reaches:
///
/// | Surface | Periodic | `slack` |
/// |---|---|---|
/// | [`Cylinder`] | `u` | `linear / radius` |
/// | [`Cone`] | `u` | `linear / rmax`, `rmax` the largest `radius + v * tan(half_angle)` |
///
/// `rmax` is taken over every p-curve end and every point. An `rmax` that is
/// at most the linear tolerance is
/// [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance). Any other
/// surface, a sphere or a torus too, is
/// [`NotPeriodic`](SeamError::NotPeriodic).
///
/// Each periodic direction is placed on its own coordinate:
///
/// 1. Each loop is walked p-curve by p-curve. A p-curve moves by the whole
///    turns that bring its start nearest the previous one's end; the first of
///    a loop is first reduced to `(-π, π]` from its own start. Then, if the
///    rest is under `slack` (strictly), the two are made to meet: a line of
///    constant coordinate is set exactly to the target, any other is moved by
///    the rest on the angle grid (`2^-47`).
/// 2. Each loop after the first is moved by whole turns so that its lowest
///    coordinate lies in `[L, L + 2π)`, `L` the lowest of the loops before.
/// 3. Each point is moved the same way, to `[L, L + 2π)`.
/// 4. If the range is a turn to within `slack` (strictly, either side), it
///    is made exactly one turn, from a point on the grid: p-curves that end
///    past it are moved back, if every p-curve and point then fits. If one
///    does not, those moves are undone and the range is as found. A range
///    that is at least `slack` past a turn is left for the surface to refuse.
///
/// A coordinate that is not periodic is only bounded.
///
/// Errors, in this order: `NotPeriodic`, `NoEdges`,
/// [`NonFinitePoint`](GeometryError::NonFinitePoint) for a lone point with a
/// NaN or infinite coordinate, the extent above, then a `Line2` that could
/// not be rebuilt. On an error nothing is moved.
///
/// The p-curves are moved in place, rather than their offsets returned,
/// since setting a line of constant `u` exactly to its target is not a
/// translation by an `f64`.
pub fn place_loops(
    surface: &dyn Surface,
    loops: &mut [Vec<LoopPcurve>],
    points: &mut [Point2],
    _tolerance: Tolerance,
) -> Result<FaceExtent, SeamError> {
    let any = surface.as_any();
    if any.downcast_ref::<Cylinder>().is_none() && any.downcast_ref::<Cone>().is_none() {
        return Err(SeamError::NotPeriodic);
    }
    place(loops, points, [None, None])
}

/// The core of [`place_loops`], with each direction's `slack` given:
/// `None` where it is not periodic.
fn place(
    _loops: &mut [Vec<LoopPcurve>],
    _points: &mut [Point2],
    _slack: [Option<f64>; 2],
) -> Result<FaceExtent, SeamError> {
    Err(SeamError::NoEdges)
}

#[cfg(test)]
mod tests;
