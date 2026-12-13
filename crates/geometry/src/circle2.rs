use crate::circle::unit_circle_derivative;
use crate::{
    Curve2, Curve2Derivatives, Curve2Record, GeometryError, ParameterRange, Point2, Vector2,
};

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

    /// The `k`-th derivative at `t` of the vector from the centre.
    fn radius_derivative(&self, t: f64, k: usize) -> Vector2 {
        let (x, y) = unit_circle_derivative(t, k);
        self.start * x + self.quarter * y
    }
}

impl Curve2 for Circle2 {
    fn record(&self) -> Option<Curve2Record> {
        // `new` turned the winding into `quarter`; this reads it back.
        let winding = if self.quarter == Vector2::new(-self.start.v, self.start.u) {
            Winding::CounterClockwise
        } else {
            Winding::Clockwise
        };
        Some(Curve2Record::Circle2 {
            centre: self.centre,
            start: self.start,
            winding,
            domain: self.domain.into(),
        })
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
