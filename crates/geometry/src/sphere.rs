use crate::parameter_range::check_extent;
use crate::{Frame, GeometryError, ParameterRange};
use numeric::Tolerance;
use std::f64::consts::FRAC_PI_2;

/// A sphere, or a patch of one,
/// `S(u, v) = origin + radius * (cos(v) * (cos(u) * x_axis + sin(u) * y_axis) + sin(v) * z_axis)`
/// in its frame.
///
/// `u` is the longitude, an angle in radians counter-clockwise about the
/// frame's z axis from its x axis. `v` is the latitude, an angle in radians
/// from the x-y plane towards the z axis, in `[-pi/2, pi/2]`. The frame's
/// origin is the centre, and its z axis points to the north pole,
/// `v = pi/2`. The normal points away from the centre.
///
/// # Poles
///
/// The poles are `v = -pi/2` and `v = pi/2`. At a pole every `u` is one
/// point. The normal is undefined wherever the ring of latitude `v` has a
/// radius, `radius * cos(v)`, of at most the linear tolerance given to
/// [`Sphere::new`]. `cos(pi/2)` is `6.1e-17` in `f64`, not zero, so a pole
/// is within the tolerance for a radius up to about `1.6e11` mm. The sphere
/// stores that tolerance, so two spheres that differ only in it are not
/// equal.
///
/// # Seam
///
/// As for a [`Cylinder`](crate::Cylinder): over a full turn, `u = start` and
/// `u = end` are two parameter values of one meridian in model space, and the
/// surface does not hide it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sphere {
    frame: Frame,
    radius: f64,
    u_domain: ParameterRange,
    v_domain: ParameterRange,
    /// The linear tolerance, for the undefined normal.
    linear: f64,
}

impl Sphere {
    /// The part of the sphere about the frame's origin that the domains
    /// cover; [`ParameterRange::FULL_TURN`] in `u` and `[-pi/2, pi/2]` in `v`
    /// to go all the way round.
    ///
    /// Fails, in this order:
    /// 1. [`InvalidRadius`](GeometryError::InvalidRadius): `radius` is
    ///    negative or not finite.
    /// 2. [`AngleOutOfRange`](GeometryError::AngleOutOfRange) or
    ///    [`ExceedsFullTurn`](GeometryError::ExceedsFullTurn): `u_domain`, as
    ///    for a [`Circle`](crate::Circle).
    /// 3. [`LatitudeOutOfRange`](GeometryError::LatitudeOutOfRange):
    ///    `v_domain` starts below `-pi/2` or ends above `pi/2`. Exactly at a
    ///    pole is accepted, and one float past it is not.
    /// 4. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance):
    ///    - the radius is below the linear tolerance;
    ///    - the meridian arc, `radius * v_domain.length()`, is below it;
    ///    - the widest ring on the face, `radius * cos(v)` at the latitude
    ///      nearest the equator, is at most it, so that the normal is
    ///      undefined on the whole face; or
    ///    - the longest parallel arc, that ring's radius times the length of
    ///      `u_domain`, is below it.
    pub fn new(
        frame: Frame,
        radius: f64,
        u_domain: ParameterRange,
        v_domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        if !radius.is_finite() || radius < 0.0 {
            return Err(GeometryError::InvalidRadius { radius });
        }
        u_domain.check_at_most_full_turn()?;
        if v_domain.start() < -FRAC_PI_2 || v_domain.end() > FRAC_PI_2 {
            return Err(GeometryError::LatitudeOutOfRange { domain: v_domain });
        }
        let linear = tolerance.linear();
        check_extent(radius, tolerance)?;
        check_extent(radius * v_domain.length(), tolerance)?;
        // The ring nearest the equator is the widest. It is computed as
        // `ring_radius` does, so that the two agree to the bit.
        let widest = radius * nearest_to_equator(v_domain).cos();
        if widest <= linear {
            return Err(GeometryError::ExtentBelowTolerance { extent: widest });
        }
        check_extent(widest * u_domain.length(), tolerance)?;
        Ok(Self {
            frame,
            radius,
            u_domain,
            v_domain,
            linear,
        })
    }

    /// The frame whose origin is the centre and whose z axis points to the
    /// north pole.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The radius, as given.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// The radius of the ring of latitude `v`, `radius * cos(v)`. At a pole
    /// it is about `1e-16` times the radius, not zero.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] if `v` is outside
    /// the domain.
    pub fn ring_radius(&self, v: f64) -> Result<f64, GeometryError> {
        self.v_domain.check(v)?;
        Ok(self.radius * v.cos())
    }
}

/// The latitude of `range` nearest the equator: 0 if it holds the equator.
fn nearest_to_equator(range: ParameterRange) -> f64 {
    let (start, end) = (range.start(), range.end());
    if start <= 0.0 && 0.0 <= end {
        0.0
    } else if start > 0.0 {
        start
    } else {
        end
    }
}
