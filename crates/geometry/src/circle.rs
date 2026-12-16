use crate::parameter_range::check_extent;
use crate::{BoundingBox, Curve, CurveDerivatives, Frame, GeometryError, ParameterRange};
use crate::{Point3, RigidTransform, Vector3};
use numeric::Tolerance;
use std::any::Any;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// A circle or an arc of one,
/// `C(u) = origin + radius * (cos(u) * x_axis + sin(u) * y_axis)` in its
/// frame.
///
/// `u` is an angle in radians, counter-clockwise about the frame's z axis.
/// An arc is a circle whose domain is shorter than a full turn. The two ends
/// of a full circle coincide up to rounding, not bit for bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    frame: Frame,
    radius: f64,
    domain: ParameterRange,
}

impl Circle {
    /// The part of the circle that `domain` covers;
    /// [`ParameterRange::FULL_TURN`] for all of it.
    ///
    /// Fails if `radius` is negative or not finite, `domain` is longer than a
    /// full turn or reaches past [`ParameterRange::MAX_ANGLE`], or the radius or the arc's length is zero within
    /// `tolerance`.
    pub fn new(
        frame: Frame,
        radius: f64,
        domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        if !radius.is_finite() || radius < 0.0 {
            return Err(GeometryError::InvalidRadius { radius });
        }
        domain.check_at_most_full_turn()?;
        check_extent(radius, tolerance)?;
        check_extent(radius * domain.length(), tolerance)?;
        Ok(Self {
            frame,
            radius,
            domain,
        })
    }

    /// The frame whose origin is the centre and whose z axis is the normal.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The radius.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// The unit vector from the centre towards the point at `u`.
    pub(crate) fn radial(&self, u: f64) -> Vector3 {
        let (sin, cos) = u.sin_cos();
        self.frame.x_axis() * cos + self.frame.y_axis() * sin
    }

    /// The `k`-th derivative at `u`, for `k >= 1`.
    pub(crate) fn derivative(&self, u: f64, k: usize) -> Vector3 {
        let (x, y) = unit_circle_derivative(u, k);
        (self.frame.x_axis() * x + self.frame.y_axis() * y) * self.radius
    }

    /// This circle moved by `transform`, with the same radius and domain.
    pub(crate) fn moved_circle(&self, transform: &RigidTransform) -> Result<Self, GeometryError> {
        Ok(Self {
            frame: transform.apply_frame(&self.frame)?,
            ..*self
        })
    }

    /// The position at `u`, whether or not it is in the domain.
    fn point_at(&self, u: f64) -> Point3 {
        self.frame.origin() + self.radial(u) * self.radius
    }
}

/// The `k`-th derivative of `(cos(angle), sin(angle))`; itself for `k = 0`.
pub(crate) fn unit_circle_derivative(angle: f64, k: usize) -> (f64, f64) {
    let (sin, cos) = angle.sin_cos();
    // Each differentiation is a quarter turn. Swapping components is exact,
    // where adding k * PI / 2 to the angle would round.
    match k % 4 {
        0 => (cos, sin),
        1 => (-sin, cos),
        2 => (-cos, -sin),
        _ => (sin, -cos),
    }
}

impl Curve for Circle {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        self.domain
    }

    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError> {
        self.domain.check(u)?;
        self.point_at(u).finite()
    }

    fn derivatives(&self, u: f64, order: usize) -> Result<CurveDerivatives, GeometryError> {
        let point = self.evaluate(u)?;
        CurveDerivatives::from_fn(point, order, |k| self.derivative(u, k))
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        arc_bounding_box(self.domain, self.frame.x_axis(), self.frame.y_axis(), |u| {
            self.point_at(u)
        })
    }

    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        Ok(Arc::new(self.moved_circle(transform)?))
    }

    fn restricted(
        &self,
        range: ParameterRange,
        tol: Tolerance,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        self.domain.check_contains(range)?;
        check_extent(self.radius, tol)?;
        check_extent(self.radius * range.length(), tol)?;
        Ok(Arc::new(Self {
            domain: range,
            ..*self
        }))
    }
}

/// The box of `point_at` over `domain`, for a curve that along each model
/// axis is a constant plus a positive multiple of `x * cos(u) + y * sin(u)`.
/// The same multiple must apply to `x` and `y`.
pub(crate) fn arc_bounding_box(
    domain: ParameterRange,
    x: Vector3,
    y: Vector3,
    point_at: impl Fn(f64) -> Point3,
) -> Result<BoundingBox, GeometryError> {
    let (start, end) = (domain.start(), domain.end());
    let mut bounds = BoundingBox::from_corners(point_at(start).finite()?, point_at(end).finite()?)?;
    // Along a model axis the curve is x * cos(u) + y * sin(u), which peaks at
    // atan2(y, x) and bottoms out half a turn later.
    for peak in [y.x.atan2(x.x), y.y.atan2(x.y), y.z.atan2(x.z)] {
        for extreme in [peak, peak + PI] {
            // Its first occurrence at or after the start. Rounding can only
            // misplace one that is next to an end of the arc, where the curve
            // is flat and the end itself is already included.
            let u = extreme + ((start - extreme) / TAU).ceil() * TAU;
            if u <= end {
                let p = point_at(u).finite()?;
                bounds = bounds.union(BoundingBox::from_corners(p, p)?);
            }
        }
    }
    Ok(bounds)
}
