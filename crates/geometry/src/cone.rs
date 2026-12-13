use crate::parameter_range::check_extent;
use crate::{Frame, GeometryError, ParameterRange};
use numeric::Tolerance;
use std::f64::consts::FRAC_PI_2;

/// The lateral surface of a circular cone, or a strip of it,
/// `S(u, v) = origin + r(v) * (cos(u) * x_axis + sin(u) * y_axis) + v * z_axis`
/// with `r(v) = radius + v * tan(half_angle)`.
///
/// `u` is an angle in radians, counter-clockwise about the frame's z axis, and
/// `v` a signed distance in millimetres along the axis. The cone widens as `v`
/// grows. To narrow towards `+z`, turn the frame round. The apex is at
/// `v = -radius / tan(half_angle)`, which is at or below `v = 0`.
///
/// # Apex
///
/// The domain may end at the apex, and never covers both sides of it.
///
/// # Seam
///
/// As for a [`Cylinder`](crate::Cylinder): over a full turn, `u = start` and
/// `u = end` are two parameter values of one line in model space, and the
/// surface does not hide it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cone {
    frame: Frame,
    radius: f64,
    half_angle: f64,
    /// `tan(half_angle)`.
    slope: f64,
    v_domain: ParameterRange,
}

impl Cone {
    /// The part of the cone about the frame's z axis that the domains cover;
    /// [`ParameterRange::FULL_TURN`] in `u` to go all the way round.
    ///
    /// `radius` is that of the section at `v = 0`, which `v_domain` need not
    /// contain. It may be zero, which puts the apex at `v = 0`.
    /// `half_angle` is between the axis and the surface, in radians.
    ///
    /// Fails, in this order:
    /// 1. [`InvalidRadius`](GeometryError::InvalidRadius): `radius` is
    ///    negative or not finite.
    /// 2. [`InvalidHalfAngle`](GeometryError::InvalidHalfAngle): `half_angle`
    ///    is negative, above a quarter turn or not finite.
    /// 3. [`ConeIsCylinder`](GeometryError::ConeIsCylinder): `half_angle` is
    ///    below the angular tolerance. Exactly at it is accepted.
    /// 4. [`ConeIsPlane`](GeometryError::ConeIsPlane): a quarter turn less
    ///    `half_angle` is below the angular tolerance. Exactly at it is
    ///    accepted.
    /// 5. [`AngleOutOfRange`](GeometryError::AngleOutOfRange) or
    ///    [`ExceedsFullTurn`](GeometryError::ExceedsFullTurn): `u_domain`, as
    ///    for a [`Circle`](crate::Circle).
    /// 6. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance): the
    ///    distance between the two ends of `v_domain` along the surface,
    ///    `v_domain.length() / cos(half_angle)`, is below the linear
    ///    tolerance. A cone close to a plane may be lower than that.
    /// 7. [`Overflow`](GeometryError::Overflow): the radius at either end of
    ///    `v_domain` is not finite.
    /// 8. [`PastApex`](GeometryError::PastApex): the start of `v_domain` is
    ///    past the apex by more than the linear tolerance, measured along the
    ///    surface: `-r / sin(half_angle)`, with `r` the radius there. Exactly
    ///    at it is accepted, so that an apex found by division is.
    /// 9. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance): the
    ///    radius at the end of `v_domain` is at most the linear tolerance, so
    ///    that the normal is undefined everywhere; or the arc length, that
    ///    radius times the length of `u_domain`, is below it.
    ///
    /// The radius at `v` is `radius + v * tan(half_angle)`, evaluated in that
    /// order in `f64`.
    pub fn new(
        frame: Frame,
        radius: f64,
        half_angle: f64,
        u_domain: ParameterRange,
        v_domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        if !radius.is_finite() || radius < 0.0 {
            return Err(GeometryError::InvalidRadius { radius });
        }
        if !half_angle.is_finite() || half_angle < 0.0 || half_angle > FRAC_PI_2 {
            return Err(GeometryError::InvalidHalfAngle { half_angle });
        }
        if tolerance.is_parallel(half_angle) {
            return Err(GeometryError::ConeIsCylinder { half_angle });
        }
        if tolerance.is_parallel(FRAC_PI_2 - half_angle) {
            return Err(GeometryError::ConeIsPlane { half_angle });
        }
        u_domain.check_at_most_full_turn()?;
        let (sin, cos) = half_angle.sin_cos();
        let slope = half_angle.tan();
        let linear = tolerance.linear();
        // The distance between the two end circles along the surface.
        check_extent(v_domain.length() / cos, tolerance)?;
        let r0 = section_radius(radius, slope, v_domain.start());
        let r1 = section_radius(radius, slope, v_domain.end());
        if !r0.is_finite() || !r1.is_finite() {
            return Err(GeometryError::Overflow);
        }
        // The distance past the apex, along the surface.
        if -r0 / sin > linear {
            return Err(GeometryError::PastApex { radius: r0 });
        }
        // The radius grows with `v`, so `r1` is the largest. At most the
        // tolerance, the normal is undefined on the whole face.
        if r1 <= linear {
            return Err(GeometryError::ExtentBelowTolerance { extent: r1 });
        }
        check_extent(r1 * u_domain.length(), tolerance)?;
        Ok(Self {
            frame,
            radius,
            half_angle,
            slope,
            v_domain,
        })
    }

    /// The frame whose z axis is the cone's axis, with its origin on the axis
    /// at `v = 0`.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The radius of the section at `v = 0`, as given.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// The angle between the axis and the surface, in radians, as given.
    pub fn half_angle(&self) -> f64 {
        self.half_angle
    }

    /// The radius of the section at `v`: `radius + v * tan(half_angle)`.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] if `v` is outside
    /// the domain. Where the domain starts just past the apex it is slightly
    /// negative; it is not clamped.
    pub fn radius_at(&self, v: f64) -> Result<f64, GeometryError> {
        self.v_domain.check(v)?;
        Ok(section_radius(self.radius, self.slope, v))
    }
}

/// `radius + v * slope`, the one way the radius is computed.
fn section_radius(radius: f64, slope: f64, v: f64) -> f64 {
    radius + v * slope
}
