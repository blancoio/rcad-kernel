//! Lines and circles as splines.

use crate::{AngleMap, KnotVector, NurbsCurve, NurbsError};
use geometry::{Circle, Curve, Line, Point3};

impl NurbsCurve {
    /// `line` as a spline of degree 1, with the line's own domain and the same
    /// point at every parameter, up to rounding. The knots are the ends of the
    /// domain, in millimetres, and the weights are 1. This gives no p-curve.
    ///
    /// Fails with [`NurbsError::KnotOutOfRange`] if an end of the domain is
    /// further from zero than [`MAX_KNOT`](crate::MAX_KNOT) (`MAX_KNOT` itself
    /// is accepted).
    pub fn from_line(line: &Line) -> Result<Self, NurbsError> {
        let (s, e) = (line.domain().start(), line.domain().end());
        // Built first, so that a domain too large is reported as that.
        let knots = KnotVector::new(1, vec![s, s, e, e])?;
        let points = vec![point_on(line, s)?, point_on(line, e)?];
        Self::new(knots, points, vec![1.0, 1.0])
    }

    /// `circle`, or the arc of it, as a rational spline of degree 2, with the
    /// circle's own domain and the same set of points, up to rounding. This
    /// gives no p-curve.
    ///
    /// The parameter is **not** the circle's angle: the point at `t` is the
    /// circle's point at [`AngleMap::angle_at(t)`](AngleMap::angle_at). The
    /// domain is cut into the fewest equal arcs of at most a quarter turn
    /// (`<=`), one to four. The knots are the angles where they join, each
    /// interior one twice; the weights are 1 at the joins and the cosine of
    /// half an arc between them. At each join the control point equals
    /// [`Circle::evaluate`](geometry::Curve::evaluate) there. So the two ends
    /// of a full circle coincide up to rounding, not bit for bit, as a
    /// `Circle`'s do.
    ///
    /// Fails with [`NurbsError::Overflow`] if a control point has a coordinate
    /// too large for an `f64`. A corner lies up to `sqrt(2)` radii from the
    /// centre, so this can happen where every point of the circle is finite.
    ///
    /// ```
    /// use geometry::{Circle, Curve, Frame, ParameterRange, Point3, Vector3};
    /// use numeric::Tolerance;
    /// use nurbs::{AngleMap, NurbsCurve};
    ///
    /// let tolerance = Tolerance::default();
    /// let frame = Frame::new(
    ///     Point3::new(0.0, 0.0, 0.0),
    ///     Vector3::new(0.0, 0.0, 1.0),
    ///     Vector3::new(1.0, 0.0, 0.0),
    ///     tolerance,
    /// )?;
    /// let circle = Circle::new(frame, 50.0, ParameterRange::FULL_TURN, tolerance)?;
    /// let spline = NurbsCurve::from_circle(&circle)?;
    ///
    /// let p = spline.point_at(1.0)?;
    /// let angle = AngleMap::from_circle(&circle).angle_at(1.0)?;
    /// assert!((p - circle.evaluate(angle)?).length() < 1e-12);
    /// // The circle's own point at 1 rad is over half a millimetre away.
    /// assert!((p - circle.evaluate(1.0)?).length() > 0.5);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn from_circle(circle: &Circle) -> Result<Self, NurbsError> {
        let map = AngleMap::from_circle(circle);
        let joins = map.joins();
        let (start, end) = (joins[0], joins[joins.len() - 1]);

        let mut knots = vec![start; 3];
        let mut points = vec![point_on(circle, start)?];
        let mut weights = vec![1.0];
        for arc in joins.windows(2) {
            let (a, b) = (arc[0], arc[1]);
            let weight = ((b - a) / 2.0).cos();
            knots.extend([b, b]);
            points.extend([corner(circle, a, b, weight)?, point_on(circle, b)?]);
            weights.extend([weight, 1.0]);
        }
        knots.push(end);
        Self::new(KnotVector::new(2, knots)?, points, weights)
    }
}

/// The curve's point at `u`, which must be in its domain.
fn point_on(curve: &impl Curve, u: f64) -> Result<Point3, NurbsError> {
    // With `u` in the domain, the point can only be too large.
    curve.evaluate(u).map_err(|_| NurbsError::Overflow)
}

/// Where the circle's tangents at the angles `a` and `b` meet; `cos_half` is
/// the cosine of half the angle between them.
///
/// This is `radius / cos_half` out along the bisector, whose direction is the
/// sum of the two end directions over `2 cos_half`. Not the direction of
/// `(a + b) / 2`: far from zero that angle is rounded by enough to slide the
/// corner sideways, and the spline would no longer be a circle.
fn corner(circle: &Circle, a: f64, b: f64, cos_half: f64) -> Result<Point3, NurbsError> {
    let frame = circle.frame();
    let ((sin_a, cos_a), (sin_b, cos_b)) = (a.sin_cos(), b.sin_cos());
    let scale = 2.0 * cos_half * cos_half;
    let arm =
        frame.x_axis() * ((cos_a + cos_b) / scale) + frame.y_axis() * ((sin_a + sin_b) / scale);
    let corner = frame.origin() + arm * circle.radius();
    if corner.is_finite() {
        Ok(corner)
    } else {
        Err(NurbsError::Overflow)
    }
}
