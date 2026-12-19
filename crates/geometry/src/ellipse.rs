use crate::circle::{arc_bounding_box, unit_circle_derivative};
use crate::parameter_range::check_extent;
use crate::{BoundingBox, Curve, CurveDerivatives, Frame, GeometryError, ParameterRange};
use crate::{Point3, RigidTransform, Vector3};
use numeric::Tolerance;
use std::any::Any;
use std::sync::Arc;

/// An ellipse or an arc of one,
/// `C(u) = origin + x_radius * cos(u) * x_axis + y_radius * sin(u) * y_axis`
/// in its frame.
///
/// `u` is the ellipse's own angle in radians, counter-clockwise about the
/// frame's z axis. It is not arc length, and not the direction of the point
/// from the centre either, except at each quarter turn: it is the angle on
/// the circle that the ellipse is a stretched copy of.
///
/// Either radius may be the larger. Equal radii are allowed, and stay an
/// `Ellipse`. As for a [`Circle`](crate::Circle), an arc is a domain shorter
/// than a full turn, the parameter never wraps, and the two ends of a full
/// ellipse coincide up to rounding, not bit for bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse {
    frame: Frame,
    x_radius: f64,
    y_radius: f64,
    domain: ParameterRange,
}

impl Ellipse {
    /// The part of the ellipse that `domain` covers;
    /// [`ParameterRange::FULL_TURN`] for all of it. Radii are in millimetres.
    ///
    /// Checked in this order. Fails with
    /// - [`GeometryError::InvalidRadius`] if a radius is negative or not
    ///   finite, `x_radius` first;
    /// - [`GeometryError::AngleOutOfRange`] if `domain` reaches past
    ///   [`ParameterRange::MAX_ANGLE`], then
    ///   [`GeometryError::ExceedsFullTurn`] if it is longer than a full turn;
    ///   both limits themselves are accepted;
    /// - [`GeometryError::ExtentBelowTolerance`] if a radius, `x_radius`
    ///   first, or then the arc's length is strictly less than the linear
    ///   tolerance. Exactly the tolerance is accepted.
    ///
    /// The length of an elliptic arc has no closed form. It is taken as that
    /// of a polygon inscribed in the arc, which is short by at most about 0.1%,
    /// so an arc over the tolerance by less than that may be refused, and none
    /// under it is accepted, up to rounding. With equal radii the rule is
    /// exactly `Circle`'s.
    pub fn new(
        frame: Frame,
        x_radius: f64,
        y_radius: f64,
        domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        for radius in [x_radius, y_radius] {
            if !radius.is_finite() || radius < 0.0 {
                return Err(GeometryError::InvalidRadius { radius });
            }
        }
        domain.check_at_most_full_turn()?;
        check_extent(x_radius, tolerance)?;
        check_extent(y_radius, tolerance)?;
        check_arc_length(x_radius, y_radius, domain, tolerance)?;
        Ok(Self {
            frame,
            x_radius,
            y_radius,
            domain,
        })
    }

    /// The frame whose origin is the centre and whose z axis is the normal.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The distance from the centre to the ellipse along the frame's x axis.
    pub fn x_radius(&self) -> f64 {
        self.x_radius
    }

    /// The distance from the centre to the ellipse along the frame's y axis.
    pub fn y_radius(&self) -> f64 {
        self.y_radius
    }

    /// The position at `u`, whether or not it is in the domain.
    fn point_at(&self, u: f64) -> Point3 {
        self.frame.origin() + self.derivative(u, 0)
    }

    /// The `k`-th derivative at `u` of the vector from the centre.
    fn derivative(&self, u: f64, k: usize) -> Vector3 {
        let (c, s) = unit_circle_derivative(u, k);
        // Each component is scaled before the sum, so that one huge radius
        // cannot overflow the other axis.
        self.frame.x_axis() * (self.x_radius * c) + self.frame.y_axis() * (self.y_radius * s)
    }
}

/// How many equal steps of the parameter the arc length check uses.
const LENGTH_STEPS: usize = 32;

/// Fails if the arc is zero in length within `tolerance`.
///
/// The speed at `u` is `hypot(a sin u, b cos u)`, between the smaller and the
/// larger radius. If even the smaller one makes the arc long enough, that is
/// the answer. Otherwise the arc is short, and a polygon inscribed in it
/// measures it, within 1 / LENGTH_STEPS^2 of its length.
fn check_arc_length(
    a: f64,
    b: f64,
    domain: ParameterRange,
    tolerance: Tolerance,
) -> Result<(), GeometryError> {
    let length = domain.length();
    if !tolerance.is_zero(a.min(b) * length) {
        return Ok(());
    }
    let step = length / LENGTH_STEPS as f64;
    let speeds: f64 = (0..LENGTH_STEPS)
        .map(|i| {
            let (sin, cos) = (domain.start() + (i as f64 + 0.5) * step).sin_cos();
            (a * sin).hypot(b * cos)
        })
        .sum();
    // The chord over a step of the parameter about `m` is exactly
    // 2 sin(step / 2) times the speed at `m`. Subtracting neighbouring points
    // would lose every digit at these sizes. No arc is longer than its
    // largest speed times its parameter length, which also makes equal radii
    // give the same rounding as a circle.
    let polygon = 2.0 * (step / 2.0).sin() * speeds;
    check_extent(polygon.min(a.max(b) * length), tolerance)
}

impl Curve for Ellipse {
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
        let (x, y) = (
            self.frame.x_axis() * self.x_radius,
            self.frame.y_axis() * self.y_radius,
        );
        arc_bounding_box(self.domain, x, y, |u| self.point_at(u))
    }

    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        Ok(Arc::new(Self {
            frame: transform.apply_frame(&self.frame)?,
            ..*self
        }))
    }

    fn restricted(
        &self,
        range: ParameterRange,
        tol: Tolerance,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        self.domain.check_contains(range)?;
        check_extent(self.x_radius, tol)?;
        check_extent(self.y_radius, tol)?;
        check_arc_length(self.x_radius, self.y_radius, range, tol)?;
        Ok(Arc::new(Self {
            domain: range,
            ..*self
        }))
    }
}
