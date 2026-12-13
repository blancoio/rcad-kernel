use crate::parameter_range::check_extent;
use crate::{Frame, GeometryError, ParameterRange};
use numeric::Tolerance;
use std::f64::consts::PI;

/// A torus, or a patch of one,
/// `S(u, v) = origin + (R + r * cos(v)) * (cos(u) * x_axis + sin(u) * y_axis) + r * sin(v) * z_axis`
/// with `R` the major radius and `r` the minor radius.
///
/// `u` is an angle in radians, counter-clockwise about the frame's z axis: it
/// goes round the ring. `v` is an angle round the tube: `v = 0` is the
/// outermost circle, `v = pi / 2` the top, towards `+z`, and `v = pi` the
/// innermost circle. The normal is `cos(v) * radial + sin(v) * z_axis`: it
/// points away from the centre line of the tube.
///
/// # The axis
///
/// The distance from the axis at `v` is `R + r * cos(v)`. The torus refuses a
/// domain on which that distance is at most the linear tolerance given to
/// [`Torus::new`], so a torus accepted never touches its axis or crosses
/// itself, and its normal is defined everywhere. This is why the torus stores
/// no tolerance.
///
/// Where the domain reaches the inner part, `R - r` must be above the
/// tolerance: a distance exactly equal to it is refused. That is the opposite
/// of the usual extent rule, where a length exactly equal to the tolerance is
/// accepted, because the normal rule treats a circle of that radius as a
/// point. Where the domain stays on the outer part, off the axis by more than
/// the tolerance, `r` may equal or exceed `R`, as for a rounded end of a
/// shaft.
///
/// # Seams
///
/// There can be one in each direction. Over a full turn in `u` or in `v`,
/// the two ends are two parameter values of one circle in model space, and
/// the surface does not hide it. A whole torus is a face with one vertex, two
/// edges and one face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Torus {
    frame: Frame,
    major_radius: f64,
    minor_radius: f64,
    u_domain: ParameterRange,
    v_domain: ParameterRange,
}

impl Torus {
    /// The part of the torus about the frame's z axis that the domains cover;
    /// [`ParameterRange::FULL_TURN`] in both to go all the way round.
    ///
    /// Fails, in this order:
    /// 1. [`InvalidRadius`](GeometryError::InvalidRadius): `major_radius`, then
    ///    `minor_radius`, is negative or not finite.
    /// 2. [`AngleOutOfRange`](GeometryError::AngleOutOfRange) or
    ///    [`ExceedsFullTurn`](GeometryError::ExceedsFullTurn): `u_domain`, then
    ///    `v_domain`, as for a [`Circle`](crate::Circle).
    /// 3. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance):
    ///    `major_radius`, then `minor_radius`, is below the linear tolerance.
    ///    Exactly at it is accepted.
    /// 4. [`Overflow`](GeometryError::Overflow): `major_radius + minor_radius`
    ///    is not finite.
    /// 5. [`TorusReachesAxis`](GeometryError::TorusReachesAxis): the smallest
    ///    distance from the axis over `v_domain` is at most the linear
    ///    tolerance. Exactly at it is refused, the opposite of rules 3 and 6;
    ///    see the type's documentation. The distance is
    ///    reported, negative where the domain crosses the axis.
    /// 6. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance): the
    ///    arc length of `v_domain` at the minor radius, `minor_radius` times
    ///    its length, is below the linear tolerance; then that of `u_domain` at
    ///    the largest distance from the axis over `v_domain`. Exactly at it is
    ///    accepted.
    ///
    /// A domain shifted by whole turns decides as the unshifted one does.
    /// Radii of zero pass rule 1 and are refused by rule 3: a torus with no
    /// major radius is a sphere, which is its own shape.
    pub fn new(
        frame: Frame,
        major_radius: f64,
        minor_radius: f64,
        u_domain: ParameterRange,
        v_domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        for radius in [major_radius, minor_radius] {
            if !radius.is_finite() || radius < 0.0 {
                return Err(GeometryError::InvalidRadius { radius });
            }
        }
        u_domain.check_at_most_full_turn()?;
        v_domain.check_at_most_full_turn()?;
        check_extent(major_radius, tolerance)?;
        check_extent(minor_radius, tolerance)?;
        if !(major_radius + minor_radius).is_finite() {
            return Err(GeometryError::Overflow);
        }
        let (nearest, farthest) = axis_distances(major_radius, minor_radius, v_domain);
        if nearest <= tolerance.linear() {
            return Err(GeometryError::TorusReachesAxis { distance: nearest });
        }
        check_extent(minor_radius * v_domain.length(), tolerance)?;
        check_extent(farthest * u_domain.length(), tolerance)?;
        Ok(Self {
            frame,
            major_radius,
            minor_radius,
            u_domain,
            v_domain,
        })
    }

    /// The frame whose z axis is the torus's axis, with its origin at the
    /// centre.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The radius of the circle that the centre of the tube follows, as given.
    pub fn major_radius(&self) -> f64 {
        self.major_radius
    }

    /// The radius of the tube, as given.
    pub fn minor_radius(&self) -> f64 {
        self.minor_radius
    }

    /// The distance from the axis at `v`: `major_radius + minor_radius *
    /// cos(v)`, evaluated in that order in `f64`. It is the quantity that
    /// [`Torus::new`] compares with the tolerance.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] if `v` is NaN or
    /// outside the domain.
    pub fn axis_distance(&self, v: f64) -> Result<f64, GeometryError> {
        self.v_domain.check(v)?;
        Ok(ring_distance(self.major_radius, self.minor_radius, v))
    }
}

/// `major + minor * cos(v)`, the one way the distance from the axis is
/// computed.
fn ring_distance(major: f64, minor: f64, v: f64) -> f64 {
    major + minor * v.cos()
}

/// The smallest and the largest distance from the axis over `v_domain`.
fn axis_distances(major: f64, minor: f64, v_domain: ParameterRange) -> (f64, f64) {
    let (start, end) = (v_domain.start(), v_domain.end());
    let (a, b) = (
        ring_distance(major, minor, start),
        ring_distance(major, minor, end),
    );
    let (mut nearest, mut farthest) = (a.min(b), a.max(b));
    // The distance is extreme at each multiple of pi inside the domain: the
    // largest at an even one, the smallest at an odd one. The domain is at
    // most a turn long, so at most three are inside.
    let first = (start / PI).ceil();
    for step in 0..4 {
        let k = first + f64::from(step);
        if k * PI > end {
            break;
        }
        if k % 2.0 == 0.0 {
            farthest = major + minor;
        } else {
            nearest = major - minor;
        }
    }
    (nearest, farthest)
}
