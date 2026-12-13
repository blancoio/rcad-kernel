use crate::circle::unit_circle_derivative;
use crate::signed_area::arc_chord_area;
use crate::{
    Curve2, Curve2Derivatives, GeometryError, ParameterRange, Point2, SignedArea, Vector2,
};
use std::any::Any;

/// Which way a curve turns in parameter space, seen with `u` to the right and
/// `v` up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Winding {
    CounterClockwise,
    Clockwise,
}

/// A circle in parameter space, or an arc of one: the p-curve of a
/// [`Circle`](crate::Circle) on a [`Plane`](crate::Plane).
///
/// `t` is an angle in radians from `start`. Clockwise circles are needed
/// because a plane facing against a circle's axis sees it run that way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle2 {
    centre: Point2,
    start: Vector2,
    /// `start` after a quarter turn in the direction of travel.
    quarter: Vector2,
    domain: ParameterRange,
}

impl Circle2 {
    /// The centre.
    pub fn centre(&self) -> Point2 {
        self.centre
    }

    /// The vector from the centre to the point at `t = 0`.
    pub fn start(&self) -> Vector2 {
        self.start
    }

    /// Which way the circle turns as `t` grows.
    pub fn winding(&self) -> Winding {
        // `new` turned the winding into `quarter`; this reads it back.
        if self.quarter == Vector2::new(-self.start.v, self.start.u) {
            Winding::CounterClockwise
        } else {
            Winding::Clockwise
        }
    }

    /// `start` is the vector from `centre` to the point at `t = 0`, so its
    /// length is the radius. `domain` need not contain 0.
    ///
    /// Fails if `centre` is not finite, `start` is zero or not finite, or
    /// `domain` is longer than a full turn or reaches past
    /// [`ParameterRange::MAX_ANGLE`](crate::ParameterRange::MAX_ANGLE).
    pub fn new(
        centre: Point2,
        start: Vector2,
        winding: Winding,
        domain: ParameterRange,
    ) -> Result<Self, GeometryError> {
        if !centre.is_finite() {
            return Err(GeometryError::NonFinitePoint);
        }
        if !start.has_direction() {
            return Err(GeometryError::InvalidDirection);
        }
        domain.check_at_most_full_turn()?;
        let quarter = match winding {
            Winding::CounterClockwise => Vector2::new(-start.v, start.u),
            Winding::Clockwise => Vector2::new(start.v, -start.u),
        };
        Ok(Self {
            centre,
            start,
            quarter,
            domain,
        })
    }

    /// The signed area between the arc, over the whole domain, and its chord,
    /// in the direction of increasing `t`: positive if the arc turns
    /// anticlockwise, negative if clockwise.
    ///
    /// It is `k/2 * (dt - sin dt)`, with `k = start x quarter` (`r^2` or
    /// `-r^2`) and `dt` the length of the domain. Green's theorem gives it:
    /// the area swept about the centre is `k/2 * dt`, and the triangle the
    /// centre makes with the chord's ends is `k/2 * sin dt`. It depends
    /// neither on the centre nor on where the domain starts.
    ///
    /// The bound is `0.5 * gamma(8) * Mk * (|dt| + |sin dt|) + 4 eta`,
    /// `Mk = |s.u q.v| + |s.v q.u|`. It assumes the platform's `sin` is
    /// within one ulp, which Rust does not promise. It is an absolute bound,
    /// so a short arc's bound can exceed its value.
    pub fn chord_area(&self) -> SignedArea {
        arc_chord_area(self.start, self.quarter, self.domain)
    }

    /// The `k`-th derivative at `t` of the vector from the centre.
    fn radius_derivative(&self, t: f64, k: usize) -> Vector2 {
        let (x, y) = unit_circle_derivative(t, k);
        self.start * x + self.quarter * y
    }
}

impl Curve2 for Circle2 {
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
