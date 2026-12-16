use crate::restrict::restrict_error;
use crate::shared::{Coords, Core, Derivatives};
use crate::{KnotVector, NurbsError};
use geometry::{
    BoundingBox, Curve, CurveDerivatives, GeometryError, ParameterRange, Point3, RigidTransform,
    Side, Vector3,
};
use numeric::Tolerance;
use std::any::Any;
use std::sync::Arc;

impl Coords<3> for Point3 {
    fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    fn from_array([x, y, z]: [f64; 3]) -> Self {
        Point3::new(x, y, z)
    }
}

/// A rational B-spline curve in model space.
///
/// Control points and weights are kept as a pair, never pre-multiplied, so
/// positions read back exactly. Weights are strictly positive. The curve is
/// clamped: it starts at the first control point and ends at the last.
///
/// Its p-curve counterpart, in a surface's parameter space, is
/// [`NurbsCurve2`](crate::NurbsCurve2), a separate type over the same core.
///
/// As a [`Curve`], it lists every distinct interior knot as a
/// [break](Curve::breaks), and [`Curve::derivatives_from`] takes the
/// polynomial piece on the requested side of a knot. Derivatives are
/// rational and never vanish above the degree, so every order up to
/// [`MAX_DERIVATIVE_ORDER`](geometry::MAX_DERIVATIVE_ORDER) is computed.
/// [`Curve::bounding_box`] is the box of the control points, which holds the
/// curve because the weights are positive.
#[derive(Debug, Clone, PartialEq)]
pub struct NurbsCurve {
    pub(crate) core: Core<Point3, 3>,
}

impl NurbsCurve {
    /// Fails if there is not one finite point and one weight per control
    /// point of `knots`, or a weight is not a positive finite number.
    pub fn new(
        knots: KnotVector,
        points: Vec<Point3>,
        weights: Vec<f64>,
    ) -> Result<Self, NurbsError> {
        Ok(Self {
            core: Core::new(knots, points, weights)?,
        })
    }

    /// The clamped curve with the shape and the parameter of an unclamped
    /// one, to within rounding. `knots` is any non-decreasing list of
    /// `points.len() + degree + 1` knots, such as a uniform or periodic one,
    /// and the curve's domain is
    /// `[knots[degree], knots[points.len()]]`. Input that is already clamped
    /// comes back exactly.
    ///
    /// A control point that has no effect inside the domain is dropped, so
    /// the knot at an end of the domain may be repeated any number of times,
    /// and so may those outside it. If a new weight would be subnormal, all
    /// weights are first scaled by 2^52, which leaves the curve alone.
    ///
    /// Checks, in this order: the degree, the number of knots, their size
    /// and their order, as [`KnotVector::new`] does; that the domain is not
    /// empty ([`NurbsError::EmptyDomain`]); that no knot strictly inside it is
    /// repeated more than `degree` times; then the control points and
    /// weights, as [`new`](Self::new) does. Indices in errors are those of the
    /// input. Last, it can fail with [`NurbsError::WeightsTooFarApart`].
    pub fn from_unclamped(
        degree: usize,
        knots: Vec<f64>,
        points: Vec<Point3>,
        weights: Vec<f64>,
    ) -> Result<Self, NurbsError> {
        Ok(Self {
            core: Core::from_unclamped(degree, knots, points, weights)?,
        })
    }

    pub fn degree(&self) -> usize {
        self.core.knots().degree()
    }

    pub fn knots(&self) -> &KnotVector {
        self.core.knots()
    }

    pub fn control_points(&self) -> &[Point3] {
        self.core.points()
    }

    pub fn weights(&self) -> &[f64] {
        self.core.weights()
    }

    /// The first and last knot.
    pub fn domain(&self) -> ParameterRange {
        self.core.knots().domain()
    }

    /// The point at `u`, by de Boor's algorithm.
    ///
    /// At an interior knot the span to its right is used, and at the last
    /// knot the span to its left, as in [`KnotVector::find_span`]. The curve
    /// is continuous, so the value is the same either way.
    ///
    /// Fails if `u` is NaN or outside the domain.
    pub fn point_at(&self, u: f64) -> Result<Point3, NurbsError> {
        Ok(self.core.point_at(u)?)
    }

    /// The same curve with `u` added `times` times to its knots. The shape,
    /// the parameter and the derivatives stay as they are, to within
    /// rounding; `times` more control points describe them. Control points
    /// that the new knot doesn't affect are kept exactly. If a new weight
    /// would be subnormal, all weights are first scaled by 2^52, which leaves
    /// the curve alone.
    ///
    /// Fails if `u` is not strictly inside the domain, if it would then be
    /// there more than `degree` times, or with
    /// [`NurbsError::WeightsTooFarApart`].
    pub fn insert_knot(&self, u: f64, times: usize) -> Result<Self, NurbsError> {
        Ok(Self {
            core: self.core.insert_knot(u, times)?,
        })
    }

    /// The part of the curve before `u` and the part after it. Each keeps
    /// the curve's parameter: the first is over `[start, u]`, the second over
    /// `[u, end]`, and the knots between are kept exactly. The first piece's
    /// last control point and weight are the second's first, bit for bit.
    ///
    /// Shape, derivatives and weights are kept as
    /// [`insert_knot`](Self::insert_knot) keeps them; a scaling of the
    /// weights is the same in both pieces.
    ///
    /// Fails if `u` is not strictly inside the domain
    /// ([`NurbsError::KnotNotInside`]), or with
    /// [`NurbsError::WeightsTooFarApart`].
    pub fn split(&self, u: f64) -> Result<(Self, Self), NurbsError> {
        let (before, after) = self.core.split(u)?;
        Ok((Self { core: before }, Self { core: after }))
    }

    /// The part of the curve over `range`, as a clamped curve with `range` as
    /// its domain. The parameter is kept, and so are the knots inside the
    /// range, exactly. The whole domain gives the same curve exactly.
    ///
    /// Shape, derivatives and weights are kept as
    /// [`insert_knot`](Self::insert_knot) keeps them; only weights that act
    /// on the range count.
    ///
    /// Fails if an end of `range` is outside the domain
    /// ([`NurbsError::ParameterOutOfDomain`], the start checked first), or
    /// with [`NurbsError::WeightsTooFarApart`].
    pub fn restrict(&self, range: ParameterRange) -> Result<Self, NurbsError> {
        Ok(Self {
            core: self.core.restrict(range)?,
        })
    }

    fn package(
        &self,
        u: f64,
        order: usize,
        side: Option<Side>,
    ) -> Result<CurveDerivatives, GeometryError> {
        let (point, ders): (Point3, Derivatives<3>) =
            self.core.checked_derivatives(u, order, side)?;
        CurveDerivatives::from_fn(point, order, |k| {
            let [x, y, z] = ders[k];
            Vector3::new(x, y, z)
        })
    }
}

impl Curve for NurbsCurve {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        self.core.knots().domain()
    }

    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError> {
        Ok(self.core.point_at(u)?)
    }

    fn derivatives(&self, u: f64, order: usize) -> Result<CurveDerivatives, GeometryError> {
        self.package(u, order, None)
    }

    fn derivatives_from(
        &self,
        u: f64,
        order: usize,
        side: Side,
    ) -> Result<CurveDerivatives, GeometryError> {
        self.package(u, order, Some(side))
    }

    fn breaks(&self) -> Vec<f64> {
        self.core.breaks()
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        control_box(self.core.points())
    }

    /// Each control point is moved and the weights and knots are kept, which
    /// moves a rational curve exactly: its points are weighted averages of
    /// the control points, and a rigid move commutes with those. The only
    /// error is [`GeometryError::Overflow`].
    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        Ok(Arc::new(Self {
            core: self.core.map_points(|p| transform.apply_point(*p))?,
        }))
    }

    /// [`restrict`](Self::restrict), which inserts knots at the ends of
    /// `range` (Piegl and Tiller, The NURBS Book, ch. 5, knot
    /// insertion).
    ///
    /// The length checked is that of the part's control polygon, which is
    /// never shorter than the curve: a part is refused only where the curve
    /// is surely shorter than the tolerance, and one a little shorter can
    /// pass. A closed curve over its whole domain has a polygon of positive
    /// length, though its ends meet.
    fn restricted(
        &self,
        range: ParameterRange,
        tol: Tolerance,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        let domain = self.domain();
        domain.check(range.start())?;
        domain.check(range.end())?;
        let part = self.restrict(range).map_err(restrict_error)?;
        let polygon: f64 = part
            .control_points()
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).length())
            .sum();
        if tol.is_zero(polygon) {
            return Err(GeometryError::ExtentBelowTolerance { extent: polygon });
        }
        Ok(Arc::new(part))
    }
}

/// The box of `points`, of which there is at least one.
pub(crate) fn control_box(points: &[Point3]) -> Result<BoundingBox, GeometryError> {
    let mut lo = points[0];
    let mut hi = points[0];
    for p in points {
        lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    BoundingBox::from_corners(lo, hi)
}
