use crate::RigidTransform;
use crate::side::{check_side, default_side, tangent_vector};
use crate::{BoundingBox, CurveDerivatives, GeometryError, ParameterRange, Point3, Side, Vector3};
use numeric::Tolerance;
use std::any::Any;
use std::sync::Arc;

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

    /// The derivatives at `u` as the limit from one `side`.
    ///
    /// At a [break](Self::breaks) the two sides can differ. Elsewhere they
    /// agree, and the default simply returns [`derivatives`](Self::derivatives)
    /// after checking the arguments. Implementors with breaks override it.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] outside the domain,
    /// and with [`GeometryError::SideOutOfDomain`] for `After` at the end or
    /// `Before` at the start. Other failures are those of `derivatives`.
    fn derivatives_from(
        &self,
        u: f64,
        order: usize,
        side: Side,
    ) -> Result<CurveDerivatives, GeometryError> {
        check_side(self.domain(), u, side)?;
        self.derivatives(u, order)
    }

    /// The parameters strictly inside the domain where some derivative, of
    /// order up to [`MAX_DERIVATIVE_ORDER`](crate::MAX_DERIVATIVE_ORDER), may
    /// differ between the two sides. The curve itself is continuous there.
    /// Ascending and finite. Empty for a smooth curve.
    ///
    /// [`derivatives`](Self::derivatives) at a break equals the `After`
    /// limit, except at the domain end, where it is `Before`.
    fn breaks(&self) -> Vec<f64> {
        Vec::new()
    }

    /// The unit tangent at `u` on one `side`.
    ///
    /// Where `C'` vanishes, the direction is that of the first higher
    /// derivative that does not, as a limit from `side`. Order `k` counts as
    /// vanishing when `|C^(k)| * L^k / k! <= tol.linear()`, with `L` the
    /// domain length: that is the size of its term over the whole domain.
    ///
    /// Fails with [`GeometryError::UndefinedTangent`] if every order tried
    /// vanishes, and otherwise as [`derivatives_from`](Self::derivatives_from).
    fn tangent_from(&self, u: f64, side: Side, tol: Tolerance) -> Result<Vector3, GeometryError> {
        let found = tangent_vector(self.domain(), u, side, tol, |order| {
            let d = self.derivatives_from(u, order, side)?;
            Ok((1..=order)
                .filter_map(|k| d.get(k))
                .map(|v| [v.x, v.y, v.z])
                .collect())
        })?;
        Vector3::new(found[0], found[1], found[2]).normalized()
    }

    /// The unit tangent at `u`: [`tangent_from`](Self::tangent_from) `After`,
    /// except at the end of the domain, where it is `Before`.
    fn tangent(&self, u: f64, tol: Tolerance) -> Result<Vector3, GeometryError> {
        self.tangent_from(u, default_side(self.domain(), u), tol)
    }

    /// A box enclosing the curve over its whole domain, up to
    /// floating-point rounding. It need not be the tightest such box, and is
    /// not padded by any modeling tolerance.
    ///
    /// Fails with [`GeometryError::Overflow`] if the extent has a coordinate
    /// too large for an `f64`.
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError>;

    /// The part of this curve over `range`, with the parameter unchanged:
    /// the same type, whose domain is `range` and which gives the same point
    /// as `self` at every `u` in it. A spline matches bit for bit over a
    /// range equal to its domain and to within rounding otherwise; the other
    /// curves match bit for bit.
    ///
    /// Required, as [`moved`](Self::moved) is, so that an edge on a new curve
    /// can always be split. Provisional name and shape, pending the owner's
    /// answer on the pull request.
    ///
    /// Checked in this order. Fails with
    /// [`GeometryError::ParameterOutOfDomain`] if an end of `range` is
    /// outside the domain, the start checked first; then with
    /// [`GeometryError::ExtentBelowTolerance`] if a circle's or ellipse's
    /// radius, or the part's length in mm, is strictly less than
    /// `tol.linear()`, measured as the type's constructor measures it (a
    /// spline by its control polygon). These are checked for a range equal to
    /// the domain too, so a whole curve can be refused under a coarser
    /// tolerance than it was built with, and a spline, whose constructor
    /// checks no length, under any. A spline also fails with
    /// [`GeometryError::Overflow`] where its weights are too far apart to
    /// insert a knot.
    fn restricted(
        &self,
        range: ParameterRange,
        tol: Tolerance,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError>;

    /// This curve as `&dyn Any`, which is `self`. The `records` crate
    /// downcasts it to the curves it can save, and a curve it does not know
    /// has no record. Implementors write `self`, so they must be `'static`.
    fn as_any(&self) -> &dyn Any;

    /// This curve moved by `transform`: the same type, with the same
    /// parameter, domain and breaks, so that `moved.evaluate(u)` is
    /// `transform.apply_point(self.evaluate(u)?)` up to rounding.
    ///
    /// Required, so that a new curve cannot be left unmovable. The result is
    /// built from the curve's own data, not through its public constructor,
    /// which would check extents against a tolerance that the curve does not
    /// store; a move cannot change them.
    ///
    /// Fails with [`GeometryError::Overflow`] if a moved coordinate is too
    /// large for an `f64`.
    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError>;
}
