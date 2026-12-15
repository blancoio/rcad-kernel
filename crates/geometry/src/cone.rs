use crate::circle::unit_circle_derivative;
use crate::parameter_range::check_extent;
use crate::{
    BoundingBox, Frame, GeometryError, ParameterRange, Point3, RigidTransform, Surface,
    SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use std::any::Any;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// The lateral surface of a circular cone, or a strip of it,
/// `S(u, v) = origin + r(v) * (cos(u) * x_axis + sin(u) * y_axis) + v * z_axis`
/// with `r(v) = radius + v * tan(half_angle)`.
///
/// `u` is an angle in radians, counter-clockwise about the frame's z axis, and
/// `v` a signed distance in millimetres along the axis. The cone widens as `v`
/// grows. To narrow towards `+z`, turn the frame round. The apex is at
/// `v = -radius / tan(half_angle)`, which is at or below `v = 0`.
///
/// The normal is `cos(half_angle) * radial - sin(half_angle) * z_axis`: it
/// points away from the axis, and makes the same angle with it everywhere.
///
/// # Apex
///
/// The domain may end at the apex, and never covers both sides of it. The
/// normal is undefined wherever `r(v)` is at most the linear tolerance given
/// to [`Cone::new`]. The cone stores that tolerance, so two cones that differ
/// only in it are not equal.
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
    u_domain: ParameterRange,
    v_domain: ParameterRange,
    /// The linear tolerance, for the undefined normal.
    linear: f64,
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
            u_domain,
            v_domain,
            linear,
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

    /// The unit vector from the axis towards the surface at `u`.
    fn radial(&self, u: f64) -> Vector3 {
        let (sin, cos) = u.sin_cos();
        self.frame.x_axis() * cos + self.frame.y_axis() * sin
    }

    /// The position at `(u, v)`, whether or not it is in the domain.
    fn point_at(&self, u: f64, v: f64) -> Point3 {
        let r = section_radius(self.radius, self.slope, v);
        self.frame.origin() + self.radial(u) * r + self.frame.z_axis() * v
    }
}

/// `radius + v * slope`, the one way the radius is computed.
fn section_radius(radius: f64, slope: f64, v: f64) -> f64 {
    radius + v * slope
}

impl Surface for Cone {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn u_domain(&self) -> ParameterRange {
        self.u_domain
    }

    fn v_domain(&self) -> ParameterRange {
        self.v_domain
    }

    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.u_domain.check(u)?;
        self.radius_at(v)?;
        self.point_at(u, v).finite()
    }

    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        let point = self.evaluate(u, v)?;
        let r = section_radius(self.radius, self.slope, v);
        let (x, y) = (self.frame.x_axis(), self.frame.y_axis());
        let radial = |i: usize| {
            let (c, s) = unit_circle_derivative(u, i);
            x * c + y * s
        };
        SurfaceDerivatives::from_fn(point, order, |i, j| match (i, j) {
            (0, 1) => radial(0) * self.slope + self.frame.z_axis(),
            (i, 0) => radial(i) * r,
            (i, 1) => radial(i) * self.slope,
            _ => Vector3::ZERO,
        })
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.u_domain.check(u)?;
        let r = self.radius_at(v)?;
        if r <= self.linear {
            return Err(GeometryError::UndefinedNormal { u, v });
        }
        let (sin, cos) = self.half_angle.sin_cos();
        Ok(self.radial(u) * cos - self.frame.z_axis() * sin)
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        let (start, end) = (self.u_domain.start(), self.u_domain.end());
        let mut angles = vec![start, end];
        let (x, y) = (self.frame.x_axis(), self.frame.y_axis());
        // Along a model axis the surface is r * (x * cos(u) + y * sin(u)),
        // which peaks at atan2(y, x) and bottoms out half a turn later, for
        // any sign of r.
        for peak in [y.x.atan2(x.x), y.y.atan2(x.y), y.z.atan2(x.z)] {
            for extreme in [peak, peak + PI] {
                // Its first occurrence at or after the start. Rounding can
                // only misplace one that is next to an end, where the
                // surface is flat in `u` and the end itself is included.
                let u = extreme + ((start - extreme) / TAU).ceil() * TAU;
                if u <= end {
                    angles.push(u);
                }
            }
        }
        // The surface lies between its two end rims, so their boxes bound it.
        let (v0, v1) = (self.v_domain.start(), self.v_domain.end());
        let first = self.point_at(angles[0], v0).finite()?;
        let mut bounds = BoundingBox::from_corners(first, first)?;
        for u in angles {
            for v in [v0, v1] {
                let p = self.point_at(u, v).finite()?;
                bounds = bounds.union(BoundingBox::from_corners(p, p)?);
            }
        }
        Ok(bounds)
    }

    /// Only the frame changes. The radius, half-angle, slope, domains and
    /// the stored linear tolerance do not depend on where the cone is, so
    /// the normal is undefined at the same parameters as before.
    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Surface + Send + Sync>, GeometryError> {
        Ok(Arc::new(Self {
            frame: transform.apply_frame(&self.frame)?,
            ..*self
        }))
    }
}
