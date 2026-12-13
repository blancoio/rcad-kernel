use crate::{BoundingBox, CurveDerivatives, CurveRecord, GeometryError, ParameterRange, Point3};

/// A parametric curve `C(u)` in model space.
///
/// Usable as `dyn Curve`, so topology need not know concrete curve types.
pub trait Curve {
    /// The parameter values at which this curve can be evaluated.
    fn domain(&self) -> ParameterRange;

    /// The position at `u`.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] outside
    /// [`domain`](Self::domain).
    ///
    /// Fails with [`GeometryError::Overflow`] where the position has a
    /// coordinate too large for an `f64`. Implementors return that rather
    /// than a point with infinite coordinates.
    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError>;

    /// The position and all derivatives up to and including `order` at `u`.
    ///
    /// Implementors must support at least order 2, which curvature (G2)
    /// continuity needs. They may reject higher orders with
    /// [`GeometryError::UnsupportedDerivativeOrder`], and always do above
    /// [`MAX_DERIVATIVE_ORDER`](crate::MAX_DERIVATIVE_ORDER), but never return
    /// fewer derivatives than requested. Also fails wherever
    /// [`evaluate`](Self::evaluate) does.
    fn derivatives(&self, u: f64, order: usize) -> Result<CurveDerivatives, GeometryError>;

    /// A box enclosing the curve over its whole domain, up to
    /// floating-point rounding. It need not be the tightest such box, and is
    /// not padded by any modeling tolerance.
    ///
    /// Fails with [`GeometryError::Overflow`] if the extent has a coordinate
    /// too large for an `f64`.
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError>;

    /// What to save to rebuild this curve, or `None` for a curve this crate
    /// cannot rebuild. Saving geometry that has none fails rather than
    /// guessing.
    fn record(&self) -> Option<CurveRecord> {
        None
    }
}
