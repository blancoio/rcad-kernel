use crate::{Curve2, Curve2Derivatives, GeometryError, ParameterRange, Point2, Vector2};
use std::any::Any;
use std::sync::Arc;

/// A straight segment in parameter space, `p(t) = origin + t * velocity`.
///
/// Unlike [`Line`](crate::Line)'s direction, `velocity` is not normalized. Its
/// size is what matches `t` to the parameter of the edge's 3D curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line2 {
    origin: Point2,
    velocity: Vector2,
    domain: ParameterRange,
}

impl Line2 {
    /// The point at `t = 0`.
    pub fn origin(&self) -> Point2 {
        self.origin
    }

    /// The change in position per unit `t`.
    pub fn velocity(&self) -> Vector2 {
        self.velocity
    }

    /// Fails if `origin` is not finite, or `velocity` is zero or not finite.
    pub fn new(
        origin: Point2,
        velocity: Vector2,
        domain: ParameterRange,
    ) -> Result<Self, GeometryError> {
        if !origin.is_finite() {
            return Err(GeometryError::NonFinitePoint);
        }
        if !velocity.has_direction() {
            return Err(GeometryError::InvalidDirection);
        }
        Ok(Self {
            origin,
            velocity,
            domain,
        })
    }
}

impl Curve2 for Line2 {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        self.domain
    }

    fn evaluate(&self, t: f64) -> Result<Point2, GeometryError> {
        self.domain.check(t)?;
        (self.origin + self.velocity * t).finite()
    }

    fn derivatives(&self, t: f64, order: usize) -> Result<Curve2Derivatives, GeometryError> {
        let point = self.evaluate(t)?;
        Curve2Derivatives::from_fn(point, order, |k| match k {
            1 => self.velocity,
            _ => Vector2::ZERO,
        })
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
