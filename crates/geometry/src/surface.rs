use crate::{
    BoundingBox, GeometryError, ParameterRange, Point3, SurfaceDerivatives, SurfaceRecord, Vector3,
};

/// A parametric surface `S(u, v)` in model space, over a rectangular domain.
///
/// Usable as `dyn Surface`, so topology need not know concrete surface types.
pub trait Surface {
    /// The `u` values at which this surface can be evaluated.
    fn u_domain(&self) -> ParameterRange;

    /// The `v` values at which this surface can be evaluated.
    fn v_domain(&self) -> ParameterRange;

    /// The position at `(u, v)`.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] if either
    /// parameter is outside its domain.
    ///
    /// Fails with [`GeometryError::Overflow`] where the position has a
    /// coordinate too large for an `f64`. Implementors return that rather
    /// than a point with infinite coordinates.
    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError>;

    /// The position and all partial derivatives of total order up to and
    /// including `order` at `(u, v)`.
    ///
    /// Implementors must support at least order 2, which curvature (G2)
    /// continuity needs. They may reject higher orders with
    /// [`GeometryError::UnsupportedDerivativeOrder`], and always do above
    /// [`MAX_DERIVATIVE_ORDER`](crate::MAX_DERIVATIVE_ORDER), but never return
    /// fewer partials than requested. Also fails wherever
    /// [`evaluate`](Self::evaluate) does.
    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError>;

    /// The unit normal at `(u, v)`, in the direction of `S_u × S_v`.
    ///
    /// This is the surface's own orientation. Which side is solid material
    /// is a property of the face using the surface, not of the surface.
    ///
    /// Fails with [`GeometryError::UndefinedNormal`] on a degenerate
    /// boundary, such as a cone apex or sphere pole, and wherever
    /// [`evaluate`](Self::evaluate) does.
    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError>;

    /// A box enclosing the surface over its whole domain, up to
    /// floating-point rounding. It need not be the tightest such box, and is
    /// not padded by any modeling tolerance.
    ///
    /// Fails with [`GeometryError::Overflow`] if the extent has a coordinate
    /// too large for an `f64`.
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError>;

    /// What to save to rebuild this surface, or `None` for a surface this crate
    /// cannot rebuild. Saving geometry that has none fails rather than
    /// guessing.
    fn record(&self) -> Option<SurfaceRecord> {
        None
    }
}
