use crate::{Curve2Derivatives, Curve2Record, GeometryError, ParameterRange, Point2};

/// A parametric curve `p(t)` in the (u, v) parameter space of a surface.
///
/// Its use is as a p-curve: the path of an edge on one of its faces. A
/// p-curve shares its edge's parameter. It has the same domain as the edge's
/// [`Curve`](crate::Curve) `C`, and `S(p(t)) = C(t)` within tolerance at every
/// `t`, where `S` is the face's surface. It therefore runs the way `C` does,
/// even for the halfedge that runs against it.
///
/// Usable as `dyn Curve2`, so topology need not know concrete curve types.
pub trait Curve2 {
    /// The parameter values at which this curve can be evaluated.
    fn domain(&self) -> ParameterRange;

    /// The position at `t`.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] outside
    /// [`domain`](Self::domain), and with [`GeometryError::Overflow`] where
    /// the position has a coordinate too large for an `f64`.
    fn evaluate(&self, t: f64) -> Result<Point2, GeometryError>;

    /// The position and all derivatives up to and including `order` at `t`,
    /// under the same rules as [`Curve::derivatives`](crate::Curve::derivatives).
    fn derivatives(&self, t: f64, order: usize) -> Result<Curve2Derivatives, GeometryError>;

    /// What to save to rebuild this p-curve, or `None` for a p-curve this crate
    /// cannot rebuild. Saving geometry that has none fails rather than
    /// guessing.
    fn record(&self) -> Option<Curve2Record> {
        None
    }
}
