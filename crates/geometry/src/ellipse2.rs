use crate::circle::unit_circle_derivative;
use crate::signed_area::arc_chord_area;
use crate::{
    Curve2, Curve2Derivatives, GeometryError, ParameterRange, Point2, SignedArea, Vector2,
};
use numeric::Tolerance;
use std::any::Any;

/// An ellipse in parameter space, or an arc of one,
/// `p(t) = centre + cos(t) * start + sin(t) * quarter`: the p-curve of an
/// [`Ellipse`](crate::Ellipse) on a [`Plane`](crate::Plane), or of a circle
/// or ellipse seen through any affine map.
///
/// `t` is the edge's own angle in radians. `start` and `quarter` need not be
/// perpendicular, so they are not the axes of the ellipse in general. It
/// turns from `start` towards `quarter` through the smaller angle between
/// them: anticlockwise, with `u` to the right and `v` up, if
/// `start.u * quarter.v - start.v * quarter.u` is positive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse2 {
    centre: Point2,
    start: Vector2,
    quarter: Vector2,
    domain: ParameterRange,
}

impl Ellipse2 {
    /// `start` and `quarter` are the vectors from `centre` to the points at
    /// `t = 0` and a quarter turn later. They are kept as given. `domain`
    /// need not contain either.
    ///
    /// Checked in this order. Fails with
    /// - [`GeometryError::NonFinitePoint`] if `centre` is not finite;
    /// - [`GeometryError::InvalidDirection`] if `start` or `quarter` is zero
    ///   or not finite;
    /// - [`GeometryError::AngleOutOfRange`] or
    ///   [`GeometryError::ExceedsFullTurn`] as for
    ///   [`Circle2::new`](crate::Circle2::new);
    /// - [`GeometryError::ParallelAxes`] if the angle between `start` and
    ///   `quarter` is strictly less than the angular tolerance away from 0
    ///   or π. Exactly the tolerance is accepted.
    ///
    /// The linear tolerance is not used: parameter space has no fixed unit of
    /// length.
    pub fn new(
        centre: Point2,
        start: Vector2,
        quarter: Vector2,
        domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        if !centre.is_finite() {
            return Err(GeometryError::NonFinitePoint);
        }
        // Normalizing also refuses a zero or non-finite vector.
        let (unit_start, unit_quarter) = (start.normalized()?, quarter.normalized()?);
        domain.check_at_most_full_turn()?;
        // atan2 stays accurate near 0 and PI, where the angular tolerance
        // lies. Exactly parallel vectors normalize to the same or opposite
        // bits, so they are refused whatever the tolerance.
        let cross = unit_start.u * unit_quarter.v - unit_start.v * unit_quarter.u;
        let dot = unit_start.u * unit_quarter.u + unit_start.v * unit_quarter.v;
        if tolerance.is_parallel(cross.atan2(dot)) {
            return Err(GeometryError::ParallelAxes);
        }
        Ok(Self {
            centre,
            start,
            quarter,
            domain,
        })
    }

    /// The centre.
    pub fn centre(&self) -> Point2 {
        self.centre
    }

    /// The vector from the centre to the point at `t = 0`.
    pub fn start(&self) -> Vector2 {
        self.start
    }

    /// The vector from the centre to the point at `t = π/2`.
    pub fn quarter(&self) -> Vector2 {
        self.quarter
    }
}

impl Ellipse2 {
    /// The signed area between the arc, over the whole domain, and its chord,
    /// in the direction of increasing `t`: positive if the ellipse turns
    /// anticlockwise, negative if clockwise.
    ///
    /// It is `k/2 * (dt - sin dt)`, with `k = start x quarter` and `dt` the
    /// length of the domain, as for
    /// [`Circle2::chord_area`](crate::Circle2::chord_area), whose bound and
    /// assumption about `sin` apply unchanged. It depends neither on the
    /// centre nor on where the domain starts.
    pub fn chord_area(&self) -> SignedArea {
        arc_chord_area(self.start, self.quarter, self.domain)
    }

    /// The `k`-th derivative at `t` of the vector from the centre.
    fn radius_derivative(&self, t: f64, k: usize) -> Vector2 {
        let (c, s) = unit_circle_derivative(t, k);
        self.start * c + self.quarter * s
    }
}

impl Curve2 for Ellipse2 {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        self.domain
    }

    fn evaluate(&self, t: f64) -> Result<Point2, GeometryError> {
        self.domain.check(t)?;
        (self.centre + self.radius_derivative(t, 0)).finite()
    }

    fn derivatives(&self, t: f64, order: usize) -> Result<Curve2Derivatives, GeometryError> {
        let point = self.evaluate(t)?;
        Curve2Derivatives::from_fn(point, order, |k| self.radius_derivative(t, k))
    }
}
