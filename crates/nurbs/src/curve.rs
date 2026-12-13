use crate::shared::{Coords, Core, Derivatives};
use crate::{KnotVector, NurbsError};
use geometry::{
    BoundingBox, Curve, CurveDerivatives, GeometryError, ParameterRange, Point3, Side, Vector3,
};
use std::any::Any;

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
    core: Core<Point3, 3>,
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
        let points = self.core.points();
        let mut lo = points[0];
        let mut hi = points[0];
        for p in points {
            lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        BoundingBox::from_corners(lo, hi)
    }
}
