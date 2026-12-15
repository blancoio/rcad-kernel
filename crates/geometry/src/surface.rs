use crate::RigidTransform;
use crate::side::check_side;
use crate::{
    BoundingBox, GeometryError, NormalScale, ParameterRange, Point3, Side, SurfaceDerivatives,
    Vector3, normal_is_undefined,
};
use std::any::Any;
use std::sync::Arc;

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
    /// boundary, such as a cone apex or sphere pole, or as near to one as the
    /// implementor documents, and wherever [`evaluate`](Self::evaluate) does.
    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError>;

    /// The partial derivatives at `(u, v)` as the limit from one side in each
    /// parameter.
    ///
    /// Elsewhere than on a [break](Self::u_breaks) the sides agree, and the
    /// default returns [`derivatives`](Self::derivatives) after checking the
    /// arguments. Implementors with breaks override it.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] outside the domain,
    /// and with [`GeometryError::SideOutOfDomain`] if a side leaves its
    /// domain.
    fn derivatives_from(
        &self,
        u: f64,
        v: f64,
        order: usize,
        u_side: Side,
        v_side: Side,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        check_side(self.u_domain(), u, u_side)?;
        check_side(self.v_domain(), v, v_side)?;
        self.derivatives(u, v, order)
    }

    /// The `u` values strictly inside the domain where some partial may
    /// differ between the two sides, as for
    /// [`Curve::breaks`](crate::Curve::breaks). Empty for a smooth surface.
    fn u_breaks(&self) -> Vec<f64> {
        Vec::new()
    }

    /// The `v` values strictly inside the domain where some partial may
    /// differ between the two sides. Empty for a smooth surface.
    fn v_breaks(&self) -> Vec<f64> {
        Vec::new()
    }

    /// The unit normal at `(u, v)`, or an error where the surface is
    /// degenerate by the rule in [`normal_is_undefined`], judged with
    /// `scale` and `tolerance`.
    ///
    /// Unlike [`normal`](Self::normal), this applies one stated rule on every
    /// surface, instead of whatever each implementor chooses.
    ///
    /// Fails with [`GeometryError::UndefinedNormal`] where the rule holds,
    /// and wherever [`derivatives`](Self::derivatives) does.
    fn checked_normal(
        &self,
        u: f64,
        v: f64,
        scale: &NormalScale,
        tolerance: f64,
    ) -> Result<Vector3, GeometryError> {
        let d = self.derivatives(u, v, 1)?;
        let (Some(su), Some(sv)) = (d.get(1, 0), d.get(0, 1)) else {
            return Err(GeometryError::UndefinedNormal { u, v });
        };
        let cross = su.cross(sv);
        if normal_is_undefined(cross.length(), scale, tolerance) {
            return Err(GeometryError::UndefinedNormal { u, v });
        }
        cross
            .normalized()
            .map_err(|_| GeometryError::UndefinedNormal { u, v })
    }

    /// A box enclosing the surface over its whole domain, up to
    /// floating-point rounding. It need not be the tightest such box, and is
    /// not padded by any modeling tolerance.
    ///
    /// Fails with [`GeometryError::Overflow`] if the extent has a coordinate
    /// too large for an `f64`.
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError>;

    /// This surface as `&dyn Any`, which is `self`. The `records` crate
    /// downcasts it to the surfaces it can save, and a surface it does not
    /// know has no record. Implementors write `self`, so they must be
    /// `'static`.
    fn as_any(&self) -> &dyn Any;

    /// This surface moved by `transform`: the same type, with the same
    /// parameters, domains and breaks, so that `moved.evaluate(u, v)` is
    /// `transform.apply_point(self.evaluate(u, v)?)` up to rounding. A
    /// rotation keeps the normal's sense: it stays on the same side of the
    /// surface.
    ///
    /// Required, so that a new surface cannot be left unmovable. The result is
    /// built from the surface's own data, not through its public constructor,
    /// which would check extents against a tolerance that the surface does not
    /// store; a move cannot change them. The p-curves of a face on this
    /// surface are in its parameters, so they stay as they are.
    ///
    /// Fails with [`GeometryError::Overflow`] if a moved coordinate is too
    /// large for an `f64`.
    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Surface + Send + Sync>, GeometryError>;
}
