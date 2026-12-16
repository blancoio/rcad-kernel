use crate::side::{check_side, default_side, tangent_vector};
use crate::{Curve2Derivatives, GeometryError, ParameterRange, Point2, Side, Vector2};
use numeric::Tolerance;
use std::any::Any;
use std::sync::Arc;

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

    /// The derivatives at `t` as the limit from one `side`, under the same
    /// rules as [`Curve::derivatives_from`](crate::Curve::derivatives_from).
    fn derivatives_from(
        &self,
        t: f64,
        order: usize,
        side: Side,
    ) -> Result<Curve2Derivatives, GeometryError> {
        check_side(self.domain(), t, side)?;
        self.derivatives(t, order)
    }

    /// The parameters strictly inside the domain where some derivative may
    /// differ between the two sides, as for
    /// [`Curve::breaks`](crate::Curve::breaks). Empty for a smooth curve.
    fn breaks(&self) -> Vec<f64> {
        Vec::new()
    }

    /// The unit tangent at `t` on one `side`, in the surface's parameter
    /// space, under the same rules as
    /// [`Curve::tangent_from`](crate::Curve::tangent_from).
    fn tangent_from(&self, t: f64, side: Side, tol: Tolerance) -> Result<Vector2, GeometryError> {
        let found = tangent_vector(self.domain(), t, side, tol, |order| {
            let d = self.derivatives_from(t, order, side)?;
            Ok((1..=order)
                .filter_map(|k| d.get(k))
                .map(|v| [v.u, v.v, 0.0])
                .collect())
        })?;
        Vector2::new(found[0], found[1]).normalized()
    }

    /// The unit tangent at `t`: `After`, except at the end of the domain,
    /// where it is `Before`.
    fn tangent(&self, t: f64, tol: Tolerance) -> Result<Vector2, GeometryError> {
        self.tangent_from(t, default_side(self.domain(), t), tol)
    }

    /// The part of this p-curve over `range`, with the parameter unchanged,
    /// as for [`Curve::restricted`](crate::Curve::restricted). There is no
    /// tolerance and no shortest length: the parameter space of a surface is
    /// not measured in mm, and a p-curve follows its edge's 3D curve, which
    /// has been checked.
    ///
    /// Required, so that an edge whose p-curve is of a new type can always be
    /// split. Provisional name and shape, pending the owner's answer on the
    /// pull request.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] if an end of
    /// `range` is outside the domain, the start checked first. A spline also
    /// fails with [`GeometryError::Overflow`] where its weights are too far
    /// apart to insert a knot.
    fn restricted(
        &self,
        range: ParameterRange,
    ) -> Result<Arc<dyn Curve2 + Send + Sync>, GeometryError>;

    /// This p-curve as `&dyn Any`, which is `self`. The `records` crate
    /// downcasts it to the p-curves it can save, and one it does not know has
    /// no record. Implementors write `self`, so they must be `'static`.
    fn as_any(&self) -> &dyn Any;
}
