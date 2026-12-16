use crate::circle::unit_circle_derivative;
use crate::{
    Curve2, Curve2Derivatives, GeometryError, ParameterRange, Point2, SignedArea, Vector2,
};
use std::any::Any;
use std::sync::Arc;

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

    /// The signed area between the arc and its chord, from the start of the
    /// domain to its end, with a bound on rounding. Positive where the arc
    /// bulges to the right of the direction of travel, which is the way a
    /// piece of an anticlockwise loop adds area to the polygon of its corners.
    ///
    /// For an anticlockwise circle of radius `r` over `sweep` radians this is
    /// `r^2 (sweep - sin(sweep)) / 2`, negated for a clockwise one. See
    /// [`SignedArea::winding`] for how the bound is used.
    pub fn chord_area(&self) -> SignedArea {
        SignedArea::segment(self.start, self.quarter, self.domain.length())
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

    fn restricted(
        &self,
        range: ParameterRange,
    ) -> Result<Arc<dyn Curve2 + Send + Sync>, GeometryError> {
        self.domain.check_contains(range)?;
        Ok(Arc::new(Self {
            domain: range,
            ..*self
        }))
    }
}
