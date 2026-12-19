use crate::RigidTransform;
use crate::{BoundingBox, Curve, CurveDerivatives, GeometryError, ParameterRange, Point3, Vector3};
use numeric::Tolerance;
use std::any::Any;
use std::sync::Arc;

/// A straight segment, `C(u) = origin + u * direction`.
///
/// `direction` is unit length, so `u` is a signed distance in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    origin: Point3,
    direction: Vector3,
    domain: ParameterRange,
}

impl Line {
    /// The point at `u = 0`.
    pub fn origin(&self) -> Point3 {
        self.origin
    }

    /// The unit vector the line runs along.
    pub fn direction(&self) -> Vector3 {
        self.direction
    }

    /// The part of the line through `origin` along `direction` that `domain`
    /// covers. `direction` is normalized, so its length does not scale the
    /// parameter.
    ///
    /// Fails if `origin` is not finite, `direction` has no direction, or the
    /// segment's length is zero within `tolerance`.
    pub fn new(
        origin: Point3,
        direction: Vector3,
        domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        if !origin.is_finite() {
            return Err(GeometryError::NonFinitePoint);
        }
        domain.check_extent(tolerance)?;
        Ok(Self {
            origin,
            direction: direction.normalized()?,
            domain,
        })
    }

    /// The segment from `start` to `end`, with domain `[0, distance]`.
    ///
    /// Fails if either point is not finite, they coincide within
    /// `tolerance`, or their distance is too large for an `f64`
    /// ([`GeometryError::Overflow`]).
    pub fn between(
        start: Point3,
        end: Point3,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        if !start.is_finite() || !end.is_finite() {
            return Err(GeometryError::NonFinitePoint);
        }
        let span = end - start;
        let length = span.length();
        if !length.is_finite() {
            return Err(GeometryError::Overflow);
        }
        // Decided exactly, as `validate()` decides it. Not `Self::new`, which
        // would re-check the rounded length: exactly apart points can round
        // to a length just under the tolerance.
        if start.coincides_with(end, tolerance) {
            return Err(GeometryError::ExtentBelowTolerance { extent: length });
        }
        Ok(Self {
            origin: start,
            direction: span.normalized()?,
            domain: ParameterRange::new(0.0, length)?,
        })
    }
}

impl Curve for Line {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        self.domain
    }

    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError> {
        self.domain.check(u)?;
        (self.origin + self.direction * u).finite()
    }

    fn derivatives(&self, u: f64, order: usize) -> Result<CurveDerivatives, GeometryError> {
        let point = self.evaluate(u)?;
        CurveDerivatives::from_fn(point, order, |k| match k {
            1 => self.direction,
            _ => Vector3::ZERO,
        })
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        BoundingBox::from_corners(
            self.evaluate(self.domain.start())?,
            self.evaluate(self.domain.end())?,
        )
    }

    /// The direction is normalised again after the rotation, so that it is
    /// unit length however many times the line has been moved.
    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        Ok(Arc::new(Self {
            origin: transform.apply_point(self.origin)?,
            direction: transform.apply_vector(self.direction)?.normalized()?,
            domain: self.domain,
        }))
    }

    fn restricted(
        &self,
        range: ParameterRange,
        tol: Tolerance,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        self.domain.check_contains(range)?;
        range.check_extent(tol)?;
        Ok(Arc::new(Self {
            domain: range,
            ..*self
        }))
    }
}
